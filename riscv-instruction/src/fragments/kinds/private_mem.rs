//! `PRIVATE_MEM`: owner-private load/store/AMO.
//!
//! Every access stays inside one hart's own window. The peer never touches
//! those bytes, so no legal interleaving can change a load value, a stored
//! byte or an AMO old value. The validator re-derives the byte ranges from the
//! emitted accesses, so a wide store that would reach into the peer's window
//! is rejected rather than trusted.
//!
//! The variants differ in *which* private path they stress, not in what they
//! prove: a mixed-width access stream, a store-to-load merge inside one hart,
//! and a forwarding guard at a non-overlapping address that shares index bits.
//!
//! Every width this file emits is bounded by the hart's own window and by the
//! XLEN's legal widths, so an RV32 configuration never receives an `sd`.

use super::reg::{
    AluOperationCycle, AluSlotContract, emit_operation, emit_operation_in_slot,
    emit_library_generated_integer_operation_in_slot, emit_operation_in_slot_with_role,
    has_positive_weight_operation_for_slot,
};
use super::{FragmentBuildContext, VariantShape, emit_error, emitter_for, finish_fragment};
use crate::RiscvInstruction;
use crate::catalog_audit::checked_in_instruction_catalog;
use crate::fragments::effect::PairFragment;
use crate::fragments::emitter::{HartEmitter, LocalDynamicAddress};
use crate::fragments::resource::{
    ByteRange, ByteSet, FragmentMemoryRole, FragmentRegisterRole,
    FragmentResourceAliasPolicy, FragmentResourceAllocator,
};
use crate::fragments::scene_ir::SceneMemoryRole;
use crate::fragments::rng::SplitMix64;
use crate::fragments::spec::{
    DataflowRelationGoal, FragmentCapabilities, IntegerAluShape, integer_alu_shape,
};
use crate::fragments::symbolic::AddressDomain;
use crate::fragments::validate::FragmentValidationError;
use riscv_instruction_schema::{
    AssemblySyntax, ISABase, MemoryAccessKind, MemoryConcurrencyClass, OperandKind, RegisterBank,
};
use riscv_instruction_types::{
    AsmDecodeWithContext, FragmentInstructionRole, MultihartComparisonEffect,
};

const PRIVATE_MEMORY_RANDOMIZED_BODY_SPAN_ID: &str = "b1-private-memory-randomized-body";
/// Stable isolated stream identity for V32 ordinary B1 memory inputs.
const PRIVATE_MEMORY_INIT_SLOT_ID: u64 = 0x4231_5F49_4E49_5432;

/// Derive the ordinary AMO operation domain from actual catalogued forms.
///
/// The selected base spelling must be present for the requested width and
/// enabled extensions. aq/rl aliases collapse to the same functional
/// operation. Compare-and-swap is intentionally omitted here: this builder
/// does not establish rd as the expected-value input, so a CAS could fail and
/// make its memory-write event optional.
fn admitted_amo_operations(context: &FragmentBuildContext<'_>, width: u8) -> Vec<String> {
    let suffix = match (width, context.request.xlen) {
        (1, _) => "b",
        (2, _) => "h",
        (4, _) => "w",
        (8, riscv_instruction_types::XLen::X64) => "d",
        _ => return Vec::new(),
    };
    let catalog = checked_in_instruction_catalog();
    let mut operations = std::collections::BTreeSet::new();
    for instruction in catalog {
        let Some(tail) = instruction.name.strip_prefix("amo") else {
            continue;
        };
        let Some((operation, form)) = tail.split_once('.') else {
            continue;
        };
        if operation.is_empty()
            || matches!(
                instruction
                    .semantics
                    .concurrency
                    .as_ref()
                    .map(|info| info.class),
                Some(MemoryConcurrencyClass::CompareAndSwap)
            )
        {
            continue;
        }
        if form != suffix && !form.starts_with(&format!("{suffix}.")) {
            continue;
        }
        let base_mnemonic = format!("amo{operation}.{suffix}");
        if catalog
            .iter()
            .any(|candidate| candidate.name == base_mnemonic)
            && context.request.supports_instruction(&base_mnemonic)
        {
            operations.insert(operation.to_string());
        }
    }
    operations.into_iter().collect()
}

/// Emit one B1 dataflow operation through the checked-in typed instruction
/// generator when the descriptor opts into V37. The V37 adapter is limited to
/// ordinary catalog-derived integer ALU shapes; constrained focused forms
/// retain the existing operand-aware emitter, which independently validates
/// their exact decoded operands and effects. Older RNG schemes and zero/off
/// requests always use the historical emitter path.
fn emit_private_memory_dataflow_operation(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
    operation: &str,
    destination: u8,
    left: u8,
    right: u8,
    contract: AluSlotContract,
    use_instruction_library: bool,
) -> Result<(), FragmentValidationError> {
    if use_instruction_library {
        if let Some(shape) = integer_alu_shape(operation, context.request.xlen) {
            let sources = match shape {
                IntegerAluShape::Unary | IntegerAluShape::Immediate { .. } => vec![left],
                IntegerAluShape::Binary => vec![left, right],
                IntegerAluShape::ImmediateOnly { .. } => Vec::new(),
            };
            return emit_library_generated_integer_operation_in_slot(
                context,
                emitter,
                rng,
                operation,
                destination,
                &sources,
                contract,
            );
        }
    }

    emit_operation_in_slot(
        emitter,
        rng,
        operation,
        destination,
        left,
        right,
        contract,
    )
}

pub(super) const VARIANTS: &[VariantShape] = &[
    VariantShape {
        name: "private-memory-mix",
        requires: FragmentCapabilities::none(),
        shared_bytes: 8,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "store-merge",
        requires: FragmentCapabilities::none(),
        shared_bytes: 8,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "forwarding-guard",
        requires: FragmentCapabilities::none(),
        shared_bytes: 8,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "split-access",
        requires: FragmentCapabilities {
            misaligned_complete: true,
            ..FragmentCapabilities::none()
        },
        shared_bytes: 8,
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
        "store-merge" => store_merge(context, variant.name),
        "forwarding-guard" => forwarding_guard(context, variant.name),
        "split-access" => split_access(context, variant.name),
        _ => private_memory_mix(context, variant.name),
    }
}

/// The private bytes the shape may address, clamped to the access widths the
/// configuration and the XLEN actually allow.
struct PrivateWindow {
    base: u64,
    size: u64,
    /// Largest ordinary access width legal here.
    word: u8,
}

/// A guest-computed private address. Legacy RNG streams retain their exact
/// historical address expression; V3/V4 use a bounded comparison selector,
/// while V5 masks an ordinary randomized ALU result into the same envelope.
#[derive(Debug, Clone, Copy)]
enum PrivateIndexPlan {
    Exact {
        expected_offset: u64,
        seed: u64,
        mask: u64,
        shift: u8,
    },
    Bounded {
        expected_offset: u64,
        first_slot_offset: u64,
        selector_left: [u64; 3],
        selector_right: [u64; 3],
        selector_bits: u8,
        slot_count: u8,
        shift: u8,
    },
}

impl PrivateIndexPlan {
    /// A concrete address used only by the existing per-instruction access
    /// record. For a bounded access the true footprint is its envelope, not
    /// this representative byte offset.
    fn representative_offset(self) -> u64 {
        match self {
            Self::Exact {
                expected_offset, ..
            } => expected_offset,
            Self::Bounded {
                expected_offset, ..
            } => expected_offset,
        }
    }

    fn footprint(self, width: u8) -> ByteRange {
        match self {
            Self::Exact {
                expected_offset, ..
            } => ByteRange::new(expected_offset, u64::from(width)),
            Self::Bounded {
                first_slot_offset,
                slot_count,
                ..
            } => ByteRange::new(first_slot_offset, u64::from(width) * u64::from(slot_count)),
        }
    }

    fn is_bounded(self) -> bool {
        matches!(self, Self::Bounded { .. })
    }
}

/// Pick a naturally aligned AMO address from one hart's own initialized
/// window. Alignment is computed from the physical base, not from an assumed
/// allocator alignment, and the complete access must fit inside `usable`.
fn private_amo_offset(
    window: &PrivateWindow,
    usable: u64,
    width: u8,
    selector: u64,
) -> Option<u64> {
    let width = u64::from(width);
    if width == 0 || width > usable {
        return None;
    }
    let first_aligned = (width - window.base % width) % width;
    let last_start = usable - width;
    if first_aligned > last_start {
        return None;
    }
    let aligned_slots = (last_start - first_aligned) / width + 1;
    Some(window.base + first_aligned + selector % aligned_slots * width)
}

/// Cycle through the request's admitted ordinary access widths before
/// repeating one. Randomizing the order gives different seeds different
/// width sequences, while a short body still covers as many distinct widths
/// as its budget permits. The V3 caller supplies a width-specific RNG stream
/// so this coverage improvement does not perturb address, payload or opcode
/// choices in the existing slot stream.
struct PrivateAccessWidthCycle {
    widths: Vec<u8>,
    order: Vec<u8>,
    next: usize,
}

impl PrivateAccessWidthCycle {
    fn new(widths: &[u8]) -> Self {
        Self {
            widths: widths.to_vec(),
            order: Vec::new(),
            next: 0,
        }
    }

    fn next(&mut self, rng: &mut crate::fragments::rng::SplitMix64) -> u8 {
        if self.next == self.order.len() {
            self.order.clone_from(&self.widths);
            // Fisher-Yates gives each cycle a deterministic, seed-specific
            // permutation without selecting an access width outside the
            // descriptor's request-bound domain.
            for index in (1..self.order.len()).rev() {
                let selected = rng.index(index + 1);
                self.order.swap(index, selected);
            }
            self.next = 0;
        }
        let width = self.order[self.next];
        self.next += 1;
        width
    }
}

/// One catalogued scalar GPR load/store form that can be rendered with the
/// fragment's ordinary data/address registers. In addition to the usual
/// offset-bearing forms this admits enabled acquire-load/release-store
/// spellings. Compressed encodings are not used because the sealed fragment
/// assembler explicitly sets `.option norvc`.
#[derive(Debug, Clone)]
struct PrivateScalarMemoryOpcode {
    mnemonic: String,
    width: u8,
    is_store: bool,
    data_operand: String,
    base_operand: String,
    offset_operand: Option<String>,
    template: String,
}

impl PrivateScalarMemoryOpcode {
    fn render(&self, address_register: u8, data_register: u8, displacement: u64) -> Option<String> {
        if self.offset_operand.is_none() && displacement != 0 {
            return None;
        }
        let mut text = self.template.clone();
        text = text.replace(
            &format!("{{{}}}", self.base_operand),
            &format!("x{address_register}"),
        );
        text = text.replace(
            &format!("{{{}}}", self.data_operand),
            &format!("x{data_register}"),
        );
        if let Some(offset_operand) = &self.offset_operand {
            text = text.replace(&format!("{{{offset_operand}}}"), &displacement.to_string());
        }
        (!text.contains('{') && !text.contains('}')).then_some(text)
    }
}

/// Pick all request-supported scalar memory spellings in a seed-specific
/// shuffled cycle.  Cycling rather than drawing independently makes short
/// private-memory streams cover signed/unsigned and ordering forms before
/// repeating one. The candidate set comes from the checked-in
/// instruction catalog plus this exact request's XLEN and extensions.
#[derive(Clone)]
struct PrivateMemoryOpcodeCycle {
    choices: Vec<PrivateScalarMemoryOpcode>,
    order: Vec<usize>,
    next: usize,
}

impl PrivateMemoryOpcodeCycle {
    fn new(choices: Vec<PrivateScalarMemoryOpcode>) -> Self {
        Self {
            choices,
            order: Vec::new(),
            next: 0,
        }
    }

    fn next(
        &mut self,
        rng: &mut crate::fragments::rng::SplitMix64,
    ) -> Option<PrivateScalarMemoryOpcode> {
        if self.choices.is_empty() {
            return None;
        }
        if self.next == self.order.len() {
            self.order = (0..self.choices.len()).collect();
            for index in (1..self.order.len()).rev() {
                let selected = rng.index(index + 1);
                self.order.swap(index, selected);
            }
            self.next = 0;
        }
        let selected = self.order[self.next];
        self.next += 1;
        Some(self.choices[selected].clone())
    }
}

#[derive(Clone)]
struct PrivateMemoryOpcodeCycles {
    loads: Vec<(u8, PrivateMemoryOpcodeCycle)>,
    stores: Vec<(u8, PrivateMemoryOpcodeCycle)>,
}

impl PrivateMemoryOpcodeCycles {
    fn new(forms: &[PrivateScalarMemoryOpcode]) -> Self {
        let widths = forms
            .iter()
            .map(|form| form.width)
            .collect::<std::collections::BTreeSet<_>>();
        let mut loads = Vec::new();
        let mut stores = Vec::new();
        for width in widths {
            let width_loads = forms
                .iter()
                .filter(|form| form.width == width && !form.is_store)
                .cloned()
                .collect::<Vec<_>>();
            let width_stores = forms
                .iter()
                .filter(|form| form.width == width && form.is_store)
                .cloned()
                .collect::<Vec<_>>();
            if !width_loads.is_empty() {
                loads.push((width, PrivateMemoryOpcodeCycle::new(width_loads)));
            }
            if !width_stores.is_empty() {
                stores.push((width, PrivateMemoryOpcodeCycle::new(width_stores)));
            }
        }
        Self { loads, stores }
    }

    fn next(
        &mut self,
        width: u8,
        is_store: bool,
        rng: &mut crate::fragments::rng::SplitMix64,
    ) -> Option<PrivateScalarMemoryOpcode> {
        let cycles = if is_store {
            &mut self.stores
        } else {
            &mut self.loads
        };
        cycles
            .iter_mut()
            .find(|(candidate_width, _)| *candidate_width == width)
            .and_then(|(_, cycle)| cycle.next(rng))
    }
}

/// Derive usable scalar GPR load/store forms from semantic catalog metadata.
/// This deliberately excludes indexed, vector, floating-point, shadow-stack
/// and other special memory families: the private fragment binds one plain
/// integer base and one integer data register and records a fixed byte range.
fn admitted_private_scalar_memory_opcodes(
    context: &FragmentBuildContext<'_>,
    registers: crate::fragments::emitter::FragmentRegisters,
) -> Vec<PrivateScalarMemoryOpcode> {
    let isa_base = match context.request.xlen {
        riscv_instruction_types::XLen::X32 => ISABase::RV32,
        riscv_instruction_types::XLen::X64 => ISABase::RV64,
    };
    let (address_register, load_register, store_register) =
        (registers.address, registers.result, registers.value);
    let mut forms = Vec::new();

    for instruction in checked_in_instruction_catalog() {
        if !instruction.isa_bases.contains(&isa_base)
            || !context.request.supports_instruction(&instruction.name)
            // Hypervisor-virtualized accesses use a guest address-translation
            // context and are not ordinary accesses to this fragment's
            // hart-private data object. They need a dedicated virtualization
            // capsule with explicit guest-memory permissions.
            || context
                .request
                .scalar_memory_operation(&instruction.name)
                .is_none()
            || instruction.semantics.csr.is_some()
            || instruction.semantics.control_flow.is_some()
            || instruction.semantics.touches_floating_point
            || instruction.semantics.touches_vector_registers
            || !instruction
                .semantics
                .floating_point_operand_formats
                .is_empty()
        {
            continue;
        }
        let Some(concurrency) = instruction.semantics.concurrency.as_ref() else {
            continue;
        };
        let (is_store, data_operand_name) = match concurrency.class {
            MemoryConcurrencyClass::PlainLoad | MemoryConcurrencyClass::AcquireLoad => {
                (false, concurrency.result_operand.as_deref())
            }
            MemoryConcurrencyClass::PlainStore | MemoryConcurrencyClass::ReleaseStore => {
                (true, concurrency.data_operand.as_deref())
            }
            _ => continue,
        };
        let Some(data_operand_name) = data_operand_name else {
            continue;
        };
        let Some(memory) = instruction.memory_access.as_ref() else {
            continue;
        };
        if memory.base_register_fixed.is_some() || memory.index_register_operand.is_some() {
            continue;
        }
        let Some(base_operand_name) = memory.base_register_operand.as_deref() else {
            continue;
        };
        let MemoryAccessKind::Fixed { bytes } = memory.access else {
            continue;
        };
        let Ok(width) = u8::try_from(bytes) else {
            continue;
        };
        if !context.request.width_bytes_domain.contains(&width)
            || concurrency
                .access_width_bytes
                .is_some_and(|declared| declared != u16::from(width))
        {
            continue;
        }
        let Some(base_operand) = instruction
            .operands
            .iter()
            .find(|operand| operand.name == base_operand_name)
        else {
            continue;
        };
        let Some(data_operand) = instruction
            .operands
            .iter()
            .find(|operand| operand.name == data_operand_name)
        else {
            continue;
        };
        let (OperandKind::Register(base_register), OperandKind::Register(data_register)) =
            (&base_operand.kind, &data_operand.kind)
        else {
            continue;
        };
        if base_register.bank != RegisterBank::Integer
            || data_register.bank != RegisterBank::Integer
            || !register_operand_accepts(base_operand, isa_base, address_register)
            || !register_operand_accepts(
                data_operand,
                isa_base,
                if is_store {
                    store_register
                } else {
                    load_register
                },
            )
        {
            continue;
        }
        let offset_operand_name = memory.offset_operand.as_deref();
        let offset_operand = if let Some(name) = offset_operand_name {
            let Some(operand) = instruction
                .operands
                .iter()
                .find(|operand| operand.name == name)
            else {
                continue;
            };
            if !matches!(&operand.kind, OperandKind::Immediate(_))
                || !immediate_operand_accepts_zero(operand, isa_base)
            {
                continue;
            }
            Some(name.to_string())
        } else {
            None
        };
        let expected_operands = 2 + usize::from(offset_operand.is_some());
        if instruction.operands.len() != expected_operands
            || instruction.operands.iter().any(|operand| {
                operand.name != base_operand_name
                    && operand.name != data_operand_name
                    && Some(operand.name.as_str()) != offset_operand_name
            })
        {
            continue;
        }
        let AssemblySyntax::Format(template) = &instruction.assembly_syntax else {
            continue;
        };
        if template.split_whitespace().next() != Some(instruction.name.as_str()) {
            continue;
        }
        let form = PrivateScalarMemoryOpcode {
            mnemonic: instruction.name.clone(),
            width,
            is_store,
            data_operand: data_operand_name.to_string(),
            base_operand: base_operand_name.to_string(),
            offset_operand,
            template: template.clone(),
        };
        let data_register = if is_store {
            store_register
        } else {
            load_register
        };
        let Some(assembly) = form.render(address_register, data_register, 0) else {
            continue;
        };
        let decode_context = match context.request.xlen {
            riscv_instruction_types::XLen::X32 => riscv_instruction_types::IsaDecodeContext::RV32,
            riscv_instruction_types::XLen::X64 => riscv_instruction_types::IsaDecodeContext::RV64,
        };
        if RiscvInstruction::decode_asm_with_context(&assembly, decode_context).is_ok() {
            forms.push(form);
        }
    }
    forms.sort_by(|left, right| left.mnemonic.cmp(&right.mnemonic));
    forms
}

fn register_operand_accepts(
    operand: &riscv_instruction_schema::Operand,
    isa_base: ISABase,
    register: u8,
) -> bool {
    let Some(bit_length) = operand.bit_lengths.get(&isa_base).copied() else {
        return false;
    };
    // The fragment's assembler contract disables compressed instruction
    // emission, so only ordinary five-bit GPR fields are candidates.
    let encodable = bit_length == 5 && register < 32;
    encodable && restriction_accepts(operand.restrictions_for(isa_base), i64::from(register))
}

fn immediate_operand_accepts_zero(
    operand: &riscv_instruction_schema::Operand,
    isa_base: ISABase,
) -> bool {
    restriction_accepts(operand.restrictions_for(isa_base), 0)
}

fn restriction_accepts(
    restriction: Option<&riscv_instruction_schema::OperandRestriction>,
    value: i64,
) -> bool {
    restriction.is_none_or(|restriction| {
        restriction
            .min_max
            .is_none_or(|(minimum, maximum)| (minimum..=maximum).contains(&value))
            && !restriction.forbidden_values.contains(&value)
            && restriction.multiple_of.is_none_or(|multiple| {
                i64::try_from(multiple)
                    .is_ok_and(|multiple| multiple != 0 && value.rem_euclid(multiple) == 0)
            })
            && (!restriction.odd_only || value.rem_euclid(2) == 1)
    })
}

fn emit_private_memory_opcode(
    emitter: &mut HartEmitter,
    form: &PrivateScalarMemoryOpcode,
    address_register: u8,
    data_register: u8,
    displacement: u64,
    effective_offset: u64,
    role: FragmentInstructionRole,
) -> Result<(), FragmentValidationError> {
    let assembly = form
        .render(address_register, data_register, displacement)
        .ok_or_else(|| {
            FragmentValidationError::CapabilityUnavailable(format!(
                "{} cannot represent displacement {displacement}",
                form.mnemonic
            ))
        })?;
    emitter
        .instruction_with_memory_slot_role(
            &assembly,
            (!form.is_store).then_some(data_register),
            (!form.is_store).then_some(MultihartComparisonEffect::ComparableRegister),
            role,
        )
        .map_err(emit_error)?;
    emitter.record_access(effective_offset, form.width, form.is_store, false);
    Ok(())
}

#[derive(Debug, Clone)]
struct PrivateAmoChoice {
    width: u8,
    operation: String,
}

#[derive(Clone)]
struct PrivateAmoOperationCycle {
    choices: Vec<PrivateAmoChoice>,
    order: Vec<usize>,
    next: usize,
}

impl PrivateAmoOperationCycle {
    fn new(forms: &[(u8, Vec<String>)]) -> Self {
        let mut choices = forms
            .iter()
            .flat_map(|(width, operations)| {
                operations.iter().map(|operation| PrivateAmoChoice {
                    width: *width,
                    operation: operation.clone(),
                })
            })
            .collect::<Vec<_>>();
        choices.sort_by(|left, right| {
            (left.width, &left.operation).cmp(&(right.width, &right.operation))
        });
        choices
            .dedup_by(|left, right| left.width == right.width && left.operation == right.operation);
        Self {
            choices,
            order: Vec::new(),
            next: 0,
        }
    }

    fn next(&mut self, rng: &mut crate::fragments::rng::SplitMix64) -> Option<PrivateAmoChoice> {
        if self.choices.is_empty() {
            return None;
        }
        if self.next == self.order.len() {
            self.order = (0..self.choices.len()).collect();
            for index in (1..self.order.len()).rev() {
                let selected = rng.index(index + 1);
                self.order.swap(index, selected);
            }
            self.next = 0;
        }
        let selected = self.order[self.next];
        self.next += 1;
        Some(self.choices[selected].clone())
    }
}

/// Mutable random and coverage-cycle state owned by one complete B1 BODY
/// candidate. It is cloneable so a rejected producer/target/consumer chain
/// restores all opcode-order cursors together with the primary slot stream.
#[derive(Clone)]
struct PrivateMemoryRandomizedBodyState {
    access_opcode_rng: SplitMix64,
    amo_rng: SplitMix64,
    memory_opcode_cycles: PrivateMemoryOpcodeCycles,
    amo_operation_cycle: PrivateAmoOperationCycle,
    operations: AluOperationCycle,
}

impl PrivateWindow {
    fn new(context: &FragmentBuildContext<'_>, hart: u32) -> Result<Self, FragmentValidationError> {
        let base = context.private_bases[hart as usize];
        let window = Self {
            base,
            size: context.private_size,
            word: context.word_width(),
        };
        if window.size == 0 || window.base.checked_add(window.size).is_none() {
            return Err(FragmentValidationError::CapabilityUnavailable(
                "the private window must be nonempty and bounded".into(),
            ));
        }
        Ok(window)
    }

    fn contains(&self, offset: u64, width: u8) -> bool {
        offset >= self.base
            && offset
                .checked_add(u64::from(width))
                .is_some_and(|end| end <= self.base + self.size)
    }
}

/// Select a signed or unsigned scalar load form from the current request's
/// XLEN/extension support. RV32 `lw` and RV64 `ld` each have only their
/// architectural spelling; RV64 word loads may select either `lw` or `lwu`.
/// A zero/off randomized budget keeps the legacy unsigned spelling wherever
/// signedness is architecturally distinct.
fn randomized_load_signedness(
    context: &FragmentBuildContext<'_>,
    rng: &mut crate::fragments::rng::SplitMix64,
    width: u8,
) -> Result<bool, FragmentValidationError> {
    // Preserve the pre-V3 form order and RNG consumption for persisted
    // LegacyV1/IsolatedV2 seeds. V3 and later use catalog-derived reordering.
    if !context.spec.rng_scheme.uses_isolated_v3_behavior() {
        use riscv_instruction_types::XLen;

        if !context.randomization_enabled() || context.spec.body_length == 0 {
            return Ok(false);
        }
        let forms: &[(&str, bool)] = match (width, context.request.xlen) {
            (1, _) => &[("lb", true), ("lbu", false)],
            (2, _) => &[("lh", true), ("lhu", false)],
            (4, XLen::X32) => &[("lw", true)],
            (4, XLen::X64) => &[("lw", true), ("lwu", false)],
            (8, XLen::X64) => &[("ld", true)],
            _ => &[],
        };
        let supported: Vec<bool> = forms
            .iter()
            .filter_map(|(mnemonic, signed)| {
                context
                    .request
                    .supports_instruction(mnemonic)
                    .then_some(*signed)
            })
            .collect();
        if supported.is_empty() {
            return Err(FragmentValidationError::CapabilityUnavailable(format!(
                "no request-supported scalar load form exists for {width}-byte access on {:?}",
                context.request.xlen
            )));
        }
        return Ok(*rng.pick(&supported));
    }

    // Discover the exact load forms from the request's catalog-derived ISA
    // and width domain. This keeps XLEN and extension admission in one source
    // of truth instead of maintaining a second mnemonic allow-list here.
    let supported: Vec<bool> = context
        .request
        .supported_scalar_memory_opcodes()
        .into_iter()
        .filter_map(|mnemonic| {
            let (form_width, is_store, is_signed) =
                context.request.scalar_memory_operation(&mnemonic)?;
            (form_width == width && !is_store).then_some(is_signed)
        })
        .collect();
    if supported.is_empty() {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "no request-supported scalar load form exists for {width}-byte access on {:?}",
            context.request.xlen
        )));
    }
    if !context.randomization_enabled() || context.spec.body_length == 0 {
        // Preserve the historical fixed template's unsigned low-width load
        // where one is available. Full-register loads have one architectural
        // spelling, so either metadata signedness maps to that same form.
        return Ok(supported
            .iter()
            .copied()
            .find(|is_signed| !is_signed)
            .unwrap_or(supported[0]));
    }
    Ok(*rng.pick(&supported))
}

/// Zero every byte the body may read before it reads it.
///
/// The body reuses slots across steps, so a step's read can observe a byte no
/// earlier step wrote. Initializing the whole span the shape addresses keeps
/// every observation defined without depending on another fragment's image.
fn zero_span(
    emitter: &mut HartEmitter,
    base: u64,
    span: u64,
    word: u8,
    admitted_widths: &[u8],
) -> Result<(), FragmentValidationError> {
    let mut cursor = 0u64;
    while cursor < span {
        // Custom windows need not end on a word boundary. Initialize their
        // exact remaining bytes instead of widening the final store beyond
        // the resource allocation.
        let width = [8u8, 4, 2, 1]
            .into_iter()
            .find(|width| {
                *width <= word
                    && admitted_widths.contains(width)
                    && u64::from(*width) <= span - cursor
                    && (base + cursor) % u64::from(*width) == 0
            })
            .ok_or_else(|| {
                FragmentValidationError::CapabilityUnavailable(
                    "the private initializer cannot cover its footprint with admitted widths"
                        .into(),
                )
            })?;
        emitter.data_address_at(base + cursor).map_err(emit_error)?;
        emitter.store(0, width, base + cursor).map_err(emit_error)?;
        cursor += u64::from(width);
    }
    Ok(())
}

/// Deterministic input classes for ordinary private-memory initialization.
/// This is deliberately restricted to the versioned B1 mixed-memory path;
/// scene-specific templates keep their documented fixed input images.
#[derive(Debug, Clone, Copy)]
enum PrivateInitMode {
    Zero,
    AllOnes,
    PositiveSignedBoundary,
    NegativeSignedBoundary,
    SparseBit,
    RandomBits,
}

impl PrivateInitMode {
    fn select(rng: &mut SplitMix64) -> Self {
        match rng.index(6) {
            0 => Self::Zero,
            1 => Self::AllOnes,
            2 => Self::PositiveSignedBoundary,
            3 => Self::NegativeSignedBoundary,
            4 => Self::SparseBit,
            _ => Self::RandomBits,
        }
    }

    fn value(self, width: u8, rng: &mut SplitMix64) -> u64 {
        let bits = u32::from(width) * 8;
        let mask = if bits == 64 {
            u64::MAX
        } else {
            (1u64 << bits) - 1
        };
        match self {
            Self::Zero => 0,
            Self::AllOnes => mask,
            Self::PositiveSignedBoundary => (1u64 << (bits - 1)) - 1,
            Self::NegativeSignedBoundary => 1u64 << (bits - 1),
            Self::SparseBit => 1u64 << rng.below(u64::from(bits)),
            Self::RandomBits => rng.constant() & mask,
        }
    }
}

/// Initialize each byte in the conservatively planned footprint through a
/// normal typed store. `li` establishes the exact source value in the emitter
/// state before each nonzero store, so per-byte provenance remains precise.
fn initialize_pattern_span(
    emitter: &mut HartEmitter,
    value_register: u8,
    base: u64,
    span: u64,
    word: u8,
    admitted_widths: &[u8],
    mode: PrivateInitMode,
    rng: &mut SplitMix64,
) -> Result<(), FragmentValidationError> {
    let mut cursor = 0u64;
    let mut loaded_value = None;
    while cursor < span {
        let width = [8u8, 4, 2, 1]
            .into_iter()
            .find(|width| {
                *width <= word
                    && admitted_widths.contains(width)
                    && u64::from(*width) <= span - cursor
                    && (base + cursor) % u64::from(*width) == 0
            })
            .ok_or_else(|| {
                FragmentValidationError::CapabilityUnavailable(
                    "the private initializer cannot cover its footprint with admitted widths"
                        .into(),
                )
            })?;
        let offset = base + cursor;
        emitter.data_address_at(offset).map_err(emit_error)?;
        let value = mode.value(width, rng);
        if value == 0 {
            emitter.store(0, width, offset).map_err(emit_error)?;
        } else {
            if loaded_value != Some(value) {
                emitter
                    .li(value_register, value, None)
                    .map_err(emit_error)?;
                loaded_value = Some(value);
            }
            emitter
                .store(value_register, width, offset)
                .map_err(emit_error)?;
        }
        cursor += u64::from(width);
    }
    Ok(())
}

/// Mixed-width load/store/AMO over the hart's own window.
///
/// The manual's B1 shape: initialize every private byte the body accesses,
/// then run a mixed-width stream and, when the configuration admits an atomic
/// memory operation, an in-place AMO whose old value is stable because no peer
/// can write these bytes.
fn private_memory_mix(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    let body_length = context.core_body_iterations();
    let owner_local_mix_reduction = context
        .request
        .b1_private_memory_mix_reduction
        .filter(|reduction| reduction.owner_instance_id == context.spec.instance_id);
    let generated_iteration_count = owner_local_mix_reduction
        .map(|reduction| reduction.original_body_length)
        .unwrap_or(body_length);
    let address_late_plan_length = context
        .request
        .b1_address_late_reduction
        .filter(|reduction| reduction.owner_instance_id == context.spec.instance_id)
        .map(|reduction| reduction.original_body_length)
        .or_else(|| owner_local_mix_reduction.map(|reduction| reduction.original_body_length))
        .unwrap_or(body_length);
    let track_address_late_units = variant == "private-memory-mix"
        && context.randomization_enabled()
        && context.request.focus_dataflow_relation == Some(DataflowRelationGoal::AddressLate)
        && context.spec.focused_memory_opcode.is_some()
        && context.spec.rng_scheme.uses_isolated_v5_behavior();
    let widths = context.spec.access_widths.clone();
    // Without a common atomic PMA the fragment uses no AMO at all; an
    // in-place plain update is still an owner-private access and needs no
    // atomic support.
    let use_atomics = context.has_atomics();
    let uses_isolated_v3_behavior = context.spec.rng_scheme.uses_isolated_v3_behavior();
    // V1-V4 descriptors are persisted replay inputs. Keep this extension's
    // new opcode and denser-AMO choices confined to the next RNG version.
    let diversify_private_memory =
        context.spec.rng_scheme.uses_isolated_v5_behavior() && context.randomization_enabled();
    // V37 changes only the positive-budget B1 body. Keeping this as a new
    // scheme gate preserves exact output and RNG consumption for V1-V36.
    let adapter_backed_b1_dataflow = variant == "private-memory-mix"
        && context.spec.rng_scheme.uses_isolated_v37_behavior()
        && context.randomization_enabled()
        && body_length > 0;
    // V32 adds this independent INIT slot only for positive randomized B1
    // instances. V1-V31 and budget-zero descriptors retain their exact
    // initializer instructions and consume no additional RNG stream.
    let boundary_biased_init = context.spec.rng_scheme.uses_isolated_v32_behavior()
        && context.randomization_enabled()
        && body_length > 0;
    let legacy_amo_width = (!uses_isolated_v3_behavior).then(|| context.amo_width_bytes());
    let legacy_amo_operations = if use_atomics && !uses_isolated_v3_behavior {
        admitted_amo_operations(context, legacy_amo_width.expect("legacy AMO width"))
    } else {
        Vec::new()
    };
    if use_atomics && !uses_isolated_v3_behavior && legacy_amo_operations.is_empty() {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "the ISA catalog has no enabled ordinary AMO operation at {} bytes",
            legacy_amo_width.expect("legacy AMO width")
        )));
    }
    let mut emitters = Vec::with_capacity(hart_count as usize);
    // Keep one lease ledger for the paired builder so each hart's bounded
    // guest-computed address envelope is recorded against its physical owner
    // window. Repeated accesses in this one logical private arena are an
    // intentional same-owner alias; the peer's private role remains distinct.
    let mut resource_allocator = FragmentResourceAllocator::new(&context.spec.resources)
        .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
    for hart in 0..hart_count {
        let window = PrivateWindow::new(context, hart)?;
        let word = *context
            .request
            .width_bytes_domain
            .iter()
            .max()
            .expect("validated nonempty ordinary width domain");
        let granularity = u64::from(
            *context
                .request
                .width_bytes_domain
                .iter()
                .min()
                .expect("validated nonempty ordinary width domain"),
        );
        // Never place an atomic in a tail that the available ordinary stores
        // cannot initialize without crossing the owner allocation.
        let usable = window.size / granularity * granularity;
        if usable < u64::from(word)
            || (!uses_isolated_v3_behavior
                && use_atomics
                && usable < u64::from(legacy_amo_width.expect("legacy AMO width")))
        {
            return Err(FragmentValidationError::CapabilityUnavailable(
                "the private window cannot fit its admitted data/atomic widths".into(),
            ));
        }
        // Keep every request-supported AMO width that fits this physical
        // allocation. A large admitted width must not suppress smaller legal
        // widths that still fit, and a width is never inferred from XLEN
        // alone: both the request's PMA domain and the checked-in instruction
        // catalog participate in admission.
        let amo_forms = if uses_isolated_v3_behavior {
            context
                .request
                .amo_width_bytes_domain
                .iter()
                .copied()
                .filter(|width| private_amo_offset(&window, usable, *width, 0).is_some())
                .map(|width| (width, admitted_amo_operations(context, width)))
                .filter(|(_, operations)| !operations.is_empty())
                .collect::<Vec<_>>()
        } else if use_atomics {
            vec![(
                legacy_amo_width.expect("legacy AMO width"),
                legacy_amo_operations.clone(),
            )]
        } else {
            Vec::new()
        };
        if uses_isolated_v3_behavior && use_atomics && amo_forms.is_empty() {
            return Err(FragmentValidationError::CapabilityUnavailable(
                "no request-supported ordinary AMO width fits the hart's private window".into(),
            ));
        }
        let mut emitter = emitter_for(hart, context);
        resource_allocator
            .reserve_register_list(
                hart,
                FragmentRegisterRole::Writable,
                format!("b1-private-registers-h{hart}"),
                &emitter.registers.ordinary(),
            )
            .map_err(|error| {
                FragmentValidationError::ResourceViolation(error.to_string())
            })?;
        let random_stream_checkpoint = context.random_stream_checkpoint();
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x5052_4956_0000,
            0,
            0x5052_4956_0000 ^ u64::from(hart),
        );
        let mut width_rng = context.rng_for_slot_compatible(
            hart,
            0x5052_4956_5749_4454,
            0,
            0x5052_4956_5749_4454 ^ u64::from(hart),
        );
        let mut access_opcode_rng = context.rng_for_slot_compatible(
            hart,
            0x5052_4956_4f50_434f,
            0,
            0x5052_4956_4f50_434f ^ u64::from(hart),
        );
        let mut amo_rng = context.rng_for_slot_compatible(
            hart,
            0x5052_4956_414d_4f53,
            0,
            0x5052_4956_414d_4f53 ^ u64::from(hart),
        );
        let mut width_cycle = PrivateAccessWidthCycle::new(&widths);
        let diversify_access_widths = uses_isolated_v3_behavior && context.randomization_enabled();
        let registers = emitter.registers;
        let private_memory_forms = if diversify_private_memory {
            admitted_private_scalar_memory_opcodes(context, registers)
        } else {
            Vec::new()
        };
        let mut memory_opcode_cycles = PrivateMemoryOpcodeCycles::new(&private_memory_forms);
        let mut amo_operation_cycle = PrivateAmoOperationCycle::new(&amo_forms);
        let mut operations = AluOperationCycle::new(context, &mut rng)?;
        let initial = rng.constant();
        let mut init_rng = boundary_biased_init.then(|| {
            context.rng_for_slot_compatible(
                hart,
                PRIVATE_MEMORY_INIT_SLOT_ID,
                0,
                PRIVATE_MEMORY_INIT_SLOT_ID ^ u64::from(hart),
            )
        });
        let init_mode = init_rng.as_mut().map(PrivateInitMode::select);
        let focused_memory = context
            .spec
            .focused_memory_opcode
            .as_deref()
            .and_then(|mnemonic| {
                context
                    .request
                    .scalar_memory_operation(mnemonic)
                    .map(|shape| (mnemonic, shape))
            });
        // Fix the complete address/width plan before INIT. Large private
        // windows must not inflate initialization into thousands of stores
        // when a short body touches only a few words. The normalized union
        // includes narrow accesses, each full AMO range and the final read.
        let mut footprint = ByteSet::new();
        footprint.insert(ByteRange::new(window.base, u64::from(word)));
        let mut planned = Vec::with_capacity(address_late_plan_length);
        for step in 0..address_late_plan_length {
            let width = if step == 0 {
                focused_memory
                    .map(|(_, (width, _, _))| width)
                    .unwrap_or_else(|| {
                        if diversify_access_widths {
                            width_cycle.next(&mut width_rng)
                        } else {
                            *rng.pick(&widths)
                        }
                    })
            } else if diversify_access_widths {
                width_cycle.next(&mut width_rng)
            } else {
                *rng.pick(&widths)
            };
            // Alternate the requested spacing with a width-sized grid. The
            // latter exercises different byte lanes of a line; both grids
            // remain naturally aligned and bound the full access footprint.
            let stride = if step % 3 == 2 {
                u64::from(width)
            } else {
                u64::from(context.stride_bytes)
                    .max(u64::from(width))
                    .next_multiple_of(u64::from(width))
            };
            let max_quantum = usable - u64::from(width);
            let quantum = (rng.constant() % (max_quantum / stride + 1)) * stride;
            let mut offset = window.base + quantum;
            // Keep the historical AMO cadence for every persisted RNG scheme.
            // V5 adds one AMO per access slot so short randomized runs retire
            // more of the request-supported RMW forms; the composer shrinks
            // the complete fragment against the per-hart instruction budget.
            let atomic_due =
                use_atomics && (step == 0 || step % 4 == 3 || diversify_private_memory);
            let atomic_access = if atomic_due {
                if uses_isolated_v3_behavior {
                    let focused = (step == 0)
                        .then_some(context.spec.focused_amo_opcode.as_deref())
                        .flatten();
                    let (amo_width, selected_operation, offset_selector) =
                        if diversify_private_memory {
                            if let Some(mnemonic) = focused {
                                let focused_width = context.amo_width_bytes();
                                let rest = mnemonic.strip_prefix("amo").ok_or_else(|| {
                                    FragmentValidationError::CapabilityUnavailable(format!(
                                        "focused AMO `{mnemonic}` is not an ordinary AMO"
                                    ))
                                })?;
                                let (operation, _) = rest.split_once('.').ok_or_else(|| {
                                    FragmentValidationError::CapabilityUnavailable(format!(
                                        "focused AMO `{mnemonic}` has no width form"
                                    ))
                                })?;
                                let (width, _) = amo_forms
                                    .iter()
                                    .find(|(width, operations)| {
                                        *width == focused_width
                                            && operations
                                                .iter()
                                                .any(|candidate| candidate == operation)
                                    })
                                    .ok_or_else(|| {
                                        FragmentValidationError::CapabilityUnavailable(format!(
                                            "focused AMO `{mnemonic}` is not admitted for the private window"
                                        ))
                                    })?;
                                (*width, Some(operation.to_string()), amo_rng.constant())
                            } else {
                                let selected = amo_operation_cycle.next(&mut amo_rng).ok_or_else(|| {
                                    FragmentValidationError::CapabilityUnavailable(
                                        "no supported AMO opcode remains in the private operation cycle"
                                            .into(),
                                    )
                                })?;
                                (selected.width, Some(selected.operation), amo_rng.constant())
                            }
                        } else {
                            // Preserve the V3/V4 request RNG draw sequence and
                            // opcode sampling exactly for replay compatibility.
                            let (amo_width, _) = if focused.is_some() {
                                let focused_width = context.amo_width_bytes();
                                amo_forms
                                    .iter()
                                    .find(|(width, _)| *width == focused_width)
                                    .ok_or_else(|| {
                                        FragmentValidationError::CapabilityUnavailable(format!(
                                            "focused AMO width {focused_width} does not fit the private window"
                                        ))
                                    })?
                            } else {
                                rng.pick(&amo_forms)
                            };
                            (*amo_width, None, rng.constant())
                        };
                    let offset = private_amo_offset(&window, usable, amo_width, offset_selector)
                        .ok_or_else(|| {
                            FragmentValidationError::CapabilityUnavailable(
                            "the selected AMO does not have a naturally aligned private address"
                                .into(),
                        )
                        })?;
                    footprint.insert(ByteRange::new(offset, u64::from(amo_width)));
                    Some((amo_width, offset, selected_operation))
                } else {
                    // This is the exact LegacyV1/IsolatedV2 address and RNG
                    // path. In particular, reuse the already sampled scalar
                    // quantum without drawing a second AMO offset value.
                    let amo_width = legacy_amo_width.expect("legacy AMO width");
                    let atomic_quantum = quantum.min(usable - u64::from(amo_width));
                    let offset =
                        window.base + atomic_quantum / u64::from(amo_width) * u64::from(amo_width);
                    footprint.insert(ByteRange::new(offset, u64::from(amo_width)));
                    Some((amo_width, offset, None))
                }
            } else {
                None
            };
            // Every fourth access constructs an indexed address in guest code.
            // Its envelope is selected before INIT. V3/V4 use a comparison
            // selector and V5 uses a masked ordinary ALU result; the validator
            // independently resolves the complete symbolic domain.
            let address_late_target = step == 0
                && context.request.focus_dataflow_relation
                    == Some(DataflowRelationGoal::AddressLate)
                && focused_memory.is_some();
            let dynamic_index = if step % 4 == 1 || address_late_target {
                let slots = (usable / u64::from(width)).min(2048);
                let power_of_two_slots = 1u64 << (63 - slots.leading_zeros());
                let mask = power_of_two_slots - 1;
                let shift = width.trailing_zeros() as u8;
                let seed = rng.constant();
                let index = if uses_isolated_v3_behavior && slots >= 2 {
                    // Legacy schemes retain their historical address plan;
                    // IsolatedV3/V4 and randomization-off instances retain
                    // the historical two-slot address plan. IsolatedV5 adds
                    // a bounded power-of-two domain of up to eight naturally
                    // aligned slots, selected at runtime from an ordinary ALU
                    // result. The body budgeter accounts for the address chain.
                    let slot_count = if diversify_private_memory {
                        power_of_two_slots.min(8) as u8
                    } else {
                        2
                    };
                    let selector_bits = slot_count.trailing_zeros() as u8;
                    let choices = slots - u64::from(slot_count) + 1;
                    let first_slot = (seed.rotate_left(17) % choices) * u64::from(width);
                    let selector = if diversify_private_memory {
                        (seed.rotate_right(11) % u64::from(slot_count)) as u8
                    } else {
                        (seed >> 41) as u8 & 1
                    };
                    let mut selector_left = [0; 3];
                    let mut selector_right = [0; 3];
                    if diversify_private_memory {
                        for bit in 0..usize::from(selector_bits) {
                            let low = (seed.rotate_left((bit * 13) as u32) >> 3) & 0x1ff;
                            let high = low + 1 + ((seed >> (9 + bit * 7)) & 0x1ff);
                            if selector & (1 << bit) != 0 {
                                selector_left[bit] = low;
                                selector_right[bit] = high;
                            } else {
                                selector_left[bit] = high;
                                selector_right[bit] = low;
                            }
                        }
                    } else {
                        // Preserve the original V3/V4 comparison operands and
                        // their RNG-derived true/false bit exactly.
                        let wants_less = selector != 0;
                        let low = seed & 0x1ff;
                        let high = low + 1 + ((seed >> 9) & 0x1ff);
                        let (left, right) = if wants_less { (low, high) } else { (high, low) };
                        selector_left[0] = left;
                        selector_right[0] = right;
                    }
                    let first_slot_offset = window.base + first_slot;
                    Some(PrivateIndexPlan::Bounded {
                        expected_offset: first_slot_offset + u64::from(selector) * u64::from(width),
                        first_slot_offset,
                        selector_left,
                        selector_right,
                        selector_bits,
                        slot_count,
                        shift,
                    })
                } else {
                    let index = indexed_private_index(seed, mask);
                    Some(PrivateIndexPlan::Exact {
                        expected_offset: window.base + index * u64::from(width),
                        seed,
                        mask,
                        shift,
                    })
                };
                index
            } else {
                None
            };
            if let Some(dynamic_index) = dynamic_index {
                offset = dynamic_index.representative_offset();
                footprint.insert(dynamic_index.footprint(width));
            } else {
                footprint.insert(ByteRange::new(offset, u64::from(width)));
            }
            planned.push((width, offset, atomic_access, dynamic_index));
        }
        let mut initializers = ByteSet::new();
        for range in footprint.iter() {
            let start = (range.start - window.base) / granularity * granularity;
            let end = (range.end - window.base).next_multiple_of(granularity);
            initializers.insert(ByteRange::new(window.base + start, end - start));
        }
        for range in initializers.iter() {
            if let (Some(mode), Some(init_rng)) = (init_mode, init_rng.as_mut()) {
                initialize_pattern_span(
                    &mut emitter,
                    registers.value,
                    range.start,
                    range.len(),
                    word,
                    &context.request.width_bytes_domain,
                    mode,
                    init_rng,
                )?;
            } else {
                zero_span(
                    &mut emitter,
                    range.start,
                    range.len(),
                    word,
                    &context.request.width_bytes_domain,
                )?;
            }
        }
        if !boundary_biased_init {
            // Preserve the legacy input word for earlier RNG schemes and for
            // fixed/budget-zero generation.
            emitter.data_address_at(window.base).map_err(emit_error)?;
            emitter
                .li(registers.value, initial, None)
                .map_err(emit_error)?;
            emitter
                .store(registers.value, word, window.base)
                .map_err(emit_error)?;
        }
        // Seed the first body load's destination before READY. If that load is
        // skipped, its following recurrence still has a deterministic input;
        // on normal completion the load replaces the seed with private data.
        emitter
            .li(registers.result, initial, None)
            .map_err(emit_error)?;
        // Seed a real accumulator before READY. Each body load will feed an
        // ISA-selected operation, and the result will be written back to the
        // same private bytes and carried into the next iteration.
        emitter
            .li(registers.accumulator, rng.constant(), None)
            .map_err(emit_error)?;
        // Every byte this hart's body may read is initialized above, so the
        // whole initialization precedes the READY rendezvous.
        super::ready(&mut emitter, context)?;

        let mut randomized_body_state = PrivateMemoryRandomizedBodyState {
            access_opcode_rng,
            amo_rng,
            memory_opcode_cycles,
            amo_operation_cycle,
            operations,
        };
        let body_candidate = |emitter: &mut HartEmitter,
                              rng: &mut SplitMix64,
                              state: &mut PrivateMemoryRandomizedBodyState,
                              resources: &mut FragmentResourceAllocator|
         -> Result<(), FragmentValidationError> {
                let mut emitter = emitter;
                let mut rng = rng;
                let mut access_opcode_rng = state.access_opcode_rng.clone();
                let mut amo_rng = state.amo_rng.clone();
                let mut memory_opcode_cycles = state.memory_opcode_cycles.clone();
                let mut amo_operation_cycle = state.amo_operation_cycle.clone();
                let mut operations = state.operations.clone();

                let mut discarded_tail_checkpoint = None;
                let mut discarded_resource_checkpoint = None;
                for (step, (width, offset, atomic_access, dynamic_index)) in planned
                    .into_iter()
                    .take(generated_iteration_count)
                    .enumerate()
                {
            if owner_local_mix_reduction.is_some() && step == body_length {
                // Replay the removed complete tail iterations into the
                // generator's private state so epilogue opcode/cycle choices
                // remain identical to the original owner. Their emissions,
                // accesses, and abstract-state changes are then discarded.
                discarded_tail_checkpoint = Some(emitter.checkpoint());
                discarded_resource_checkpoint = Some(resources.checkpoint());
            }
            if let Some(index) = dynamic_index {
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
                        format!("b1-private-address-envelope-h{hart}"),
                        &private_object.object_id,
                        index.footprint(width),
                        FragmentResourceAliasPolicy::SameOwnerSameRole,
                    )
                    .map_err(|error| {
                        FragmentValidationError::ResourceViolation(error.to_string())
                    })?;
            }
            let address_late_unit_start =
                track_address_late_units.then(|| emitter.traceable_count());
            let focused_access = (step == 0).then_some(focused_memory).flatten();
            // A focused scalar-memory opcode is the exact target node in the
            // sealed B1 access skeleton. RandomBody is currently reserved for
            // ordinary non-trapping GPR ALU producers; memory targets retain
            // RequiredStep and are admitted through their typed target-slot
            // contract (including when no AddressLate/DataLate relation was
            // requested).
            let focused_access_role = FragmentInstructionRole::RequiredStep;
            let load_first = focused_access
                .map(|(_, (_, is_store, _))| !is_store)
                .unwrap_or(step % 2 == 0);
            let address_late_store = step == 0
                && context.request.focus_dataflow_relation
                    == Some(DataflowRelationGoal::AddressLate)
                && focused_access.is_some_and(|(_, (_, is_store, _))| is_store);
            let data_late_store = step == 0
                && context.request.focus_dataflow_relation == Some(DataflowRelationGoal::DataLate)
                && focused_access.is_some_and(|(_, (_, is_store, _))| is_store);
            // For an address-late store, prepare its data first. The final
            // address-producing ADD then immediately precedes the mandatory
            // focused store, whose base operand consumes that ADD's version.
            if address_late_store {
                emitter
                    .li(registers.value, rng.constant(), None)
                    .map_err(emit_error)?;
            }
            // V5 bounded private addresses consume a real result from the
            // request-supported ordinary ALU cycle. For the focused
            // AddressLate access (always the first BODY access), use the
            // initialized accumulator as the selector source so the emitted
            // relation has distinct selector, index, and address registers.
            // Other bounded accesses may follow a load and therefore seed the
            // otherwise-dead data/result registers before producing their
            // selector; they do not own the focused relation contract.
            let runtime_selector_source = if diversify_private_memory
                && dynamic_index.is_some_and(PrivateIndexPlan::is_bounded)
            {
                let focused_address_late_selector = track_address_late_units && step == 0;
                if focused_address_late_selector {
                    // The focused relation is reconstructed from three
                    // distinct architectural GPR roles: the ALU-produced
                    // selector, the masked/scaled index, and the final base
                    // address. Do not rely solely on the request-wide role
                    // validation here: this is the point where the B1 slot
                    // maps those logical values onto physical registers.
                    let selector = registers.accumulator;
                    let index = registers.result;
                    let address = registers.address;
                    if selector == index || selector == address || index == address {
                        return Err(FragmentValidationError::ResourceViolation(format!(
                            "B1 AddressLate selector/index/address roles alias (selector x{selector}, index x{index}, address x{address})"
                        )));
                    }
                }
                let selector_register = if focused_address_late_selector {
                    registers.accumulator
                } else {
                    emitter
                        .li(registers.data, rng.constant(), None)
                        .map_err(emit_error)?;
                    emitter
                        .li(registers.result, rng.constant(), None)
                        .map_err(emit_error)?;
                    registers.data
                };
                let operation = operations.next(&mut rng);
                emit_private_memory_dataflow_operation(
                    context,
                    emitter,
                    &mut rng,
                    &operation,
                    selector_register,
                    selector_register,
                    registers.result,
                    AluSlotContract::LeftInput,
                    adapter_backed_b1_dataflow,
                )?;
                if emitter.register_knowledge(selector_register)
                    != super::super::symbolic::RegisterKnowledge::DeterministicUnknown
                {
                    return Err(FragmentValidationError::ResourceViolation(format!(
                        "private selector producer `{operation}` did not produce a deterministic value"
                    )));
                }
                Some(selector_register)
            } else {
                None
            };
            let dynamic_access = if let Some(index) = dynamic_index {
                materialize_indexed_private_address(
                    &mut emitter,
                    index,
                    width,
                    &context.spec.resources.private_mem[hart as usize].ranges,
                    runtime_selector_source,
                )?
            } else {
                emitter.data_address_at(offset).map_err(emit_error)?;
                None
            };
            if load_first {
                let focused_form = focused_access
                    .filter(|(_, (_, is_store, _))| !*is_store)
                    .map(|(mnemonic, _)| mnemonic);
                let load_form = if diversify_private_memory {
                    focused_form
                        .and_then(|mnemonic| {
                            private_memory_forms
                                .iter()
                                .find(|form| form.mnemonic == mnemonic && form.width == width)
                                .cloned()
                        })
                        .or_else(|| memory_opcode_cycles.next(width, false, &mut access_opcode_rng))
                } else {
                    None
                };
                if let Some(form) = load_form {
                    emit_private_memory_opcode(
                        &mut emitter,
                        &form,
                        registers.address,
                        registers.result,
                        0,
                        offset,
                        if focused_form.is_some() {
                            focused_access_role
                        } else {
                            FragmentInstructionRole::RequiredStep
                        },
                    )?;
                } else {
                    let signed = if let Some((_, (_, false, signed))) = focused_access {
                        signed
                    } else {
                        randomized_load_signedness(context, &mut rng, width)?
                    };
                    if focused_form.is_some() {
                        emitter
                            .load_with_role(
                                registers.result,
                                width,
                                signed,
                                offset,
                                false,
                                focused_access_role,
                            )
                            .map_err(emit_error)?;
                    } else {
                        emitter
                            .load(registers.result, width, signed, offset, false)
                            .map_err(emit_error)?;
                    }
                }
                if let Some(dynamic) = dynamic_access {
                    emitter
                        .mark_last_instruction_dynamic(dynamic)
                        .map_err(emit_error)?;
                }
            } else {
                if data_late_store {
                    emit_data_late_store_payload(
                        context,
                        adapter_backed_b1_dataflow,
                        &mut emitter,
                        &mut rng,
                        &mut operations,
                        registers,
                    )?;
                } else if !address_late_store {
                    emitter
                        .li(registers.value, rng.constant(), None)
                        .map_err(emit_error)?;
                }
                let focused_form = focused_access
                    .filter(|(_, (_, is_store, _))| *is_store)
                    .map(|(mnemonic, _)| mnemonic);
                let store_form = if diversify_private_memory {
                    focused_form
                        .and_then(|mnemonic| {
                            private_memory_forms
                                .iter()
                                .find(|form| {
                                    form.mnemonic == mnemonic
                                        && form.width == width
                                        && form.is_store
                                })
                                .cloned()
                        })
                        .or_else(|| memory_opcode_cycles.next(width, true, &mut access_opcode_rng))
                } else {
                    None
                };
                if let Some(form) = store_form {
                    emit_private_memory_opcode(
                        &mut emitter,
                        &form,
                        registers.address,
                        registers.value,
                        0,
                        offset,
                        if focused_form.is_some() {
                            focused_access_role
                        } else {
                            FragmentInstructionRole::RequiredStep
                        },
                    )?;
                } else {
                    if focused_form.is_some() {
                        emitter
                            .store_with_role(
                                registers.value,
                                width,
                                offset,
                                focused_access_role,
                            )
                            .map_err(emit_error)?;
                    } else {
                        emitter
                            .store(registers.value, width, offset)
                            .map_err(emit_error)?;
                    }
                }
                if let Some(dynamic) = dynamic_access {
                    emitter
                        .mark_last_instruction_dynamic(dynamic)
                        .map_err(emit_error)?;
                }
                let load_form = if diversify_private_memory {
                    memory_opcode_cycles.next(width, false, &mut access_opcode_rng)
                } else {
                    None
                };
                if let Some(form) = load_form {
                    emit_private_memory_opcode(
                        &mut emitter,
                        &form,
                        registers.address,
                        registers.result,
                        0,
                        offset,
                        FragmentInstructionRole::RequiredStep,
                    )?;
                } else {
                    let signed = randomized_load_signedness(context, &mut rng, width)?;
                    emitter
                        .load(registers.result, width, signed, offset, false)
                        .map_err(emit_error)?;
                }
                if let Some(dynamic) = dynamic_access {
                    emitter
                        .mark_last_instruction_dynamic(dynamic)
                        .map_err(emit_error)?;
                }
            }
            if data_late_store {
                // The relation contract requires the same-address readback to
                // feed the very next retired ordinary GPR ALU instruction.
                // A random opcode can need a register-class adaptation, which
                // may put a setup instruction at that site. Emit a simple
                // request-supported ADD here as the explicit consumer, then
                // leave the ordinary randomized operation below in place for
                // opcode diversity.
                emit_operation_in_slot_with_role(
                    &mut emitter,
                    &mut rng,
                    "add",
                    registers.accumulator,
                    registers.result,
                    registers.accumulator,
                    AluSlotContract::LeftInput,
                    FragmentInstructionRole::RequiredStep,
                )?;
            }
            let operation = operations.next(&mut rng);
            emit_private_memory_dataflow_operation(
                context,
                &mut emitter,
                &mut rng,
                &operation,
                registers.result,
                registers.result,
                registers.accumulator,
                AluSlotContract::LeftInput,
                adapter_backed_b1_dataflow,
            )?;
            let transformed_store_form = if diversify_private_memory {
                memory_opcode_cycles.next(width, true, &mut access_opcode_rng)
            } else {
                None
            };
            if let Some(form) = transformed_store_form {
                emit_private_memory_opcode(
                    &mut emitter,
                    &form,
                    registers.address,
                    registers.result,
                    0,
                    offset,
                    FragmentInstructionRole::RequiredStep,
                )?;
            } else {
                emitter
                    .store(registers.result, width, offset)
                    .map_err(emit_error)?;
            }
            if let Some(dynamic) = dynamic_access {
                emitter
                    .mark_last_instruction_dynamic(dynamic)
                    .map_err(emit_error)?;
            }
            // Feed the transformed memory value into a second dependency
            // chain. This keeps both the selected opcode and its output live.
            emitter
                .alu(
                    "xor",
                    registers.accumulator,
                    registers.accumulator,
                    registers.result,
                )
                .map_err(emit_error)?;
            // A plain in-place AMO on the hart's own bytes: the old value is
            // stable because no peer can write these bytes. Only an admitted
            // atomic width is used, and only when the window holds it.
            if let Some((amo_width, amo_offset, selected_amo_operation)) = atomic_access {
                let focused_amo = (step == 0)
                    .then_some(context.spec.focused_amo_opcode.as_deref())
                    .flatten();
                let amo_operations = amo_forms
                    .iter()
                    .find(|(width, _)| *width == amo_width)
                    .map(|(_, operations)| operations)
                    .ok_or_else(|| {
                        FragmentValidationError::CapabilityUnavailable(format!(
                            "no catalogued AMO operations remain for admitted {amo_width}-byte width"
                        ))
                    })?;
                let operation = if let Some(operation) = selected_amo_operation {
                    operation
                } else if !uses_isolated_v3_behavior {
                    focused_amo
                        .and_then(|mnemonic| {
                            let rest = mnemonic.strip_prefix("amo")?;
                            let (operation, _) = rest.split_once('.')?;
                            amo_operations
                                .iter()
                                .find(|candidate| candidate.as_str() == operation)
                                .cloned()
                        })
                        .unwrap_or_else(|| rng.pick(amo_operations).clone())
                } else if let Some(mnemonic) = focused_amo {
                    let rest = mnemonic.strip_prefix("amo").ok_or_else(|| {
                        FragmentValidationError::CapabilityUnavailable(format!(
                            "focused AMO `{mnemonic}` is not an ordinary AMO"
                        ))
                    })?;
                    let (operation, _) = rest.split_once('.').ok_or_else(|| {
                        FragmentValidationError::CapabilityUnavailable(format!(
                            "focused AMO `{mnemonic}` has no width form"
                        ))
                    })?;
                    amo_operations
                        .iter()
                        .find(|candidate| candidate.as_str() == operation)
                        .ok_or_else(|| {
                            FragmentValidationError::CapabilityUnavailable(format!(
                                "focused AMO `{mnemonic}` is unavailable at the selected width"
                            ))
                        })?
                        .clone()
                } else {
                    rng.pick(amo_operations).clone()
                };
                let ordering = if focused_amo.is_some() || !context.randomization_enabled() {
                    // An exact focus names the base functional opcode, so keep
                    // its emitted mnemonic exact. Unfocused instances may vary
                    // ordering bits, but only among forms admitted by the
                    // request's actual XLEN/extension set.
                    String::new()
                } else if !uses_isolated_v3_behavior {
                    // Keep the historical ordering list and draw count for
                    // replayable LegacyV1/IsolatedV2 programs.
                    let suffix = match (amo_width, context.request.xlen) {
                        (1, _) => "b",
                        (2, _) => "h",
                        (4, _) => "w",
                        (8, riscv_instruction_types::XLen::X64) => "d",
                        _ => unreachable!("the AMO width was selected from the admitted domain"),
                    };
                    let admitted: Vec<&str> = ["", ".aq", ".rl", ".aqrl"]
                        .into_iter()
                        .filter(|ordering| {
                            context
                                .request
                                .supports_instruction(&format!("amo{operation}.{suffix}{ordering}"))
                        })
                        .collect();
                    if admitted.is_empty() {
                        String::new()
                    } else {
                        admitted[rng.index(admitted.len())].to_string()
                    }
                } else {
                    let suffix = match (amo_width, context.request.xlen) {
                        (1, _) => "b",
                        (2, _) => "h",
                        (4, _) => "w",
                        (8, riscv_instruction_types::XLen::X64) => "d",
                        _ => unreachable!("the AMO width was selected from the admitted domain"),
                    };
                    let base = format!("amo{operation}.{suffix}");
                    let admitted: Vec<String> = checked_in_instruction_catalog()
                        .iter()
                        .filter_map(|instruction| {
                            let name = &instruction.name;
                            if instruction
                                .semantics
                                .concurrency
                                .as_ref()
                                .map(|info| info.class)
                                != Some(MemoryConcurrencyClass::AtomicRmw)
                            {
                                return None;
                            }
                            let ordering = if name == &base {
                                Some("")
                            } else {
                                name.strip_prefix(&base)
                                    .filter(|tail| tail.starts_with('.'))
                            }?;
                            context
                                .request
                                .supports_instruction(name)
                                .then_some(ordering.to_string())
                        })
                        .collect();
                    if admitted.is_empty() {
                        String::new()
                    } else {
                        // Keep the selected suffix alive through the emitter
                        // call while sampling only concrete catalog forms
                        // supported by this exact request.
                        // A local String is used because the supported suffix
                        // may come from arbitrary future extension metadata.
                        let ordering = if diversify_private_memory {
                            amo_rng.pick(&admitted).clone()
                        } else {
                            rng.pick(&admitted).clone()
                        };
                        ordering
                    }
                };
                emitter.data_address_at(amo_offset).map_err(emit_error)?;
                let amo_source = if uses_isolated_v3_behavior {
                    registers.accumulator
                } else {
                    // Preserve the legacy immediate construction and random
                    // draw; V3 chains the prior memory result into rs2.
                    emitter
                        .li(registers.value, rng.constant(), None)
                        .map_err(emit_error)?;
                    registers.value
                };
                // SWAP's old value is compared just like every other AMO;
                // suppressing its destination would miss an operand-path bug.
                // In V3 the AMO operand comes from the live recurrence
                // accumulator, which has consumed the preceding load/ALU/store
                // value. Its returned old value rejoins that chain below.
                let owner_window = ByteRange::new(window.base, window.size);
                let peer_base = context.private_bases[1 - hart as usize];
                let peer_window = ByteRange::new(peer_base, context.private_size);
                let (shared_image_base, shared_image_size) =
                    context.request.layout.shared_image_region();
                let (shared_rw_base, shared_rw_size) =
                    context.request.layout.shared_rw_region();
                let (control_base, control_size) = context.request.layout.control_region();
                let forbidden_aliases = [
                    peer_window,
                    ByteRange::new(shared_image_base, shared_image_size),
                    ByteRange::new(shared_rw_base, shared_rw_size),
                    ByteRange::new(control_base, control_size),
                ];
                emitter
                    .amo_owner_private(
                        registers.result,
                        amo_source,
                        &operation,
                        amo_width,
                        &ordering,
                        amo_offset,
                        false,
                        SceneMemoryRole::PrivateData,
                        owner_window,
                        &forbidden_aliases,
                    )
                    .map_err(emit_error)?;
                // Keep the AMO's architecturally returned old value live in
                // an ordinary downstream computation.  Without this edge,
                // the next iteration's load overwrites `result` and the AMO
                // opcode is covered only as a destination write, not as a
                // producer in a real dataflow chain.
                emitter
                    .alu(
                        "xor",
                        registers.accumulator,
                        registers.accumulator,
                        registers.result,
                    )
                    .map_err(emit_error)?;
            }
            if let Some(first_ordinal) = address_late_unit_start {
                emitter.record_scene_span_from(
                    format!("b1-address-late-access-unit-h{hart}-i{step}"),
                    first_ordinal,
                ).map_err(emit_error)?;
            }
        }
        if let Some(checkpoint) = discarded_tail_checkpoint {
            emitter.rollback(checkpoint);
        }
        if let Some(checkpoint) = discarded_resource_checkpoint {
            resources.rollback(checkpoint).map_err(|error| {
                FragmentValidationError::ResourceViolation(error.to_string())
            })?;
        }
        // Leave the hart's result register in a known-owned state.
        emitter.data_address_at(window.base).map_err(emit_error)?;
        // AddressLate candidates remove only trailing per-access units. Keep
        // the epilogue's final load and its normal consumer byte-for-byte
        // stable across those candidates rather than letting a shortened
        // opcode-cycle cursor rewrite code outside the removed units.
        let final_load_form = if diversify_private_memory && !track_address_late_units {
            memory_opcode_cycles.next(word, false, &mut access_opcode_rng)
        } else {
            None
        };
        if let Some(form) = final_load_form {
            emit_private_memory_opcode(
                &mut emitter,
                &form,
                registers.address,
                registers.result,
                0,
                window.base,
                FragmentInstructionRole::RequiredStep,
            )?;
        } else {
            let signed = randomized_load_signedness(context, &mut rng, word)?;
            emitter
                .load(registers.result, word, signed, window.base, false)
                .map_err(emit_error)?;
        }
        // Keep the final private load as a real producer. In the new isolated
        // randomization scheme, consume it with one request-supported GPR ALU
        // operation after the protected memory core. The slot cycle enforces
        // the LeftInput contract and positive opcode weights; this adds no
        // memory effect and leaves older persisted RNG schemes unchanged.
        if track_address_late_units {
            emitter
                .alu(
                    "add",
                    registers.accumulator,
                    registers.accumulator,
                    registers.result,
                )
                .map_err(emit_error)?;
        } else if diversify_private_memory
            && context.randomization_enabled()
            && context.spec.body_length > 0
        {
            let operation = operations.next(&mut rng);
            emit_private_memory_dataflow_operation(
                context,
                &mut emitter,
                &mut rng,
                &operation,
                registers.accumulator,
                registers.result,
                registers.accumulator,
                AluSlotContract::LeftInput,
                adapter_backed_b1_dataflow,
            )?;
        }
                state.access_opcode_rng = access_opcode_rng;
                state.amo_rng = amo_rng;
                state.memory_opcode_cycles = memory_opcode_cycles;
                state.amo_operation_cycle = amo_operation_cycle;
                state.operations = operations;
                Ok(())
            };
        if context.randomization_enabled() && body_length > 0 {
            context.with_randomized_slot_using_resource_state(
                &mut emitter,
                PRIVATE_MEMORY_RANDOMIZED_BODY_SPAN_ID,
                &mut rng,
                random_stream_checkpoint,
                &mut randomized_body_state,
                &mut resource_allocator,
                body_candidate,
            )?;
        } else {
            context.with_candidate_using_resource_state(
                &mut emitter,
                &mut rng,
                random_stream_checkpoint,
                &mut randomized_body_state,
                &mut resource_allocator,
                body_candidate,
            )?;
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), ByteSet::new())
}

/// Form a guest-computed private address. Exact plans use the historical
/// `DATA_SYMBOL + private_base + ((seed & mask) << shift)` expression;
/// bounded plans use either the persisted comparison selector or a supplied
/// V5 ordinary-GPR selector. The validator independently resolves the domain.
fn materialize_indexed_private_address(
    emitter: &mut HartEmitter,
    index: PrivateIndexPlan,
    width_bytes: u8,
    authorized_private: &ByteSet,
    runtime_selector_source: Option<u8>,
) -> Result<Option<LocalDynamicAddress>, FragmentValidationError> {
    let registers = emitter.registers;
    let representative_offset = index.representative_offset();
    match index {
        PrivateIndexPlan::Exact {
            seed, mask, shift, ..
        } => {
            if runtime_selector_source.is_some() {
                return Err(FragmentValidationError::ResourceViolation(
                    "runtime selector source requires a bounded private-index plan".into(),
                ));
            }
            emitter
                .li(registers.scratch, seed, None)
                .map_err(emit_error)?;
            emitter
                .alu_imm("andi", registers.scratch, registers.scratch, mask as i64)
                .map_err(emit_error)?;
            emitter
                .alu_imm(
                    "slli",
                    registers.scratch,
                    registers.scratch,
                    i64::from(shift),
                )
                .map_err(emit_error)?;
            // The original exact-index expression adds the scaled index to
            // the owning private-window base.
            let first_slot =
                representative_offset - indexed_private_index(seed, mask) * u64::from(width_bytes);
            emitter.data_address_at(first_slot).map_err(emit_error)?;
            emitter
                .alu(
                    "add",
                    registers.address,
                    registers.address,
                    registers.scratch,
                )
                .map_err(emit_error)?;
            let envelope = emitter
                .validate_private_address_domain(
                    registers.address,
                    0,
                    width_bytes,
                    width_bytes,
                    authorized_private,
                )
                .map_err(emit_error)?;
            if envelope != ByteRange::new(representative_offset, u64::from(width_bytes)) {
                return Err(FragmentValidationError::ResourceViolation(format!(
                    "indexed address resolves to [{}, {}) instead of [{representative_offset}, {})",
                    envelope.start,
                    envelope.end,
                    representative_offset + u64::from(width_bytes)
                )));
            }
            Ok(None)
        }
        PrivateIndexPlan::Bounded {
            expected_offset,
            first_slot_offset,
            selector_left,
            selector_right,
            selector_bits,
            slot_count,
            shift,
        } => {
            // A runtime-selected body access has already produced its address
            // dependency in the address GPR. Keep the masked/scaled index in
            // the ordinary result GPR: the old result is dead at this point
            // (the access below either replaces it with a load result or the
            // next dataflow step writes it), while `registers.scratch` is a
            // permanent TEMP register and is not writable in B1's ordinary
            // private-memory slot.
            let selector_register = if runtime_selector_source.is_some() {
                registers.result
            } else {
                registers.scratch
            };
            if let Some(source) = runtime_selector_source {
                // V5 derives the slot index from an ordinary randomized ALU
                // result. Masking to slot_count-1 is valid because the
                // bounded plan uses a power-of-two slot count.
                if slot_count < 2 || !slot_count.is_power_of_two() {
                    return Err(FragmentValidationError::ResourceViolation(
                        "runtime private selector requires at least two power-of-two slots".into(),
                    ));
                }
                if emitter.register_knowledge(source)
                    != super::super::symbolic::RegisterKnowledge::DeterministicUnknown
                {
                    return Err(FragmentValidationError::ResourceViolation(format!(
                        "runtime private selector source x{source} is not deterministic (knowledge: {:?}, range: {:?})",
                        emitter.register_knowledge(source),
                        emitter.scalar_range(source)
                    )));
                }
                emitter
                    .alu_imm("andi", selector_register, source, i64::from(slot_count - 1))
                    .map_err(emit_error)?;
            } else if selector_bits == 1 {
                // Keep the historical V3/V4 (and randomization-off) emitted
                // sequence byte-for-byte stable. Its comparison result has a
                // deterministic 0..1 abstract range.
                emitter
                    .li(registers.scratch, selector_left[0], None)
                    .map_err(emit_error)?;
                emitter
                    .li(registers.result, selector_right[0], None)
                    .map_err(emit_error)?;
                emitter
                    .alu(
                        "sltu",
                        registers.scratch,
                        registers.scratch,
                        registers.result,
                    )
                    .map_err(emit_error)?;
            } else {
                // Add independently bounded comparison bits into a selector.
                // The lightweight state tracks each sltiu as 0..1 and the
                // weighted sum as 0..slot_count-1, aligned to one access
                // width. Immediate operands make each concrete seed replayable
                // while the manifest carries the full conservative envelope.
                emitter.li(registers.scratch, 0, None).map_err(emit_error)?;
                for bit in 0..usize::from(selector_bits) {
                    emitter.li(registers.result, 1, None).map_err(emit_error)?;
                    let threshold: i64 = if selector_left[bit] < selector_right[bit] {
                        2
                    } else {
                        1
                    };
                    emitter
                        .alu_imm("sltiu", registers.result, registers.result, threshold)
                        .map_err(emit_error)?;
                    if bit != 0 {
                        emitter
                            .alu_imm("slli", registers.result, registers.result, bit as i64)
                            .map_err(emit_error)?;
                    }
                    emitter
                        .alu(
                            "add",
                            registers.scratch,
                            registers.scratch,
                            registers.result,
                        )
                        .map_err(emit_error)?;
                }
            }
            // The selected seed gives one concrete comparison/ALU result,
            // but the bounded-address contract covers every value admitted by
            // the selector mask. Keep that conservative selector range even
            // when the symbolic evaluator can fold this particular seed to a
            // single constant. Dependency provenance remains attached to the
            // GPR, while the following shift/add can now reconstruct the full
            // aligned symbol-relative address envelope.
            emitter
                .widen_deterministic_scalar_range(
                    selector_register,
                    u64::from(slot_count - 1),
                )
                .map_err(emit_error)?;
            if shift != 0 {
                emitter
                    .alu_imm(
                        "slli",
                        selector_register,
                        selector_register,
                        i64::from(shift),
                    )
                    .map_err(emit_error)?;
            }
            emitter
                .data_address_at(first_slot_offset)
                .map_err(emit_error)?;
            emitter
                .alu(
                    "add",
                    registers.address,
                    registers.address,
                    selector_register,
                )
                .map_err(emit_error)?;
            let domain = emitter.address_domain(registers.address).ok_or_else(|| {
                FragmentValidationError::ResourceViolation(
                    "bounded indexed address lost its symbol-relative domain".into(),
                )
            })?;
            let envelope = emitter
                .validate_private_address_domain(
                    registers.address,
                    0,
                    width_bytes,
                    width_bytes,
                    authorized_private,
                )
                .map_err(emit_error)?;
            let expected = ByteRange::new(
                first_slot_offset,
                u64::from(width_bytes)
                    .checked_mul(u64::from(slot_count))
                    .ok_or_else(|| {
                        FragmentValidationError::ResourceViolation(
                            "bounded indexed footprint overflows".into(),
                        )
                    })?,
            );
            let expected_end = expected_offset
                .checked_add(u64::from(width_bytes))
                .ok_or_else(|| {
                    FragmentValidationError::ResourceViolation(
                        "bounded indexed address overflows".into(),
                    )
                })?;
            if envelope != expected
                || expected_offset < envelope.start
                || expected_end > envelope.end
                || representative_offset != expected_offset
                || slot_count < 2
                || selector_bits != slot_count.trailing_zeros() as u8
            {
                return Err(FragmentValidationError::ResourceViolation(format!(
                    "generated address {expected_offset} escapes bounded envelope [{}, {})",
                    envelope.start, envelope.end
                )));
            }
            Ok(Some(LocalDynamicAddress {
                base_register: registers.address,
                displacement: 0,
                domain,
                envelope,
            }))
        }
    }
}

/// Evaluate the low-bit address index produced by `li; andi`. Only the bits
/// retained by the final power-of-two mask matter, so this calculation is
/// XLEN independent for both RV32 and RV64 and cannot overflow the bounded
/// private-window offset.
fn indexed_private_index(seed: u64, mask: u64) -> u64 {
    seed & mask
}

/// A wide store overwritten by narrower, younger stores, then read back whole.
///
/// The manual's S02: an `sd`/`sw` at the slot base, then `sh` two bytes in and
/// `sb` three bytes in, then a full-width read — with no fence between them.
/// Every byte the read exposes comes from a different store age, and each is
/// this hart's own store, so the merged image is fixed.
///
/// V5 can choose one runtime slot per merge using a bounded ordinary-GPR
/// producer. All four accesses in that merge retain one base-register version
/// with fixed 0/2/3/0 displacements; other RNG schemes keep their historical
/// materialized addresses.
fn store_merge(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    // The wide/narrow/narrow merge is the fixed S02 target itself; only
    // additional merge instances are controlled by the slot budget.
    let body_length = context.core_body_iterations();
    // An owner-local reduction emits a shorter paired merge prefix but keeps
    // the original initialized slot set and random address selector domain.
    // That makes every retained iteration byte-for-byte stable and prevents
    // INIT/access permissions from shrinking with the BODY candidate.
    let address_plan_length = context
        .request
        .s02_store_merge_reduction
        .filter(|reduction| reduction.owner_instance_id == context.spec.instance_id)
        .map(|reduction| reduction.original_body_length)
        .unwrap_or(body_length);
    let mut emitters = Vec::with_capacity(hart_count as usize);
    let mut resource_allocator = FragmentResourceAllocator::new(&context.spec.resources)
        .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
    for hart in 0..hart_count {
        let window = PrivateWindow::new(context, hart)?;
        // The widest store the XLEN allows is the base store.
        let wide = window.word;
        if !window.contains(window.base, wide) {
            return Err(FragmentValidationError::CapabilityUnavailable(
                "the store-merge shape needs a complete XLEN-sized private word".into(),
            ));
        }
        // V5 can choose one runtime slot from a power-of-two set of up to
        // eight complete sixteen-byte-spaced private slots. Older replay
        // schemes retain the original two-slot footprint, and
        // randomization-off retains its original layout and behavior.
        let address_slot_capacity = ((window.size - u64::from(wide)) / 16 + 1).min(8) as usize;
        let diversify_merge_addresses =
            context.randomization_enabled() && context.spec.rng_scheme.uses_isolated_v5_behavior();
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x4d45_5247_4500,
            0,
            0x4d45_5247_4500 ^ u64::from(hart),
        );
        let randomized_payloads = context.randomization_enabled();
        let mut operations = if randomized_payloads {
            Some(AluOperationCycle::for_slot(
                context,
                &mut rng,
                AluSlotContract::LeftInput,
            )?)
        } else {
            None
        };
        let runtime_address_slots = operations
            .as_ref()
            .filter(|operations| {
                diversify_merge_addresses
                    && address_slot_capacity >= 2
                    && operations.has_positive_base_integer_operation(context.request.xlen)
            })
            .map(|_| {
                largest_power_of_two_not_exceeding(
                    address_slot_capacity.min(address_plan_length.max(2)),
                )
            })
            .filter(|slots| *slots >= 2);
        // Keep V5's prior static layout whenever a positive-weight ordinary
        // integer producer is unavailable. The dynamic contract requires a
        // power-of-two selector domain so its low-bit mask covers every slot.
        let slots = runtime_address_slots.unwrap_or_else(|| {
            if diversify_merge_addresses {
                address_slot_capacity.min(address_plan_length.max(1))
            } else {
                address_slot_capacity.min(2)
            }
        });
        let runtime_address_selection = runtime_address_slots.is_some();
        let mut address_rng = context.rng_for_slot_compatible(
            hart,
            0x4d45_5247_4144_4452,
            0,
            0x4d45_5247_4144_4452 ^ u64::from(hart),
        );
        let first_slot = if diversify_merge_addresses {
            let choices = address_slot_capacity - slots + 1;
            window.base + (address_rng.index(choices) as u64) * 16
        } else {
            window.base
        };
        let span = (slots as u64 - 1) * 16 + u64::from(wide);
        let mut emitter = emitter_for(hart, context);
        let registers = emitter.registers;
        resource_allocator
            .reserve_register_list(
                hart,
                FragmentRegisterRole::Writable,
                format!("s02-store-merge-registers-h{hart}"),
                &registers.ordinary(),
            )
            .map_err(|error| {
                FragmentValidationError::ResourceViolation(error.to_string())
            })?;
        if runtime_address_selection {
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
            // One runtime-selected merge may touch any complete slot in this
            // envelope. Lease that physical candidate domain before emitting
            // its address producer and the four dependent accesses.
            resource_allocator
                .reserve_bytes_with_alias_policy(
                    FragmentMemoryRole::Private(hart),
                    format!("s02-store-merge-candidate-h{hart}"),
                    &private_object.object_id,
                    ByteRange::new(first_slot, span),
                    FragmentResourceAliasPolicy::SameOwnerSameRole,
                )
                .map_err(|error| {
                    FragmentValidationError::ResourceViolation(error.to_string())
                })?;
        }
        let mut authorized_private = ByteSet::new();
        authorized_private.insert(ByteRange::new(window.base, window.size));
        // The merge needs every selected slot defined before the body's first
        // read. Unselected address space remains outside the fragment's write
        // footprint.
        zero_span(
            &mut emitter,
            first_slot,
            span,
            wide,
            &context.request.width_bytes_domain,
        )?;
        if randomized_payloads {
            // `emitter_for` initializes every ordinary role (including the
            // accumulator, result and store-value registers) before READY.
            // Replace the two producer inputs with deterministic per-instance
            // values so the randomized chains do not begin from an all-zero
            // register state.
            emitter
                .li(registers.accumulator, rng.constant(), None)
                .map_err(emit_error)?;
            emitter
                .li(registers.result, rng.constant(), None)
                .map_err(emit_error)?;
        }
        super::ready(&mut emitter, context)?;
        for step in 0..body_length {
            let offset = first_slot + (step as u64 % slots as u64) * 16;
            let signed = randomized_load_signedness(context, &mut rng, wide)?;
            if runtime_address_selection {
                let operations = operations.as_mut().ok_or_else(|| {
                    FragmentValidationError::ResourceViolation(
                        "V5 store-merge address selection lost its ALU operation cycle".into(),
                    )
                })?;
                // The preceding iteration's readback load and consumer may
                // leave `result` and `accumulator` abstractly nondeterministic.
                // Do not feed either value into the next address selector:
                // selector safety requires a value shared by every
                // implementation. `data` and `value` are dead at this
                // point (the base and next payload are rebuilt below), so
                // seed them and the selector destination from this instance's
                // deterministic RNG stream before constructing the producer.
                emitter
                    .li(registers.data, rng.constant(), None)
                    .map_err(emit_error)?;
                emitter
                    .li(registers.value, rng.constant(), None)
                    .map_err(emit_error)?;
                emitter
                    .li(registers.result, rng.constant(), None)
                    .map_err(emit_error)?;
                let index_operation = operations
                    .next_positive_base_integer_operation(&mut rng, context.request.xlen)
                    .ok_or_else(|| {
                        FragmentValidationError::CapabilityUnavailable(
                            "V5 store-merge has no positive-weight base integer address producer"
                                .into(),
                        )
                    })?;
                emitter.with_scene_span_named(
                    format!("s02-store-merge-h{hart}-i{step}-address-producer"),
                    |emitter| {
                        emit_operation_in_slot_with_role(
                            emitter,
                            &mut rng,
                            &index_operation,
                            registers.result,
                            registers.data,
                            registers.value,
                            AluSlotContract::LeftInput,
                            // This is the real randomized selector producer,
                            // not protocol scaffolding. Keep its RandomBody
                            // provenance so the sealed dependency verifier
                            // can certify the dynamic address came from an
                            // emitted requested ALU result.
                            FragmentInstructionRole::RandomBody,
                        )
                    },
                )?;
                let selector_mask = i64::try_from(slots - 1).map_err(|_| {
                    FragmentValidationError::ResourceViolation(
                        "store-merge selector mask does not fit its immediate".into(),
                    )
                })?;
                emitter
                    .alu_imm(
                        "andi",
                        registers.result,
                        registers.result,
                        selector_mask,
                    )
                    .map_err(emit_error)?;
                // The selected seed can let the symbolic evaluator fold this
                // masked selector to one exact constant. Preserve the full
                // bounded runtime domain admitted by the mask so the later
                // scale/add reconstructs the complete dynamic address range.
                emitter
                    .widen_deterministic_scalar_range(
                        registers.result,
                        u64::try_from(slots - 1).map_err(|_| {
                            FragmentValidationError::ResourceViolation(
                                "store-merge selector bound does not fit the symbolic domain"
                                    .into(),
                            )
                        })?,
                    )
                    .map_err(emit_error)?;
                emitter
                    .alu_imm("slli", registers.result, registers.result, 4)
                    .map_err(emit_error)?;
                emitter.data_address_at(first_slot).map_err(emit_error)?;
                emitter
                    .alu(
                        "add",
                        registers.address,
                        registers.address,
                        registers.result,
                    )
                    .map_err(emit_error)?;
                let expected_maximum =
                    first_slot
                        .checked_add((slots as u64 - 1) * 16)
                        .ok_or_else(|| {
                            FragmentValidationError::ResourceViolation(
                                "store-merge dynamic address range overflows".into(),
                            )
                        })?;
                let expected_domain = AddressDomain {
                    minimum_offset: first_slot,
                    maximum_offset: expected_maximum,
                    step_bytes: 16,
                };
                if emitter.address_domain(registers.address) != Some(expected_domain) {
                    return Err(FragmentValidationError::ResourceViolation(
                        "store-merge address GPR does not retain the bounded runtime selector domain"
                            .into(),
                    ));
                }

                // The ALU adapters are restricted to ordinary base forms
                // after address construction, so they can update each store
                // payload without clobbering the live base-address GPR.
                emitter.with_scene_span_named(
                    format!("s02-store-merge-h{hart}-i{step}-payload-0"),
                    |emitter| {
                        emit_store_merge_payload_address_safe(
                            emitter,
                            &mut rng,
                            operations,
                            registers,
                        )
                    },
                )?;
                let wide_store = store_merge_dynamic_access(
                    &emitter,
                    registers.address,
                    first_slot,
                    slots,
                    0,
                    wide,
                    wide,
                    &authorized_private,
                )?;
                emitter.with_scene_span_named(
                    format!("s02-store-merge-h{hart}-i{step}-target-store-0"),
                    |emitter| {
                        emitter
                            .store_displaced(registers.value, wide, 0, offset)
                            .map_err(emit_error)?;
                        emitter
                            .mark_last_instruction_dynamic(wide_store)
                            .map_err(emit_error)
                    },
                )?;

                // A halfword two bytes in, overwriting the wide store's bytes.
                emitter.with_scene_span_named(
                    format!("s02-store-merge-h{hart}-i{step}-payload-1"),
                    |emitter| {
                        emit_store_merge_payload_address_safe(
                            emitter,
                            &mut rng,
                            operations,
                            registers,
                        )
                    },
                )?;
                let half_store = store_merge_dynamic_access(
                    &emitter,
                    registers.address,
                    first_slot,
                    slots,
                    2,
                    2,
                    2,
                    &authorized_private,
                )?;
                emitter.with_scene_span_named(
                    format!("s02-store-merge-h{hart}-i{step}-target-store-1"),
                    |emitter| {
                        emitter
                            .store_displaced(registers.value, 2, 2, offset + 2)
                            .map_err(emit_error)?;
                        emitter
                            .mark_last_instruction_dynamic(half_store)
                            .map_err(emit_error)
                    },
                )?;

                // A byte three bytes in, overwriting the halfword's high byte
                // in the fixed little-endian profile.
                emitter.with_scene_span_named(
                    format!("s02-store-merge-h{hart}-i{step}-payload-2"),
                    |emitter| {
                        emit_store_merge_payload_address_safe(
                            emitter,
                            &mut rng,
                            operations,
                            registers,
                        )
                    },
                )?;
                let byte_store = store_merge_dynamic_access(
                    &emitter,
                    registers.address,
                    first_slot,
                    slots,
                    3,
                    1,
                    1,
                    &authorized_private,
                )?;
                emitter.with_scene_span_named(
                    format!("s02-store-merge-h{hart}-i{step}-target-store-2"),
                    |emitter| {
                        emitter
                            .store_displaced(registers.value, 1, 3, offset + 3)
                            .map_err(emit_error)?;
                        emitter
                            .mark_last_instruction_dynamic(byte_store)
                            .map_err(emit_error)
                    },
                )?;

                // Read the selected slot back whole with no intervening
                // fence. All four accesses use the same base GPR version.
                let wide_load = store_merge_dynamic_access(
                    &emitter,
                    registers.address,
                    first_slot,
                    slots,
                    0,
                    wide,
                    wide,
                    &authorized_private,
                )?;
                emitter.with_scene_span_named(
                    format!("s02-store-merge-h{hart}-i{step}-target-readback"),
                    |emitter| {
                        emitter
                            .load_displaced(registers.result, wide, signed, 0, offset)
                            .map_err(emit_error)?;
                        emitter
                            .mark_last_instruction_dynamic(wide_load)
                            .map_err(emit_error)
                    },
                )?;
            } else {
                // Static and legacy streams retain the original materialized
                // accesses and payload instruction ordering.
                emitter.data_address_at(offset).map_err(emit_error)?;
                if let Some(operations) = operations.as_mut() {
                    emitter.with_scene_span_named(
                        format!("s02-store-merge-h{hart}-i{step}-payload-0"),
                        |emitter| {
                            emit_store_merge_payload(emitter, &mut rng, operations, registers)
                        },
                    )?;
                } else {
                    emitter
                        .li(registers.value, rng.constant(), None)
                        .map_err(emit_error)?;
                }
                emitter.with_scene_span_named(
                    format!("s02-store-merge-h{hart}-i{step}-target-store-0"),
                    |emitter| emitter.store(registers.value, wide, offset).map_err(emit_error),
                )?;
                emitter.data_address_at(offset + 2).map_err(emit_error)?;
                if let Some(operations) = operations.as_mut() {
                    emitter.with_scene_span_named(
                        format!("s02-store-merge-h{hart}-i{step}-payload-1"),
                        |emitter| {
                            emit_store_merge_payload(emitter, &mut rng, operations, registers)
                        },
                    )?;
                } else {
                    emitter
                        .li(registers.value, rng.constant() & 0xffff, None)
                        .map_err(emit_error)?;
                }
                emitter.with_scene_span_named(
                    format!("s02-store-merge-h{hart}-i{step}-target-store-1"),
                    |emitter| emitter.store(registers.value, 2, offset + 2).map_err(emit_error),
                )?;
                emitter.data_address_at(offset + 3).map_err(emit_error)?;
                if let Some(operations) = operations.as_mut() {
                    emitter.with_scene_span_named(
                        format!("s02-store-merge-h{hart}-i{step}-payload-2"),
                        |emitter| {
                            emit_store_merge_payload(emitter, &mut rng, operations, registers)
                        },
                    )?;
                } else {
                    emitter
                        .li(registers.value, rng.constant() & 0xff, None)
                        .map_err(emit_error)?;
                }
                emitter.with_scene_span_named(
                    format!("s02-store-merge-h{hart}-i{step}-target-store-2"),
                    |emitter| emitter.store(registers.value, 1, offset + 3).map_err(emit_error),
                )?;
                emitter.data_address_at(offset).map_err(emit_error)?;
                emitter.with_scene_span_named(
                    format!("s02-store-merge-h{hart}-i{step}-target-readback"),
                    |emitter| {
                        emitter
                            .load(registers.result, wide, signed, offset, false)
                            .map_err(emit_error)
                    },
                )?;
            }
            let operation = operations
                .as_mut()
                .map(|operations| operations.next(&mut rng))
                // Preserve the original fixed-template consumer when slot
                // randomization is disabled.
                .unwrap_or_else(|| "xor".to_string());
            let emit_consumer = |emitter: &mut HartEmitter,
                                 rng: &mut crate::fragments::rng::SplitMix64|
             -> Result<(), FragmentValidationError> {
                emit_operation_in_slot(
                    emitter,
                    rng,
                    &operation,
                    registers.accumulator,
                    registers.result,
                    registers.result,
                    AluSlotContract::LeftInput,
                )
            };
            if randomized_payloads {
                emitter.with_scene_span_named(
                    format!("s02-store-merge-h{hart}-i{step}-readback-consumer"),
                    |emitter| emit_consumer(emitter, &mut rng),
                )?;
            } else {
                emit_consumer(&mut emitter, &mut rng)?;
            }
            // The next merge iteration consumes this accumulator version,
            // preserving a real cross-iteration dataflow chain.
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), ByteSet::new())
}

fn largest_power_of_two_not_exceeding(value: usize) -> usize {
    if value == 0 {
        0
    } else {
        1usize << (usize::BITS - 1 - value.leading_zeros())
    }
}

/// Build and independently bound one S02 dynamic access from the current
/// address-register version. The envelope includes the architectural
/// displacement and complete access width, not just the representative slot.
fn store_merge_dynamic_access(
    emitter: &HartEmitter,
    base_register: u8,
    first_slot: u64,
    slots: usize,
    displacement: u64,
    width: u8,
    required_alignment: u8,
    authorized_private: &ByteSet,
) -> Result<LocalDynamicAddress, FragmentValidationError> {
    let maximum_offset = first_slot
        .checked_add((slots as u64 - 1).checked_mul(16).ok_or_else(|| {
            FragmentValidationError::ResourceViolation(
                "store-merge dynamic address stride overflows".into(),
            )
        })?)
        .ok_or_else(|| {
            FragmentValidationError::ResourceViolation(
                "store-merge dynamic address range overflows".into(),
            )
        })?;
    let domain = emitter.address_domain(base_register).ok_or_else(|| {
        FragmentValidationError::ResourceViolation(
            "store-merge access lost its deterministic address-register domain".into(),
        )
    })?;
    let expected_domain = AddressDomain {
        minimum_offset: first_slot,
        maximum_offset,
        step_bytes: 16,
    };
    let displacement_i64 = i64::try_from(displacement).map_err(|_| {
        FragmentValidationError::ResourceViolation(
            "store-merge displacement does not fit the verifier contract".into(),
        )
    })?;
    let envelope = emitter
        .validate_private_address_domain(
            base_register,
            displacement_i64,
            width,
            required_alignment,
            authorized_private,
        )
        .map_err(emit_error)?;
    let expected_start = first_slot.checked_add(displacement).ok_or_else(|| {
        FragmentValidationError::ResourceViolation(
            "store-merge dynamic envelope start overflows".into(),
        )
    })?;
    let expected_end = maximum_offset
        .checked_add(displacement)
        .and_then(|start| start.checked_add(u64::from(width)))
        .ok_or_else(|| {
            FragmentValidationError::ResourceViolation(
                "store-merge dynamic envelope end overflows".into(),
            )
        })?;
    if domain != expected_domain
        || envelope
            != (ByteRange {
                start: expected_start,
                end: expected_end,
            })
    {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "store-merge dynamic access range {:?} with envelope [{:#x}, {:#x}) differs from expected domain {:?}",
            domain, envelope.start, envelope.end, expected_domain
        )));
    }
    Ok(LocalDynamicAddress {
        base_register,
        displacement: displacement_i64,
        domain,
        envelope,
    })
}

/// Generate a store payload without using focused operand adapters. Its
/// destination stays within the payload registers, preserving the selected
/// runtime base address until the corresponding S02 access retires.
fn emit_store_merge_payload_address_safe(
    emitter: &mut HartEmitter,
    rng: &mut crate::fragments::rng::SplitMix64,
    operations: &mut AluOperationCycle,
    registers: crate::fragments::emitter::FragmentRegisters,
) -> Result<(), FragmentValidationError> {
    for destination in [registers.accumulator, registers.value] {
        let operation = operations
            .next_positive_base_integer_operation(rng, emitter.xlen)
            .ok_or_else(|| {
                FragmentValidationError::CapabilityUnavailable(
                    "V5 store-merge has no positive-weight base integer payload operation".into(),
                )
            })?;
        emit_operation_in_slot(
            emitter,
            rng,
            &operation,
            destination,
            registers.accumulator,
            registers.result,
            AluSlotContract::LeftInput,
        )?;
    }
    Ok(())
}

/// Produce one store payload through a two-instruction ALU chain. Ordinary
/// narrow stores define the written byte mask by access width and retain the
/// low payload bytes, so generation needs no extra masking opcode.
fn emit_store_merge_payload(
    emitter: &mut HartEmitter,
    rng: &mut crate::fragments::rng::SplitMix64,
    operations: &mut AluOperationCycle,
    registers: crate::fragments::emitter::FragmentRegisters,
) -> Result<(), FragmentValidationError> {
    for destination in [registers.accumulator, registers.value] {
        let operation = operations.next(rng);
        emit_operation_in_slot(
            emitter,
            rng,
            &operation,
            destination,
            registers.accumulator,
            registers.result,
            AluSlotContract::LeftInput,
        )?;
    }
    Ok(())
}

/// Build the focused store's data with two compared ordinary ALU operations.
/// The second operation consumes the first operation's result and writes the
/// exact GPR used as the store's value operand. No address construction or
/// other instruction is inserted between this producer chain and the store.
fn emit_data_late_store_payload(
    context: &FragmentBuildContext<'_>,
    use_instruction_library: bool,
    emitter: &mut HartEmitter,
    rng: &mut crate::fragments::rng::SplitMix64,
    operations: &mut AluOperationCycle,
    registers: crate::fragments::emitter::FragmentRegisters,
) -> Result<(), FragmentValidationError> {
    let first = operations.next(rng);
    emit_private_memory_dataflow_operation(
        context,
        emitter,
        rng,
        &first,
        registers.result,
        registers.accumulator,
        registers.value,
        AluSlotContract::LeftInput,
        use_instruction_library,
    )?;
    let second = operations.next(rng);
    emit_private_memory_dataflow_operation(
        context,
        emitter,
        rng,
        &second,
        registers.value,
        registers.result,
        registers.accumulator,
        AluSlotContract::LeftInput,
        use_instruction_library,
    )
}

/// A wide access that straddles an eight-byte boundary inside one window.
///
/// The access is not naturally aligned, so the implementation must split it,
/// replay part of it, or merge head and tail requests. None of that is
/// observable: the bytes are this hart's own, no peer touches them, and the
/// access completes normally, so the resulting image has one value. What the
/// shape checks is that every byte of the wide access is written and read
/// back, including the bytes on either side of the split.
///
/// The split stays inside the hart's own window and
/// uses the XLEN's widest legal access, so an RV32 run gets an unaligned `lw`
/// and an RV64 run an unaligned `ld`.
///
/// Only selectable when the platform declares that such an access completes
/// normally with full per-instruction byte effects; without that contract the
/// comparison could not attribute a partially completed access to an
/// instruction.
fn split_access(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    let body_length = context.core_body_iterations();
    let wide = context.word_width();
    // A wide access starting four bytes into an eight-byte slot crosses the
    // slot boundary without leaving the window. The zeroing span and the
    // trailing read need one further slot.
    let base = 8u64;
    let span = base + 8 + u64::from(wide);
    // Cross an eight-byte boundary at both XLENs. A fixed displacement of 4
    // would be naturally aligned on RV32 and would exercise no split at all.
    let displacement = 8 - u64::from(wide) / 2;
    if context.private_size < span {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "the split-access shape needs at least {span} bytes of private window, found {}",
            context.private_size
        )));
    }
    let mut emitters = Vec::with_capacity(hart_count as usize);
    for hart in 0..hart_count {
        let window = PrivateWindow::new(context, hart)?;
        let mut emitter = emitter_for(hart, context);
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x5350_4c49_5400,
            0,
            0x5350_4c49_5400 ^ u64::from(hart),
        );
        let random_slot_active = context.randomization_enabled() && body_length > 0;
        let randomized_body = random_slot_active
            && super::reg::has_positive_weight_operation_for_slot(
                context,
                AluSlotContract::LeftInput,
            );
        if random_slot_active && !randomized_body {
            return Err(FragmentValidationError::CapabilityUnavailable(
                "split-access randomization needs a positive-weight request-supported GPR producer and consumer"
                    .into(),
            ));
        }
        let mut operations = if randomized_body {
            Some(AluOperationCycle::for_slot(
                context,
                &mut rng,
                AluSlotContract::LeftInput,
            )?)
        } else {
            None
        };
        // Keep a request-supported ordinary consumer for the misaligned
        // wide readback in its own deterministic slot stream. The following
        // half/guard reads intentionally overwrite `result`, so consuming the
        // target read here is the only direct producer→target→consumer chain.
        let mut readback_consumer_rng = context.rng_for_slot_compatible(
            hart,
            0x5350_4c49_545f_434f,
            0,
            0x5350_4c49_545f_434f ^ u64::from(hart),
        );
        let mut readback_consumers = if randomized_body {
            Some(AluOperationCycle::for_slot(
                context,
                &mut readback_consumer_rng,
                AluSlotContract::LeftInput,
            )?)
        } else {
            None
        };
        let registers = emitter.registers;
        // Zero the whole span first so every byte a later read exposes has a
        // defined initializer, including the tail the split access writes.
        zero_span(
            &mut emitter,
            window.base + base,
            span - base,
            wide,
            &context.request.width_bytes_domain,
        )?;
        if randomized_body {
            // The random producer below starts from initialized GPR versions;
            // fixed and zero-budget instances retain the original zero seeds.
            emitter
                .li(registers.value, rng.constant(), None)
                .map_err(emit_error)?;
            emitter
                .li(registers.accumulator, rng.constant(), None)
                .map_err(emit_error)?;
        }
        super::ready(&mut emitter, context)?;

        for step in 0..body_length {
            emitter.with_scene_span_named(
                format!("s05-split-access-h{hart}-i{step}-complete-iteration"),
                |emitter| {
            if randomized_body {
                let operation = operations
                    .as_mut()
                    .expect("active split-access random slot has an operation cycle")
                    .next(&mut rng);
                emit_operation_in_slot(
                    emitter,
                    &mut rng,
                    &operation,
                    registers.value,
                    registers.value,
                    registers.accumulator,
                    AluSlotContract::LeftInput,
                )?;
            } else {
                let value = rng.constant();
                emitter
                    .li(registers.value, value, None)
                    .map_err(emit_error)?;
            }
            // The wide store starts halfway before the next boundary, so it
            // covers the top half of one slot and the bottom half of the next.
            emitter
                .store_unaligned(registers.value, wide, window.base + base, displacement)
                .map_err(emit_error)?;
            // Read the two halves back separately and then whole, so the
            // split's full byte effect is compared rather than only its end
            // points.
            let signed = randomized_load_signedness(context, &mut rng, wide)?;
            emitter
                .load_unaligned(
                    registers.result,
                    wide,
                    signed,
                    window.base + base,
                    displacement,
                    false,
                )
                .map_err(emit_error)?;
            if let Some(consumers) = readback_consumers.as_mut() {
                let operation = consumers.next(&mut readback_consumer_rng);
                emit_operation_in_slot(
                    emitter,
                    &mut readback_consumer_rng,
                    &operation,
                    registers.accumulator,
                    registers.result,
                    registers.accumulator,
                    AluSlotContract::LeftInput,
                )?;
            }
            // Observe both split halves independently, including all bytes
            // rather than just the two endpoints.
            let half = wide / 2;
            let split_offset = window.base + base + displacement;
            let signed = randomized_load_signedness(context, &mut rng, half)?;
            emitter
                .load_at(registers.result, half, signed, split_offset)
                .map_err(emit_error)?;
            let signed = randomized_load_signedness(context, &mut rng, half)?;
            emitter
                .load_at(
                    registers.accumulator,
                    half,
                    signed,
                    split_offset + u64::from(half),
                )
                .map_err(emit_error)?;
            // Adjacent initialized guards catch an incorrect head/tail write
            // mask without depending on how the implementation splits beats.
            let signed = randomized_load_signedness(context, &mut rng, half)?;
            emitter
                .load_at(
                    registers.result,
                    half,
                    signed,
                    split_offset - u64::from(half),
                )
                .map_err(emit_error)?;
            let signed = randomized_load_signedness(context, &mut rng, half)?;
            emitter
                .load_at(
                    registers.accumulator,
                    half,
                    signed,
                    split_offset + u64::from(wide),
                )
                .map_err(emit_error)?;
            let signed = randomized_load_signedness(context, &mut rng, wide)?;
            emitter
                .load_unaligned(
                    registers.result,
                    wide,
                    signed,
                    window.base + base + 8,
                    0,
                    false,
                )
                .map_err(emit_error)?;
            // Randomized positive-budget bodies use the checked request
            // cycle. The fixed/off path has no cycle by design and keeps its
            // historical XOR recurrence.
            let operation = operations
                .as_mut()
                .map(|operations| operations.next(&mut rng))
                .unwrap_or_else(|| "xor".to_string());
            emit_operation(
                emitter,
                &mut rng,
                &operation,
                registers.accumulator,
                registers.accumulator,
                registers.result,
                step % 3 == 2,
            )?;
            if step % 3 == 2 {
                let signed = randomized_load_signedness(context, &mut rng, wide)?;
                emitter
                    .load_unaligned(
                        registers.result,
                        wide,
                        signed,
                        window.base + base,
                        displacement,
                        false,
                    )
                    .map_err(emit_error)?;
                let operation = operations
                    .as_mut()
                    .map(|operations| operations.next(&mut rng))
                    .unwrap_or_else(|| "xor".to_string());
                emit_operation(
                    emitter,
                    &mut rng,
                    &operation,
                    registers.accumulator,
                    registers.accumulator,
                    registers.result,
                    true,
                )?;
            }
            Ok(())
                },
            )?;
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), ByteSet::new())
}

/// A guard word and a write area that share low address bits but no bytes.
///
/// The manual's S03: the two regions sit one cache line apart inside the
/// hart's own window, so their index bits collide while their physical bytes
/// do not. The guard must keep its initialized value across every store to the
/// write area. The guard uses a width admitted by the request and is paired
/// with the widest fitting store, which can exercise the full doubleword
/// forwarding mask on RV64 when that width is enabled.
fn forwarding_guard(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    let body_length = context.core_body_iterations();
    // Prefer the widest sub-word guard admitted by this request. If the
    // request only admits wider scalar accesses (for example RV64 with an
    // eight-byte-only width domain), use its narrowest admitted width instead
    // of emitting an unrequested `sw`/`lw` pair. The resulting footprint is
    // still bounded by the owner's private window below.
    let guard_width = context
        .request
        .width_bytes_domain
        .iter()
        .copied()
        .filter(|width| *width <= 4)
        .max()
        .or_else(|| context.request.width_bytes_domain.iter().copied().min())
        .ok_or_else(|| {
            FragmentValidationError::CapabilityUnavailable(
                "the forwarding-guard shape needs an admitted scalar access width".into(),
            )
        })?;
    let mut emitters = Vec::with_capacity(hart_count as usize);
    let mut resource_allocator = FragmentResourceAllocator::new(&context.spec.resources)
        .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
    for hart in 0..hart_count {
        let window = PrivateWindow::new(context, hart)?;
        let write_area = window.base + 64;
        if !window.contains(write_area, guard_width) {
            return Err(FragmentValidationError::CapabilityUnavailable(format!(
                "the forwarding-guard shape needs {} bytes of private window, found {}",
                64 + u64::from(guard_width),
                window.size
            )));
        }
        let write_width = context
            .request
            .width_bytes_domain
            .iter()
            .copied()
            .filter(|width| window.contains(write_area, *width))
            .max()
            .unwrap_or(guard_width);
        let mut emitter = emitter_for(hart, context);
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x4755_4152_4400,
            0,
            0x4755_4152_4400 ^ u64::from(hart),
        );
        let mut operations = AluOperationCycle::new(context, &mut rng)?;
        let randomized_body = context.randomization_enabled();
        // Keep the producer and independent-work cycle untouched. Guard-load
        // consumption has a separate binary-only domain because unary and
        // immediate LeftInput operations can otherwise ignore `result`.
        let mut guard_consumer_rng = context.rng_for_slot_compatible(
            hart,
            0x4755_4152_445f_434f,
            0,
            0x4755_4152_445f_434f ^ u64::from(hart),
        );
        let mut guard_consumers = if randomized_body
            && has_positive_weight_operation_for_slot(context, AluSlotContract::BothInputs)
        {
            Some(AluOperationCycle::for_slot(
                context,
                &mut guard_consumer_rng,
                AluSlotContract::BothInputs,
            )?)
        } else {
            None
        };
        // In the versioned randomized path, read the write-area target back
        // and consume that exact value before checking the independent guard.
        // Older RNG schemes keep their emitted stream unchanged.
        let mut writeback_consumer_rng = context.rng_for_slot_compatible(
            hart,
            0x4755_4152_445f_5752,
            0,
            0x4755_4152_445f_5752 ^ u64::from(hart),
        );
        let mut writeback_consumers = if randomized_body
            && context.spec.rng_scheme.uses_isolated_v6_behavior()
            && body_length > 0
            && has_positive_weight_operation_for_slot(context, AluSlotContract::LeftInput)
        {
            Some(AluOperationCycle::for_slot(
                context,
                &mut writeback_consumer_rng,
                AluSlotContract::LeftInput,
            )?)
        } else {
            None
        };
        let registers = emitter.registers;
        resource_allocator
            .reserve_register_list(
                hart,
                FragmentRegisterRole::Writable,
                format!("s03-forwarding-guard-registers-h{hart}"),
                &registers.ordinary(),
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
        resource_allocator
            .reserve_bytes(
                FragmentMemoryRole::Private(hart),
                format!("s03-forwarding-guard-h{hart}"),
                &private_object.object_id,
                ByteRange::new(window.base, u64::from(guard_width)),
            )
            .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
        resource_allocator
            .reserve_bytes(
                FragmentMemoryRole::Private(hart),
                format!("s03-forwarding-write-area-h{hart}"),
                &private_object.object_id,
                ByteRange::new(write_area, u64::from(write_width)),
            )
            .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
        emitter.data_address_at(window.base).map_err(emit_error)?;
        emitter
            .li(registers.value, rng.constant() & 0xffff_ffff, None)
            .map_err(emit_error)?;
        emitter
            .store(registers.value, guard_width, window.base)
            .map_err(emit_error)?;
        emitter.data_address_at(write_area).map_err(emit_error)?;
        emitter.li(registers.value, 0, None).map_err(emit_error)?;
        emitter
            .store(registers.value, write_width, write_area)
            .map_err(emit_error)?;
        if randomized_body {
            // Start the producer and independent-work chains from explicit
            // per-instance values instead of emitter_for's all-zero seeds.
            emitter
                .li(registers.accumulator, rng.constant(), None)
                .map_err(emit_error)?;
            emitter
                .li(registers.value, rng.constant(), None)
                .map_err(emit_error)?;
        }
        super::ready(&mut emitter, context)?;

        for iteration in 0..body_length {
            if randomized_body {
                // Build the store payload from a live ordinary-GPR chain.
                // Its result is the value consumed by the write-area store;
                // it reads only the active payload and accumulator versions.
                let operation = operations.next(&mut rng);
                emitter.with_scene_span_named(
                    format!("s03-forwarding-h{hart}-i{iteration}-payload-producer"),
                    |emitter| {
                        emit_operation_in_slot(
                            emitter,
                            &mut rng,
                            &operation,
                            registers.value,
                            registers.value,
                            registers.accumulator,
                            AluSlotContract::LeftInput,
                        )
                    },
                )?;
                // Materialize the fixed address after the ALU slot in case a
                // constrained catalog form needed an ordinary-register
                // adapter while binding its operands.
                emitter.data_address_at(write_area).map_err(emit_error)?;
            } else {
                emitter.data_address_at(write_area).map_err(emit_error)?;
                emitter
                    .li(registers.value, rng.constant(), None)
                    .map_err(emit_error)?;
            }
            emitter
                .store(registers.value, write_width, write_area)
                .map_err(emit_error)?;
            if randomized_body {
                // Independent work separates the write from the guard read.
                // Its accumulator result remains live and is consumed by the
                // existing post-load guard consumer below.
                let operation = operations.next(&mut rng);
                emitter.with_scene_span_named(
                    format!("s03-forwarding-h{hart}-i{iteration}-independent-work"),
                    |emitter| {
                        emit_operation_in_slot(
                            emitter,
                            &mut rng,
                            &operation,
                            registers.accumulator,
                            registers.accumulator,
                            registers.accumulator,
                            AluSlotContract::LeftInput,
                        )
                    },
                )?;
            }
            if let Some(writeback_consumers) = writeback_consumers.as_mut() {
                // Complete a real producer → private store → same-address
                // load → ordinary GPR consumer chain. This load observes the
                // just-written payload, while the separate guard load below
                // still checks that the non-overlapping guard stayed intact.
                emitter.data_address_at(write_area).map_err(emit_error)?;
                let signed =
                    randomized_load_signedness(context, &mut writeback_consumer_rng, write_width)?;
                emitter
                    .load(registers.result, write_width, signed, write_area, false)
                    .map_err(emit_error)?;
                let operation = writeback_consumers.next(&mut writeback_consumer_rng);
                emitter.with_scene_span_named(
                    format!("s03-forwarding-h{hart}-i{iteration}-writeback-consumer"),
                    |emitter| {
                        emit_operation_in_slot(
                            emitter,
                            &mut writeback_consumer_rng,
                            &operation,
                            registers.accumulator,
                            registers.result,
                            registers.accumulator,
                            AluSlotContract::LeftInput,
                        )
                    },
                )?;
            }
            emitter.data_address_at(window.base).map_err(emit_error)?;
            let signed = randomized_load_signedness(context, &mut rng, guard_width)?;
            emitter
                .load(registers.result, guard_width, signed, window.base, false)
                .map_err(emit_error)?;
            if let Some(guard_consumers) = guard_consumers.as_mut() {
                let operation = guard_consumers.next(&mut guard_consumer_rng);
                emitter.with_scene_span_named(
                    format!("s03-forwarding-h{hart}-i{iteration}-guard-consumer"),
                    |emitter| {
                        emit_operation_in_slot(
                            emitter,
                            &mut guard_consumer_rng,
                            &operation,
                            registers.accumulator,
                            registers.accumulator,
                            registers.result,
                            AluSlotContract::BothInputs,
                        )
                    },
                )?;
            } else {
                // Preserve the legal fixed path, and the existing randomized
                // path for requests without a positive-weight binary form.
                // In randomized mode, make the guard load the LeftInput so
                // unary and immediate consumers still use its exact result.
                let operation = operations.next(&mut rng);
                let left = if randomized_body {
                    registers.result
                } else {
                    registers.accumulator
                };
                if randomized_body {
                    emitter.with_scene_span_named(
                        format!("s03-forwarding-h{hart}-i{iteration}-guard-consumer"),
                        |emitter| {
                            emit_operation(
                                emitter,
                                &mut rng,
                                &operation,
                                registers.accumulator,
                                left,
                                registers.result,
                                false,
                            )
                        },
                    )?;
                } else {
                    emit_operation(
                        &mut emitter,
                        &mut rng,
                        &operation,
                        registers.accumulator,
                        left,
                        registers.result,
                        false,
                    )?;
                }
            }
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), ByteSet::new())
}
