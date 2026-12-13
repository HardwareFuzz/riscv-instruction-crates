//! `SHARED_READ`: both harts read a stable shared image.
//!
//! The image is initialized before any hart starts and no fragment writes it
//! during the phase, so every load has one version and one value. The two
//! harts may pick different offsets and different orders; that is exactly the
//! freedom this fragment exercises, and it does not change any observation.
//!
//! Two variants reach that guarantee through the fragment's own work:
//!
//! * `byte-lane-split` — the two harts write disjoint bytes of one shared word
//!   and then each reads the whole word back. That needs an internal join
//!   beyond the shell, because the wide read must be ordered after the peer's
//!   byte writes.
//! * `shared-table-read` — hart 0 builds the table at run time before the READY
//!   rendezvous, and the peer reads it only afterwards. The table has exactly
//!   one writer and no body writer, so every load observes the same image.

use super::reg::{
    AluOperationCycle, AluSlotContract, emit_operation_in_slot, emit_operation_in_slot_with_role,
};
use super::{FragmentBuildContext, VariantShape, emit_error, emitter_for, finish_fragment};
use crate::RiscvInstruction;
use crate::fragments::effect::{PairFragment, PollSite};
use crate::fragments::emitter::{
    B2_TABLE_INIT_PRODUCER_SPAN_PREFIX,
    B2_TABLE_INIT_PRODUCER_COUNT,
    BYTE_LANE_RANDOM_ITERATION_SPAN_PREFIX, BYTE_LANE_RANDOM_PRODUCER_SPAN_PREFIX,
    BYTE_LANE_WIDE_READ_CONSUMER_SPAN_ID, LocalDynamicAddress,
    SHARED_TABLE_READ_BODY_SPAN_ID, SHARED_TABLE_READ_ITERATION_SPAN_PREFIX,
    DATA_SYMBOL,
};
use crate::fragments::resource::{
    ByteRange, ByteSet, FragmentMemoryRole, FragmentRegisterRole,
    FragmentResourceAliasPolicy, FragmentResourceAllocator,
};
use crate::fragments::spec::{
    FragmentCapabilities, IntegerAluShape, integer_alu_shape, randomized_focused_integer_alu_shape,
};
use crate::fragments::validate::FragmentValidationError;
use riscv_instruction_types::{
    AsmDecodeWithContext, FragmentInstructionRole, MultihartComparisonEffect, XLen,
};

const RNG_SLOT_BYTE_LANE_ALU_PRODUCER: u64 = 0x4259_5445_5052_4f44;
const RNG_SLOT_BYTE_LANE_ORDER: u64 = 0x4259_5445_4f52_4445;
const RNG_SLOT_BYTE_LANE_WIDE_READ_CONSUMER: u64 = 0x4259_5445_5749_4445;
const RNG_SLOT_STABLE_READ_ORDER: u64 = 0x5354_4142_4f52_4445;
const RNG_SLOT_STABLE_READ_WIDTH: u64 = 0x5354_4142_5749_4454;
const RNG_SLOT_TABLE_PRODUCER: u64 = 0x5441_424c_5052_4f44;
const RNG_SLOT_TABLE_READ_ORDER: u64 = 0x5441_424c_4f52_4445;
const RNG_SLOT_TABLE_READ_WIDTH: u64 = 0x5441_424c_5749_4454;
const RNG_SLOT_TABLE_ADDRESS_PRODUCER: u64 = 0x5441_424c_4144_4452;
const STABLE_READ_BODY_SPAN_ID: &str = "b2-stable-read-body";

#[derive(Clone)]
struct StableReadBodyState {
    order_rng: crate::fragments::rng::SplitMix64,
    width_rng: crate::fragments::rng::SplitMix64,
    access_forms: Option<SharedLoadFormCycle>,
    operations: AluOperationCycle,
    chained_consumer: bool,
}

#[derive(Clone)]
struct SharedTableReadBodyState {
    order_rng: crate::fragments::rng::SplitMix64,
    width_rng: crate::fragments::rng::SplitMix64,
    address_rng: crate::fragments::rng::SplitMix64,
    address_producers: TableAddressProducerCycle,
    access_forms: Option<SharedLoadFormCycle>,
    operations: AluOperationCycle,
    chained_consumer: bool,
    address_value: u64,
}

#[derive(Clone)]
struct ByteLaneIterationState {
    lane_order: Vec<usize>,
    lane_order_rng: crate::fragments::rng::SplitMix64,
    producer_rng: crate::fragments::rng::SplitMix64,
    producer_operations: Option<AluOperationCycle>,
    consumer_operations: Option<AluOperationCycle>,
}

/// V3 shared-table reads can turn a request-supported immediate ALU stream
/// into the slot index used by the next load. The final ANDI bounds the index
/// to the table and SLLI scales it to the selected load width, so even unusual
/// intermediate values remain inside the initialized table and naturally
/// aligned.
#[derive(Clone)]
struct TableAddressProducerCycle {
    operations: Vec<String>,
    next: usize,
    shuffled: bool,
}

impl TableAddressProducerCycle {
    fn new(context: &FragmentBuildContext<'_>) -> Self {
        // The symbolic address checker evaluates these immediate forms. Keep
        // the address producer domain intentionally aligned with that exact
        // transfer model and the request's enabled ALU opcode set.
        let mut operations: Vec<_> = ["addi", "ori", "xori", "andi", "slli"]
            .into_iter()
            .filter(|operation| {
                context
                    .request
                    .alu_ops
                    .iter()
                    .any(|candidate| candidate == *operation)
                    && context.request.supports_instruction(operation)
                    && context
                        .spec
                        .opcode_weights
                        .get(*operation)
                        .copied()
                        .unwrap_or(1.0)
                        > 0.0
                    && integer_alu_shape(operation, context.request.xlen).is_some()
            })
            .map(str::to_string)
            .collect();
        operations.sort_unstable();
        operations.dedup();
        Self {
            operations,
            next: 0,
            shuffled: false,
        }
    }

    fn next(&mut self, rng: &mut crate::fragments::rng::SplitMix64) -> Option<String> {
        if self.operations.is_empty() {
            return None;
        }
        if !self.shuffled || self.next == self.operations.len() {
            // Shuffle each full pass: short fragments still cover distinct
            // admitted producers before repeating, while seeds vary the first
            // and subsequent operation order.
            for index in (1..self.operations.len()).rev() {
                let selected = rng.index(index + 1);
                self.operations.swap(index, selected);
            }
            self.next = 0;
            self.shuffled = true;
        }
        let operation = self.operations[self.next].clone();
        self.next += 1;
        Some(operation)
    }
}

impl TableAddressProducerCycle {
    fn can_build_bounded_address(&self, context: &FragmentBuildContext<'_>) -> bool {
        let positive_weight_supported = |mnemonic: &str| {
            context.request.supports_instruction(mnemonic)
                && context
                    .request
                    .alu_ops
                    .iter()
                    .any(|operation| operation == mnemonic)
                && context
                    .spec
                    .opcode_weights
                    .get(mnemonic)
                    .copied()
                    .unwrap_or(1.0)
                    > 0.0
        };
        !self.operations.is_empty()
            && positive_weight_supported("andi")
            && positive_weight_supported("add")
            && context.request.supports_instruction("slli")
    }
}

/// Emit one request-selected immediate producer into the evolving table
/// offset. The transfer model recognizes these exact scalar forms, allowing
/// the following base+index address and byte range to be independently
/// re-derived instead of trusting this builder's chosen offset.
fn emit_table_address_producer(
    emitter: &mut super::super::emitter::HartEmitter,
    rng: &mut crate::fragments::rng::SplitMix64,
    operation: &str,
    register: u8,
    value: u64,
) -> Result<u64, FragmentValidationError> {
    let (immediate, result) = match operation {
        "addi" => {
            let immediate = (rng.below(1 << 12) as i64) - (1 << 11);
            (immediate, value.wrapping_add(immediate as u64))
        }
        "ori" => {
            let immediate = (rng.below(1 << 12) as i64) - (1 << 11);
            (immediate, value | immediate as u64)
        }
        "xori" => {
            let immediate = (rng.below(1 << 12) as i64) - (1 << 11);
            (immediate, value ^ immediate as u64)
        }
        "andi" => {
            let immediate = (rng.below(1 << 12) as i64) - (1 << 11);
            (immediate, value & immediate as u64)
        }
        "slli" => {
            let shift_bits = match emitter.xlen {
                XLen::X32 => 5,
                XLen::X64 => 6,
            };
            let immediate = rng.below(1 << shift_bits) as i64;
            (immediate, value.wrapping_shl(immediate as u32))
        }
        _ => {
            return Err(FragmentValidationError::CapabilityUnavailable(format!(
                "unsupported table address producer `{operation}`"
            )));
        }
    };
    let text = format!("{operation} x{register}, x{register}, {immediate}");
    let instruction = RiscvInstruction::decode_asm_with_context(&text, emitter.decode_context())
        .map_err(|error| {
            FragmentValidationError::Request(format!(
                "cannot decode table address producer `{text}`: {error}"
            ))
        })?;
    emitter.push_with_role(
        instruction,
        Some(register),
        Some(MultihartComparisonEffect::ComparableRegister),
        FragmentInstructionRole::RandomBody,
    );
    Ok(result)
}

fn xlen_constant(value: u64, xlen: XLen) -> u64 {
    match xlen {
        XLen::X32 => (value as u32 as i32 as i64) as u64,
        XLen::X64 => value,
    }
}

/// Cover each admitted load width before repeating one, while varying the
/// order per cycle and seed. Signedness forms are rotated independently for
/// each width so short bodies still exercise both forms when the request
/// supports them.
#[derive(Clone)]
struct SharedLoadFormCycle {
    widths: Vec<u8>,
    width_order: Vec<usize>,
    next_width: usize,
    signedness: Vec<Vec<bool>>,
    next_signedness: Vec<usize>,
}

impl SharedLoadFormCycle {
    fn new(
        context: &FragmentBuildContext<'_>,
        widths: &[u8],
        rng: &mut crate::fragments::rng::SplitMix64,
    ) -> Self {
        let signedness: Vec<Vec<bool>> = widths
            .iter()
            .map(|width| {
                let mut forms = supported_load_signedness(context, *width);
                forms.sort_unstable();
                forms.dedup();
                forms
            })
            .collect();
        let mut width_order: Vec<_> = (0..widths.len()).collect();
        for index in (1..width_order.len()).rev() {
            let selected = rng.index(index + 1);
            width_order.swap(index, selected);
        }
        Self {
            widths: widths.to_vec(),
            width_order,
            next_width: 0,
            next_signedness: vec![0; widths.len()],
            signedness,
        }
    }

    fn next(&mut self, rng: &mut crate::fragments::rng::SplitMix64) -> (u8, bool) {
        if self.next_width == self.width_order.len() {
            for index in (1..self.width_order.len()).rev() {
                let selected = rng.index(index + 1);
                self.width_order.swap(index, selected);
            }
            self.next_width = 0;
        }
        let width_index = self.width_order[self.next_width];
        self.next_width += 1;
        let forms = &self.signedness[width_index];
        let signed_index = self.next_signedness[width_index] % forms.len();
        self.next_signedness[width_index] += 1;
        (self.widths[width_index], forms[signed_index])
    }
}

pub(super) const VARIANTS: &[VariantShape] = &[
    VariantShape {
        name: "shared-stable-read",
        requires: FragmentCapabilities::none(),
        shared_bytes: 8,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "byte-lane-split",
        requires: FragmentCapabilities::none(),
        shared_bytes: 8,
        control_words: 2,
        internal_join: true,
    },
    VariantShape {
        name: "shared-table-read",
        requires: FragmentCapabilities::none(),
        shared_bytes: 32,
        control_words: 0,
        internal_join: false,
    },
];

fn resolve(context: &FragmentBuildContext<'_>) -> Result<VariantShape, FragmentValidationError> {
    let recorded = context.spec.variant.as_str();
    if recorded.is_empty() {
        return Ok(super::resolve_variant(context.spec.kind, recorded));
    }
    super::variant_shapes(context.spec.kind)
        .iter()
        .copied()
        .find(|shape| shape.name == recorded)
        .ok_or_else(|| {
            FragmentValidationError::Request(format!(
                "unknown {} variant `{recorded}`",
                context.spec.kind.as_str()
            ))
        })
}

pub(super) fn build(
    context: &mut FragmentBuildContext<'_>,
) -> Result<PairFragment, FragmentValidationError> {
    let variant = resolve(context)?;
    match variant.name {
        "byte-lane-split" => byte_lane_split(context, variant.name),
        "shared-table-read" => shared_table_read(context, variant.name),
        _ => stable_read(context, variant.name),
    }
}

/// Both harts read a shared image no fragment writes.
fn stable_read(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    let body_length = context.core_body_iterations();
    let widths: Vec<_> = context
        .spec
        .access_widths
        .iter()
        .copied()
        .filter(|width| u64::from(*width) <= context.request.layout.shared_image_size)
        .filter(|width| !supported_load_signedness(context, *width).is_empty())
        .collect();
    if widths.is_empty() {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the immutable shared image cannot fit an admitted load width".into(),
        ));
    }
    let image_base = context.request.layout.shared_image_offset;
    let image_size = context.request.layout.shared_image_size;
    let mut emitters = Vec::with_capacity(hart_count as usize);
    let mut stable = ByteSet::new();
    stable.insert(ByteRange::new(image_base, image_size));
    let mut resource_allocator = FragmentResourceAllocator::new(&context.spec.resources)
        .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
    let shared_image_object = context.spec.resources.shared_ro_mem.object_id.clone();

    for hart in 0..hart_count {
        let mut emitter = emitter_for(hart, context);
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x5354_4142_4c45_5244,
            0,
            0x5354_4142_4c45_5244 ^ u64::from(hart),
        );
        let mut order_rng = context.rng_for_slot_compatible(
            hart,
            RNG_SLOT_STABLE_READ_ORDER,
            0,
            RNG_SLOT_STABLE_READ_ORDER ^ u64::from(hart),
        );
        let mut width_rng = context.rng_for_slot_compatible(
            hart,
            RNG_SLOT_STABLE_READ_WIDTH,
            0,
            RNG_SLOT_STABLE_READ_WIDTH ^ u64::from(hart),
        );
        let mut access_forms = (context.spec.rng_scheme.uses_isolated_v3_behavior()
            && context.randomization_enabled())
        .then(|| SharedLoadFormCycle::new(context, &widths, &mut width_rng));
        let (operations, chained_consumer) = load_consumer_operations(context, &mut rng)?;
        let mut body_state = StableReadBodyState {
            order_rng,
            width_rng,
            access_forms,
            operations,
            chained_consumer,
        };
        super::ready(&mut emitter, context)?;
        let registers = emitter.registers;
        // Different harts start at different slots so the two read orders
        // differ without either observing a different value.
        let stream_checkpoint = context.random_stream_checkpoint();
        let emit_body = |emitter: &mut super::super::emitter::HartEmitter,
                         rng: &mut crate::fragments::rng::SplitMix64,
                         state: &mut StableReadBodyState,
                         resources: &mut FragmentResourceAllocator|
         -> Result<(), FragmentValidationError> {
            resources
                .reserve_register_list(
                    hart,
                    FragmentRegisterRole::Writable,
                    format!("b2-stable-read-registers-h{hart}"),
                    &registers.ordinary(),
                )
                .map_err(|error| {
                    FragmentValidationError::ResourceViolation(error.to_string())
                })?;
            resources
                .reserve_bytes_with_alias_policy(
                    FragmentMemoryRole::SharedReadOnly,
                    "b2-stable-read-image",
                    &shared_image_object,
                    ByteRange::new(image_base, image_size),
                    FragmentResourceAliasPolicy::SameOwnerSameRole,
                )
                .map_err(|error| {
                    FragmentValidationError::ResourceViolation(error.to_string())
                })?;
            for step in 0..body_length {
            // In the current isolated RNG scheme, width selection has its own
            // stream so changing the address/width distribution cannot starve
            // or perturb the request-supported ALU opcode cycle. Persisted
            // LegacyV1/V2 descriptors retain their historical stream.
            let (width, signed) = if let Some(access_forms) = state.access_forms.as_mut() {
                access_forms.next(&mut state.width_rng)
            } else {
                let width = if context.spec.rng_scheme.uses_isolated_v3_behavior() {
                    *state.width_rng.pick(&widths)
                } else {
                    *rng.pick(&widths)
                };
                let signedness = supported_load_signedness(context, width);
                let signed = select_load_signedness(
                    &signedness,
                    context.randomization_enabled(),
                    &mut state.order_rng,
                    step,
                );
                (width, signed)
            };
            let stride = u64::from(context.stride_bytes)
                .max(u64::from(width))
                .next_multiple_of(u64::from(width));
            // New descriptors sample every naturally aligned fitting offset,
            // not only the coarse stride points. Older descriptor versions
            // keep their recorded stride pattern for deterministic replay.
            let access_stride = if context.spec.rng_scheme.uses_isolated_v3_behavior()
                && context.randomization_enabled()
            {
                u64::from(width)
            } else {
                stride
            };
            let slot_count = (image_size - u64::from(width)) / access_stride + 1;
            let slot = if context.randomization_enabled() {
                // Select any fitting immutable slot. The stream is independent
                // from the ALU and width streams, so adding address variation
                // does not perturb the generated opcode sequence.
                state.order_rng.below(slot_count)
            } else {
                let start_slot = (u64::from(hart) * 3) % slot_count;
                (start_slot + step as u64) % slot_count
            };
            let slot_start = slot * access_stride;
            let offset = image_base + slot_start;
            emitter.data_address_at(offset).map_err(emit_error)?;
            emitter
                .load(registers.result, width, signed, offset, false)
                .map_err(emit_error)?;
            // Consume the loaded value in guest code so the read is
            // architecturally observable rather than dead. When the request
            // admits a supported binary operation, also feed the prior
            // accumulator version into this consumer. The resulting chain is
            // `previous accumulator + this frozen shared load -> next
            // accumulator`, so randomized operations are real dataflow rather
            // than independent post-load decorations.
            if context.randomization_enabled() {
                let operation = state.operations.next(rng);
                emit_load_consumer(
                    context,
                    emitter,
                    rng,
                    &operation,
                    registers.accumulator,
                    registers.result,
                    state.chained_consumer,
                )?;
            } else {
                emitter
                    .alu(
                        "xor",
                        registers.accumulator,
                        registers.accumulator,
                        registers.result,
                    )
                    .map_err(emit_error)?;
            }
            // The accumulator's ordinary GPR write is the observable
            // consumer result. Keep this variant's BODY strictly read-only:
            // even a private-memory store would violate the stable-read
            // contract, which admits BODY data accesses only to the frozen
            // shared image. The table-read variant has a distinct contract
            // and may still write its per-hart private result.
            }
            Ok(())
        };
        if context.randomization_enabled() {
            context.with_randomized_slot_using_resource_state(
                &mut emitter,
                STABLE_READ_BODY_SPAN_ID,
                &mut rng,
                stream_checkpoint,
                &mut body_state,
                &mut resource_allocator,
                emit_body,
            )?;
        } else {
            context.with_candidate_using_resource_state(
                &mut emitter,
                &mut rng,
                stream_checkpoint,
                &mut body_state,
                &mut resource_allocator,
                emit_body,
            )?;
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), stable)
}

/// Disjoint byte lanes of one word, written in parallel and read back whole.
///
/// Hart 0 initializes the word before READY. In BODY each byte has one writer;
/// an internal JOIN orders both harts' wide reads after all lane writes.
fn byte_lane_split(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    if hart_count != 2 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the byte-lane split is defined for exactly two harts".into(),
        ));
    }
    if context.control_words.len() < 2 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the byte-lane split needs two one-shot join words".to_string(),
        ));
    }
    let rw_base = context.shared_rw_base;
    let rw_size = context.shared_rw_size;
    let word = context.word_width();
    if rw_size < u64::from(word) {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the shared window is too small for one joined word".to_string(),
        ));
    }
    let join = [
        context.control_offset(context.control_words[0]),
        context.control_offset(context.control_words[1]),
    ];
    let randomized_body = context.randomization_enabled();
    let mut emitters = Vec::with_capacity(2);
    let mut poll_sites = Vec::new();
    let mut resource_allocator = FragmentResourceAllocator::new(&context.spec.resources)
        .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
    let shared_object = context.spec.resources.shared_rw_mem.object_id.clone();
    for hart in 0..hart_count {
        let mut emitter = emitter_for(hart, context);
        resource_allocator
            .reserve_register_list(
                hart,
                FragmentRegisterRole::Writable,
                format!("s01-byte-lane-registers-h{hart}"),
                &emitter.registers.ordinary(),
            )
            .map_err(|error| {
                FragmentValidationError::ResourceViolation(error.to_string())
            })?;
        // A failed randomized iteration aborts this whole paired candidate,
        // so its rollback boundary starts before any of this hart's slot
        // streams are entered in the manifest ledger.
        let body_stream_checkpoint = context.random_stream_checkpoint();
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x4c41_4e45_0000,
            0,
            0x4c41_4e45_0000 ^ u64::from(hart),
        );
        let lane_order_rng = context.rng_for_slot_compatible(
            hart,
            RNG_SLOT_BYTE_LANE_ORDER,
            0,
            RNG_SLOT_BYTE_LANE_ORDER ^ u64::from(hart),
        );
        let operations = if randomized_body {
            Some(AluOperationCycle::for_slot(
                context,
                &mut rng,
                AluSlotContract::LeftInput,
            )?)
        } else {
            None
        };
        let mut producer_rng = context.rng_for_slot_compatible(
            hart,
            RNG_SLOT_BYTE_LANE_ALU_PRODUCER,
            0,
            0x4c41_4e45_5052_4f44 ^ u64::from(hart),
        );
        let producer_operations = if randomized_body {
            Some(AluOperationCycle::for_slot(
                context,
                &mut producer_rng,
                AluSlotContract::LeftInput,
            )?)
        } else {
            None
        };
        // V13 adds one bounded consumer after the internal JOIN. Its isolated
        // slot stream leaves the byte-lane producer, access-order and older
        // descriptor streams unchanged.
        let randomized_wide_read_consumer = randomized_body
            && context.spec.rng_scheme.uses_isolated_v13_behavior();
        let wide_read_consumer_stream_checkpoint = context.random_stream_checkpoint();
        let mut wide_read_consumer_rng = context.rng_for_slot_compatible(
            hart,
            RNG_SLOT_BYTE_LANE_WIDE_READ_CONSUMER,
            0,
            RNG_SLOT_BYTE_LANE_WIDE_READ_CONSUMER ^ u64::from(hart),
        );
        let mut wide_read_consumer_operations = if randomized_wide_read_consumer {
            Some(AluOperationCycle::for_slot(
                context,
                &mut wide_read_consumer_rng,
                AluSlotContract::LeftInput,
            )?)
        } else {
            None
        };
        let registers = emitter.registers;
        let stem = format!("{}_h{hart}", context.label_stem);
        if hart == 0 {
            emitter.store_at(0, word, rw_base).map_err(emit_error)?;
        }
        super::ready(&mut emitter, context)?;
        // After READY every earlier access is visible; the pair join below is
        // what orders each hart's wide read after the peer's lane writes.
        let lanes = usize::from(word) / 2;
        let mut lane_order: Vec<usize> = (0..lanes).collect();
        // At least one store per owned lane; longer budgets revisit only the
        // same hart's lanes, so byte ownership remains exclusive until JOIN.
        let mut iteration_state = ByteLaneIterationState {
            lane_order: (0..lanes).collect(),
            lane_order_rng,
            producer_rng,
            producer_operations,
            consumer_operations: operations,
        };
        for step in 0..context.spec.body_length.max(lanes) {
            let lane_index = step % lanes;
            let mut emit_iteration = |
                emitter: &mut crate::fragments::emitter::HartEmitter,
                rng: &mut crate::fragments::rng::SplitMix64,
                state: &mut ByteLaneIterationState,
                resources: Option<&mut FragmentResourceAllocator>,
            | -> Result<(), FragmentValidationError> {
                if randomized_body && lane_index == 0 {
                    // Each pass still writes every lane owned by this hart
                    // once, but the order is independently shuffled per
                    // pass. The peer owns the opposite parity, so this cannot
                    // introduce overlap. Keeping the shuffle inside the slot
                    // transaction makes a rejected iteration replayable.
                    for remaining in (1..lanes).rev() {
                        let swap_index = state.lane_order_rng.index(remaining + 1);
                        state.lane_order.swap(remaining, swap_index);
                    }
                }
                let owned_lane = if randomized_body {
                    state.lane_order[lane_index]
                } else {
                    lane_index
                };
                let lane = (owned_lane * 2 + hart as usize) as u64;
                if let Some(resources) = resources {
                    resources
                        .reserve_bytes_with_alias_policy(
                            FragmentMemoryRole::SharedReadWrite,
                            format!("s01-byte-lane-owner-h{hart}"),
                            &shared_object,
                            ByteRange::new(rw_base + lane, 1),
                            FragmentResourceAliasPolicy::SameOwnerSameRole,
                        )
                        .map_err(|error| {
                            FragmentValidationError::ResourceViolation(error.to_string())
                        })?;
                }
                emitter
                    .byte_address_at(rw_base + lane)
                    .map_err(emit_error)?;
                if let Some(producer_operations) = state.producer_operations.as_mut() {
                    let operation = producer_operations.next(&mut state.producer_rng);
                    let producer_span =
                        format!("{BYTE_LANE_RANDOM_PRODUCER_SPAN_PREFIX}h{hart}-step{step}");
                    emitter.with_scene_span_named(producer_span, |emitter| {
                        emit_operation_in_slot(
                            emitter,
                            &mut state.producer_rng,
                            &operation,
                            registers.value,
                            registers.accumulator,
                            registers.result,
                            AluSlotContract::LeftInput,
                        )
                    })?;
                } else {
                    emitter
                        .li(registers.value, rng.constant() & 0xff, None)
                        .map_err(emit_error)?;
                }
                emitter
                    .store(registers.value, 1, rw_base + lane)
                    .map_err(emit_error)?;
                emitter
                    .load_at(registers.result, 1, false, rw_base + lane)
                    .map_err(emit_error)?;
                if let Some(operations) = state.consumer_operations.as_mut() {
                    let operation = operations.next(rng);
                    emit_library_or_existing_alu_consumer(
                        context,
                        emitter,
                        rng,
                        &operation,
                        registers.accumulator,
                        registers.result,
                        registers.result,
                        AluSlotContract::LeftInput,
                    )?;
                }
                Ok(())
            };
            if randomized_body && context.spec.body_length > 0 {
                let span_id = format!(
                    "{BYTE_LANE_RANDOM_ITERATION_SPAN_PREFIX}h{hart}-step{step}"
                );
                context.with_randomized_slot_named_using_resource_state(
                    &mut emitter,
                    span_id,
                    &mut rng,
                    body_stream_checkpoint,
                    &mut iteration_state,
                    &mut resource_allocator,
                    |emitter, rng, state, resources| {
                        emit_iteration(emitter, rng, state, Some(resources))
                    },
                )?;
            } else {
                emit_iteration(&mut emitter, &mut rng, &mut iteration_state, None)?;
            }
        }
        let peer = 1 - hart as usize;
        emitter
            .pair_join(
                join[hart as usize],
                join[peer],
                context.control_words[hart as usize],
                context.control_words[peer],
                &stem,
            )
            .map_err(emit_error)?;
        // After the join every lane write is visible, so the whole-word read
        // has one image on every conforming CPU. It is emitted before the
        // fragment's DONE marker.
        if wide_read_consumer_operations.is_some() {
            // Keep the full-word load outside the randomized span. The Scene
            // span denotes only the post-JOIN ALU consumer whose input comes
            // from this load; including address setup and the load itself
            // made the recorded span begin before the consumer and violated
            // the verifier's exact producer/consumer boundary.
            emitter.data_address_at(rw_base).map_err(emit_error)?;
            emitter
                .load(registers.result, word, false, rw_base, false)
                .map_err(emit_error)?;
            context.with_randomized_slot_using_rng(
                &mut emitter,
                BYTE_LANE_WIDE_READ_CONSUMER_SPAN_ID,
                &mut wide_read_consumer_rng,
                wide_read_consumer_stream_checkpoint,
                &mut wide_read_consumer_operations,
                |emitter, consumer_rng, operations| {
                    let operation = operations
                        .as_mut()
                        .expect("randomized wide-read slot has an ALU cycle")
                        .next(consumer_rng);
                    emit_library_or_existing_alu_consumer(
                        context,
                        emitter,
                        consumer_rng,
                        &operation,
                        registers.accumulator,
                        registers.result,
                        registers.accumulator,
                        AluSlotContract::LeftInput,
                    )
                },
            )?;
        } else {
            emitter.data_address_at(rw_base).map_err(emit_error)?;
            emitter
                .load(registers.result, word, false, rw_base, false)
                .map_err(emit_error)?;
            emitter
                .alu(
                    "xor",
                    registers.accumulator,
                    registers.accumulator,
                    registers.result,
                )
                .map_err(emit_error)?;
        }
        poll_sites.push(PollSite {
            hart,
            offset: join[peer],
            width_bytes: 4,
            published_value: 1,
        });
        emitters.push(emitter);
    }

    let mut shared = ByteSet::new();
    shared.insert(ByteRange::new(rw_base, u64::from(word)));
    finish_fragment(context, variant, emitters, poll_sites, shared)
}

/// Hart 0 builds the shared table at run time; the peer reads it only after the
/// READY rendezvous.
///
/// This is the manual's B2. Hart 0 writes every table slot, both harts meet at
/// the READY rendezvous, and only then do they read. The table has exactly one
/// writer and no body writer, so both harts' loads observe the same image.
fn shared_table_read(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    if hart_count != 2 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the shared-table read is defined for exactly two harts".to_string(),
        ));
    }
    let word = context.word_width();
    let rw_base = context.shared_rw_base;
    let rw_size = context.shared_rw_size;
    let slots = B2_TABLE_INIT_PRODUCER_COUNT as u64;
    if rw_size < slots * u64::from(word) {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "the shared-table read needs {} bytes of shared window, found {rw_size}",
            slots * u64::from(word)
        )));
    }
    let reads = context.core_body_iterations();
    let span = slots * u64::from(word);
    let widths: Vec<_> = context
        .spec
        .access_widths
        .iter()
        .copied()
        .filter(|width| u64::from(*width) <= span)
        .filter(|width| !supported_load_signedness(context, *width).is_empty())
        .collect();
    if widths.is_empty() {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the shared table cannot fit an admitted load width".into(),
        ));
    }

    let mut emitters = Vec::with_capacity(2);
    let mut resource_allocator = FragmentResourceAllocator::new(&context.spec.resources)
        .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
    let shared_object = context.spec.resources.shared_rw_mem.object_id.clone();
    for hart in 0..hart_count {
        let mut emitter = emitter_for(hart, context);
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x5441_424c_4500,
            0,
            0x5441_424c_4500 ^ u64::from(hart),
        );
        let mut order_rng = context.rng_for_slot_compatible(
            hart,
            RNG_SLOT_TABLE_READ_ORDER,
            0,
            RNG_SLOT_TABLE_READ_ORDER ^ u64::from(hart),
        );
        let mut width_rng = context.rng_for_slot_compatible(
            hart,
            RNG_SLOT_TABLE_READ_WIDTH,
            0,
            RNG_SLOT_TABLE_READ_WIDTH ^ u64::from(hart),
        );
        let mut address_rng = context.rng_for_slot_compatible(
            hart,
            RNG_SLOT_TABLE_ADDRESS_PRODUCER,
            0,
            RNG_SLOT_TABLE_ADDRESS_PRODUCER ^ u64::from(hart),
        );
        let mut address_producers = TableAddressProducerCycle::new(context);
        let indexed_reads = context.spec.rng_scheme.uses_isolated_v3_behavior()
            && context.randomization_enabled()
            && widths.iter().all(|width| width.is_power_of_two())
            && address_producers.can_build_bounded_address(context);
        let mut access_forms = (context.spec.rng_scheme.uses_isolated_v3_behavior()
            && context.randomization_enabled())
        .then(|| SharedLoadFormCycle::new(context, &widths, &mut width_rng));
        let mut producer_rng = context.rng_for_slot_compatible(
            hart,
            RNG_SLOT_TABLE_PRODUCER,
            0,
            RNG_SLOT_TABLE_PRODUCER ^ u64::from(hart),
        );
        let mut producer_operations = if hart == 0 && context.randomization_enabled() {
            Some(AluOperationCycle::for_slot(
                context,
                &mut producer_rng,
                AluSlotContract::LeftInput,
            )?)
        } else {
            None
        };
        let (operations, chained_consumer) = load_consumer_operations(context, &mut rng)?;
        let registers = emitter.registers;
        // The table is hart 0's INIT work, so it is complete before the READY
        // rendezvous orders the peer's loads after it. The peer has no INIT
        // work at all.
        if hart == 0 {
            for slot in 0..slots {
                let offset = rw_base + slot * u64::from(word);
                emitter.data_address_at(offset).map_err(emit_error)?;
                if let Some(producer_operations) = producer_operations.as_mut() {
                    // Build each table word from request-supported ALU work.
                    // The table has one INIT writer, and READY still orders
                    // every peer load after all four resulting stores.
                    let operation = producer_operations.next(&mut producer_rng);
                    let producer_span = format!(
                        "{B2_TABLE_INIT_PRODUCER_SPAN_PREFIX}h{hart}-i{slot}"
                    );
                    emitter.with_scene_span_named(producer_span, |emitter| {
                        emitter
                            .li(registers.accumulator, producer_rng.constant(), None)
                            .map_err(emit_error)?;
                        emitter
                            .li(registers.result, producer_rng.constant(), None)
                            .map_err(emit_error)?;
                        emit_operation_in_slot_with_role(
                            emitter,
                            &mut producer_rng,
                            &operation,
                            registers.value,
                            registers.accumulator,
                            registers.result,
                            AluSlotContract::LeftInput,
                            riscv_instruction_types::FragmentInstructionRole::RequiredStep,
                        )?;
                        emitter
                            .store(registers.value, word, offset)
                            .map_err(emit_error)
                    })?;
                } else {
                    emitter
                        .li(registers.value, rng.constant(), None)
                        .map_err(emit_error)?;
                    emitter
                        .store(registers.value, word, offset)
                        .map_err(emit_error)?;
                }
            }
        }
        // Keep an ordinary, compared address-index value live across the
        // stable reads. Each following producer updates it, then a fixed mask
        // clamps it to a naturally aligned slot in this initialized table.
        let mut address_value = if indexed_reads {
            let value = xlen_constant(address_rng.constant(), context.request.xlen);
            emitter
                .li(registers.result, value, None)
                .map_err(emit_error)?;
            value
        } else {
            0
        };
        let mut body_state = SharedTableReadBodyState {
            order_rng,
            width_rng,
            address_rng,
            address_producers,
            access_forms,
            operations,
            chained_consumer,
            address_value,
        };
        super::ready(&mut emitter, context)?;
        // Both harts read the table after the rendezvous; every load is
        // ordered after hart 0's initialization. In V3, request-supported
        // immediate operations now also produce each load address through a
        // bounded index recurrence; older replay schemes keep their exact
        // fixed-address stream.
        let stream_checkpoint = context.random_stream_checkpoint();
        let emit_body = |emitter: &mut super::super::emitter::HartEmitter,
                         rng: &mut crate::fragments::rng::SplitMix64,
                         state: &mut SharedTableReadBodyState,
                         resources: &mut FragmentResourceAllocator|
         -> Result<(), FragmentValidationError> {
        resources
            .reserve_register_list(
                hart,
                FragmentRegisterRole::Writable,
                format!("b2-shared-table-registers-h{hart}"),
                &registers.ordinary(),
            )
            .map_err(|error| {
                FragmentValidationError::ResourceViolation(error.to_string())
            })?;
        // The table's address producer can select any initialized word in
        // this envelope. Keep the reservation in the same transaction as the
        // producer/load/consumer slot so a rejected candidate cannot retain
        // a stale physical-byte claim.
        resources
            .reserve_bytes_with_alias_policy(
                FragmentMemoryRole::SharedReadWrite,
                "b2-shared-table-snapshot",
                &shared_object,
                ByteRange::new(rw_base, span),
                FragmentResourceAliasPolicy::SameOwnerSameRole,
            )
            .map_err(|error| {
                FragmentValidationError::ResourceViolation(error.to_string())
            })?;
        let private_object = context
            .spec
            .resources
            .private_mem
            .get(hart as usize)
            .ok_or_else(|| {
                FragmentValidationError::ResourceViolation(format!(
                    "private-memory permission is missing for hart {hart}"
                ))
            })?;
        resources
            .reserve_bytes_with_alias_policy(
                FragmentMemoryRole::Private(hart),
                format!("b2-shared-table-result-h{hart}"),
                &private_object.object_id,
                ByteRange::new(
                    context.private_bases[hart as usize],
                    u64::from(context.word_width()),
                ),
                FragmentResourceAliasPolicy::SameOwnerSameRole,
            )
            .map_err(|error| {
                FragmentValidationError::ResourceViolation(error.to_string())
            })?;
        for step in 0..reads {
            let iteration_start = emitter.traceable_count();
            let (width, signed) = if let Some(access_forms) = state.access_forms.as_mut() {
                access_forms.next(&mut state.width_rng)
            } else {
                let width = if context.spec.rng_scheme.uses_isolated_v3_behavior() {
                    *state.width_rng.pick(&widths)
                } else {
                    *rng.pick(&widths)
                };
                let signedness = supported_load_signedness(context, width);
                let signed = select_load_signedness(
                    &signedness,
                    context.randomization_enabled(),
                    &mut state.order_rng,
                    step,
                );
                (width, signed)
            };
            let sub_slots = span / u64::from(width);
            // Opposite scan directions and mixed widths observe the same
            // initialized bytes while giving both harts distinct load streams.
            let slot = if context.randomization_enabled() {
                state.order_rng.below(sub_slots)
            } else if hart == 0 {
                step as u64 % sub_slots
            } else {
                sub_slots - 1 - step as u64 % sub_slots
            };
            let (offset, loaded_register, dynamic_address) = if indexed_reads {
                let operation = state.address_producers
                    .next(&mut state.address_rng)
                    .expect("a bounded table address requires an admitted producer");
                state.address_value = emit_table_address_producer(
                    emitter,
                    &mut state.address_rng,
                    &operation,
                    registers.result,
                    state.address_value,
                )?;
                let slots_power_of_two = 1u64 << (63 - sub_slots.leading_zeros());
                let index_mask = slots_power_of_two - 1;
                emitter
                    .alu_imm(
                        "andi",
                        registers.result,
                        registers.result,
                        index_mask as i64,
                    )
                    .map_err(emit_error)?;
                state.address_value &= index_mask;
                // The selected seed has one concrete masked index, but the
                // table contract covers every slot admitted by this mask.
                // Keep that conservative range so the following shift/add
                // reconstructs the complete aligned address envelope.
                emitter
                    .widen_deterministic_scalar_range(registers.result, index_mask)
                    .map_err(emit_error)?;
                let shift = width.trailing_zeros();
                if shift != 0 {
                    emitter
                        .alu_imm("slli", registers.result, registers.result, i64::from(shift))
                        .map_err(emit_error)?;
                    state.address_value = state.address_value.wrapping_shl(shift);
                }
                emitter.data_address_at(rw_base).map_err(emit_error)?;
                // The selector's abstract range is deliberately widened
                // above so the dynamic memory contract covers every table
                // slot. Keep the generated seed's concrete relocated
                // address as the comparison effect for this typed GPR write;
                // the sealed verifier independently reconstructs that same
                // concrete addend from the instruction stream.
                emitter
                    .instruction(
                        &format!(
                            "add x{}, x{}, x{}",
                            registers.address, registers.address, registers.result
                        ),
                        Some(registers.address),
                        Some(MultihartComparisonEffect::RelocatedAddress {
                            symbol: DATA_SYMBOL.into(),
                            addend: rw_base
                                .checked_add(state.address_value)
                                .ok_or_else(|| {
                                    FragmentValidationError::ResourceViolation(
                                        "shared-table concrete address overflows".into(),
                                    )
                                })? as i64,
                        }),
                    )
                    .map_err(emit_error)?;
                let domain = emitter.address_domain(registers.address).ok_or_else(|| {
                    FragmentValidationError::ResourceViolation(
                        "shared-table dynamic address lost its symbol-relative domain".into(),
                    )
                })?;
                let expected_maximum = rw_base
                    .checked_add(
                        (slots_power_of_two - 1)
                            .checked_mul(u64::from(width))
                            .ok_or_else(|| {
                                FragmentValidationError::ResourceViolation(
                                    "shared-table dynamic address range overflows".into(),
                                )
                            })?,
                    )
                    .ok_or_else(|| {
                        FragmentValidationError::ResourceViolation(
                            "shared-table dynamic address range overflows".into(),
                        )
                    })?;
                let envelope_end = domain
                    .maximum_offset
                    .checked_add(u64::from(width))
                    .ok_or_else(|| {
                        FragmentValidationError::ResourceViolation(
                            "shared-table dynamic footprint overflows".into(),
                        )
                    })?;
                let table_end = rw_base.checked_add(span).ok_or_else(|| {
                    FragmentValidationError::ResourceViolation(
                        "shared-table object range overflows".into(),
                    )
                })?;
                let expected_step = if slots_power_of_two > 1 {
                    u64::from(width)
                } else {
                    0
                };
                if domain.minimum_offset != rw_base
                    || domain.maximum_offset != expected_maximum
                    || domain.step_bytes != expected_step
                    || envelope_end > table_end
                    || state.address_value % u64::from(width) != 0
                    || state.address_value
                        .checked_add(u64::from(width))
                        .is_none_or(|end| end > span)
                {
                    return Err(FragmentValidationError::ResourceViolation(format!(
                        "shared-table dynamic footprint [{}, {}) with step {} is not a naturally aligned subset of [{rw_base}, {table_end})",
                        domain.minimum_offset, envelope_end, domain.step_bytes
                    )));
                }
                let envelope = ByteRange {
                    start: domain.minimum_offset,
                    end: envelope_end,
                };
                (
                    rw_base + state.address_value,
                    registers.value,
                    Some(LocalDynamicAddress {
                        base_register: registers.address,
                        displacement: 0,
                        domain,
                        envelope,
                    }),
                )
            } else {
                let offset = rw_base + slot * u64::from(width);
                emitter.data_address_at(offset).map_err(emit_error)?;
                (offset, registers.result, None)
            };
            emitter.load(loaded_register, width, signed, offset, false)
                .map_err(emit_error)?;
            if let Some(dynamic_address) = dynamic_address {
                emitter
                    .mark_last_instruction_dynamic(dynamic_address)
                    .map_err(emit_error)?;
            }
            let operation = state.operations.next(rng);
            emit_load_consumer(
                context,
                emitter,
                rng,
                &operation,
                registers.accumulator,
                loaded_register,
                state.chained_consumer,
            )?;
            emit_private_table_read_result_writeback(
                context,
                emitter,
                hart,
                registers.accumulator,
            )?;
            emitter
                .record_scene_span_from(
                    format!("{SHARED_TABLE_READ_ITERATION_SPAN_PREFIX}h{hart}-i{step}"),
                    iteration_start,
                )
                .map_err(emit_error)?;
        }
        Ok(())
        };
        if context.randomization_enabled() {
            context.with_randomized_slot_using_resource_state(
                &mut emitter,
                SHARED_TABLE_READ_BODY_SPAN_ID,
                &mut rng,
                stream_checkpoint,
                &mut body_state,
                &mut resource_allocator,
                emit_body,
            )?;
        } else {
            context.with_candidate_using_resource_state(
                &mut emitter,
                &mut rng,
                stream_checkpoint,
                &mut body_state,
                &mut resource_allocator,
                emit_body,
            )?;
        }
        emitters.push(emitter);
    }

    let mut shared = ByteSet::new();
    shared.insert(ByteRange::new(rw_base, slots * u64::from(word)));
    finish_fragment(context, variant, emitters, Vec::new(), shared)
}

/// Resolve the opcode domain for a load consumer. New descriptors retain all
/// request-supported operations that consume at least one GPR input; binary
/// forms combine the preceding accumulator with the current load, while unary
/// and immediate forms use the load as their source. Older persisted
/// descriptors retain their narrower historical two-input-first selection.
fn load_consumer_operations(
    context: &FragmentBuildContext<'_>,
    rng: &mut crate::fragments::rng::SplitMix64,
) -> Result<(AluOperationCycle, bool), FragmentValidationError> {
    if context.randomization_enabled() {
        if context.spec.rng_scheme.uses_isolated_v3_behavior() {
            return Ok((
                AluOperationCycle::for_slot(context, rng, AluSlotContract::LeftInput)?,
                true,
            ));
        }
        if let Ok(operations) =
            AluOperationCycle::for_slot(context, rng, AluSlotContract::BothInputs)
        {
            return Ok((operations, true));
        }
    }
    Ok((
        AluOperationCycle::for_slot(context, rng, AluSlotContract::LeftInput)?,
        // The fixed fallback is XOR; preserve `accumulator XOR loaded` in
        // shared-table-read when randomization is disabled.
        !context.randomization_enabled(),
    ))
}

/// Emit the ordinary result consumer for one completed shared-data load.
/// Binary opcodes read both the running accumulator and the current load;
/// unary/immediate opcodes consume the load as their source. The legacy
/// fallback mode preserves its prior one-input behavior, and randomization-off
/// keeps the fixed XOR recurrence.
fn emit_load_consumer(
    context: &FragmentBuildContext<'_>,
    emitter: &mut super::super::emitter::HartEmitter,
    rng: &mut crate::fragments::rng::SplitMix64,
    operation: &str,
    accumulator: u8,
    loaded: u8,
    chained: bool,
) -> Result<(), FragmentValidationError> {
    let focused_shape = randomized_focused_integer_alu_shape(operation, emitter.xlen);
    let (shape, reads_destination) = integer_alu_shape(operation, emitter.xlen)
        .map(|shape| (Some(shape), false))
        .unwrap_or_else(|| {
            focused_shape
                .as_ref()
                .map(|shape| (Some(shape.dataflow), shape.reads_destination))
                .unwrap_or((None, false))
        });
    let use_accumulator =
        chained && matches!(shape, Some(IntegerAluShape::Binary)) && !reads_destination;
    emit_library_or_existing_alu_consumer(
        context,
        emitter,
        rng,
        operation,
        accumulator,
        if use_accumulator { accumulator } else { loaded },
        loaded,
        if use_accumulator {
            AluSlotContract::BothInputs
        } else {
            AluSlotContract::LeftInput
        },
    )
}

/// Prefer a typed instruction-library sequence for ordinary scalar ALU
/// consumers. Special focused forms retain their existing dedicated emitter;
/// the adapter rejects rather than rewriting a shape it does not model.
fn emit_library_or_existing_alu_consumer(
    context: &FragmentBuildContext<'_>,
    emitter: &mut super::super::emitter::HartEmitter,
    rng: &mut crate::fragments::rng::SplitMix64,
    operation: &str,
    destination: u8,
    left: u8,
    right: u8,
    contract: AluSlotContract,
) -> Result<(), FragmentValidationError> {
    let Some(shape) = integer_alu_shape(operation, emitter.xlen) else {
        return emit_operation_in_slot(
            emitter,
            rng,
            operation,
            destination,
            left,
            right,
            contract,
        );
    };
    let sources = match shape {
        IntegerAluShape::Binary => vec![left, right],
        IntegerAluShape::Unary | IntegerAluShape::Immediate { .. } => vec![left],
        IntegerAluShape::ImmediateOnly { .. } => Vec::new(),
    };
    super::reg::emit_library_generated_integer_operation_in_slot(
        context,
        emitter,
        rng,
        operation,
        destination,
        &sources,
        contract,
    )
}

/// Preserve each randomized shared-table-read result through an ordinary
/// private memory effect. This variant keeps the table read-only and writes
/// only the hart's own first private word after consuming the load. Reusing
/// that word keeps this slot bounded independently of the body length.
fn emit_private_table_read_result_writeback(
    context: &FragmentBuildContext<'_>,
    emitter: &mut super::super::emitter::HartEmitter,
    hart: u32,
    result_register: u8,
) -> Result<(), FragmentValidationError> {
    if !context.randomization_enabled() || context.spec.body_length == 0 {
        return Ok(());
    }
    let width = context.word_width();
    let store_mnemonic = if width == 8 { "sd" } else { "sw" };
    if !context.request.supports_instruction(store_mnemonic) {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "shared-read result writeback requires `{store_mnemonic}` support"
        )));
    }
    if context.private_size < u64::from(width) {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "shared-read result writeback requires one private word per hart".into(),
        ));
    }
    let offset = context.private_bases[hart as usize];
    emitter
        .store_at(result_register, width, offset)
        .map_err(emit_error)
}

/// Return only load signedness forms admitted by the bound ISA request. Derive
/// the forms from the same catalog-backed API used by the other memory
/// builders instead of guessing an unsigned/signed pair from width alone.
fn supported_load_signedness(context: &FragmentBuildContext<'_>, width: u8) -> Vec<bool> {
    context
        .request
        .supported_scalar_memory_opcodes()
        .into_iter()
        .filter_map(|mnemonic| {
            let (form_width, is_store, is_signed) =
                context.request.scalar_memory_operation(&mnemonic)?;
            (form_width == width && !is_store).then_some(is_signed)
        })
        .collect()
}

fn select_load_signedness(
    forms: &[bool],
    randomized: bool,
    rng: &mut crate::fragments::rng::SplitMix64,
    step: usize,
) -> bool {
    if randomized {
        return *rng.pick(forms);
    }
    let original = step % 2 == 0;
    forms
        .iter()
        .copied()
        .find(|form| *form == original)
        .unwrap_or(forms[0])
}
