//! `STABLE_UPDATE`: same-address shared updates that keep the content.
//!
//! Both modes have the same guarantee: every write the *body* performs leaves
//! the byte image equal to the value already there.
//!
//! * Identity update — an AMO whose operand is the operation's identity for
//!   the access width (`add`/`xor`/`or` zero, `and` all ones, unsigned `minu`
//!   of the maximum, unsigned `maxu` of zero, signed `min` of the maximum and
//!   signed `max` of the minimum, each at the *actual* access width so a
//!   Zabha byte or halfword update uses its own width's identity). The
//!   returned old value and every written byte are the same under every legal
//!   serialization.
//! * Same-value store — the hart loads a byte range and stores the loaded
//!   value straight back. Every writer therefore writes the byte image that is
//!   already there.
//!
//! Known-image variants additionally select nonzero OR/AND and same-value
//! SWAP/min/max operands that preserve the instance's initialized K. The
//! validator certifies their actual opcode and input bytes; arbitrary ALU
//! chains and DUT results never supply an invariant certificate.
//!
//! Because the shared read/write area is a reused mutable window, no shape may
//! rely on the image a previous fragment left behind. Hart 0 therefore writes
//! every byte the body may touch before the READY rendezvous; the peer writes
//! nothing in INIT and reads only after the rendezvous has ordered hart 0's
//! initialization before it. The body that follows is strictly invariant.

use super::{FragmentBuildContext, VariantShape, emit_error, emitter_for, finish_fragment};
use crate::fragments::effect::PairFragment;
use crate::fragments::emitter::{
    HartEmitter, S07_KNOWN_IMAGE_ITERATION_SPAN_PREFIX,
    S07_KNOWN_IMAGE_RANDOM_FLOW_SPAN_ID, S07_KNOWN_IMAGE_RESULT_CONSUMER_SPAN_ID,
    S16_CAS_PAYLOAD_PRODUCER_SPAN_ID,
    S16_CAS_PAYLOAD_PRODUCER_STEP_SPAN_PREFIX, S16_CAS_READBACK_CONSUMER_SPAN_ID,
    S16_CAS_READBACK_CONSUMER_STEP_SPAN_PREFIX, S16_CAS_RESULT_CONSUMER_SPAN_ID,
    S16_CAS_RESULT_CONSUMER_STEP_SPAN_PREFIX,
};
use crate::fragments::resource::{ByteRange, ByteSet};
use crate::fragments::rng::SplitMix64;
use crate::fragments::spec::FragmentCapabilities;
use crate::fragments::validate::FragmentValidationError;
use riscv_instruction_types::XLen;

/// The largest shared span any shape in this family initializes and touches.
const MAX_SPAN: u64 = 64;
const RNG_SLOT_STABLE_UPDATE_RESULT_CONSUMER: u64 = 0x5354_4142_414c_5500;
const RNG_SLOT_GUARANTEED_CAS_PAYLOAD_PRODUCER: u64 = 0x5331_365f_4341_5350;
const B3_RUNTIME_INIT_RESULT_CONSUMER_SPAN_ID: &str = "b3-runtime-init-result-consumer";
const B3_STABLE_UPDATE_RESULT_CONSUMER_SPAN_ID: &str = "b3-stable-update-result-consumer";

/// An AMO identity operation: the assembly suffix, and the operand value that
/// leaves any byte image unchanged at that width.
#[derive(Debug, Clone, Copy)]
struct IdentityAmo {
    operation: &'static str,
    operand: u64,
}

/// Request-admitted spellings for one image-preserving AMO operation.
#[derive(Debug, Clone)]
struct IdentityAmoForm {
    identity: IdentityAmo,
    orderings: Vec<&'static str>,
    next_ordering: usize,
}

/// A seed-shuffled opcode cycle. Each pass visits every admitted AMO opcode
/// once before repeating; ordering suffixes rotate independently within each
/// opcode so they cannot crowd out opcode diversity in short bodies.
#[derive(Debug, Clone)]
struct IdentityAmoCycle {
    forms: Vec<IdentityAmoForm>,
    next: usize,
}

impl IdentityAmoCycle {
    fn new(context: &FragmentBuildContext<'_>, width: u8, rng: &mut SplitMix64) -> Self {
        let suffix = match (width, context.request.xlen) {
            (1, _) => "b",
            (2, _) => "h",
            (4, _) => "w",
            (8, XLen::X64) => "d",
            _ => {
                return Self {
                    forms: Vec::new(),
                    next: 0,
                };
            }
        };
        let mut forms = identity_operations(width)
            .into_iter()
            .filter_map(|identity| {
                let mut orderings: Vec<_> = ["", ".aq", ".rl", ".aqrl"]
                    .into_iter()
                    .filter(|ordering| {
                        context.request.supports_instruction(&format!(
                            "amo{}.{}{}",
                            identity.operation, suffix, ordering
                        ))
                    })
                    .collect();
                if orderings.is_empty() {
                    return None;
                }
                shuffle(&mut orderings, rng);
                Some(IdentityAmoForm {
                    identity,
                    orderings,
                    next_ordering: 0,
                })
            })
            .collect::<Vec<_>>();
        shuffle(&mut forms, rng);
        Self { forms, next: 0 }
    }

    fn is_empty(&self) -> bool {
        self.forms.is_empty()
    }

    fn next(&mut self) -> (IdentityAmo, &'static str) {
        let form_count = self.forms.len();
        let form = &mut self.forms[self.next];
        let ordering = form.orderings[form.next_ordering];
        form.next_ordering = (form.next_ordering + 1) % form.orderings.len();
        self.next = (self.next + 1) % form_count;
        (form.identity, ordering)
    }
}

fn shuffle<T>(items: &mut [T], rng: &mut SplitMix64) {
    for index in (1..items.len()).rev() {
        let selected = rng.index(index + 1);
        items.swap(index, selected);
    }
}

/// The identity operands for one access width.
///
/// Each operand is the operation's identity *at that width*, not at a fixed
/// word width: a byte `min` uses `i8::MAX` and a byte `minu` uses `0xff`, so
/// the same table is correct for the narrow Zabha widths as well as for word
/// and doubleword.
fn identity_operations(width: u8) -> Vec<IdentityAmo> {
    let bits = u32::from(width) * 8;
    let all_ones = if bits >= 64 {
        u64::MAX
    } else {
        (1u64 << bits) - 1
    };
    let signed_max = if bits >= 64 {
        i64::MAX as u64
    } else {
        (1u64 << (bits - 1)) - 1
    };
    let signed_min = if bits >= 64 {
        i64::MIN as u64
    } else {
        1u64 << (bits - 1)
    };
    vec![
        IdentityAmo {
            operation: "add",
            operand: 0,
        },
        IdentityAmo {
            operation: "xor",
            operand: 0,
        },
        IdentityAmo {
            operation: "or",
            operand: 0,
        },
        IdentityAmo {
            operation: "and",
            operand: all_ones,
        },
        // `minu` returns the old value only when the operand is the unsigned
        // maximum; `maxu` only when it is zero.
        IdentityAmo {
            operation: "minu",
            operand: all_ones,
        },
        IdentityAmo {
            operation: "maxu",
            operand: 0,
        },
        IdentityAmo {
            operation: "min",
            operand: signed_max,
        },
        IdentityAmo {
            operation: "max",
            operand: signed_min,
        },
    ]
}

/// Operations certified against this instance's concrete byte image. The
/// nonzero OR/AND and same-value SWAP exercise inputs that are not universal
/// identities, while every serialization still sees and writes the same K.
fn known_preserving_operations(width: u8, known: u64) -> Vec<IdentityAmo> {
    let mask = if width == 8 {
        u64::MAX
    } else {
        (1u64 << (u32::from(width) * 8)) - 1
    };
    let operand = known & mask;
    let mut operations = identity_operations(width);
    operations.extend(
        ["or", "and", "swap", "min", "max", "minu", "maxu"]
            .into_iter()
            .map(|operation| IdentityAmo { operation, operand }),
    );
    operations
}

pub(super) const VARIANTS: &[VariantShape] = &[
    VariantShape {
        name: "invariant-shared-update",
        requires: FragmentCapabilities::none(),
        shared_bytes: 64,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "mixed-width-mirror",
        requires: FragmentCapabilities::none(),
        shared_bytes: 16,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "same-value-echo",
        requires: FragmentCapabilities::none(),
        shared_bytes: 64,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "runtime-init-invariant",
        requires: FragmentCapabilities::none(),
        shared_bytes: 8,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "known-image-mirror",
        requires: FragmentCapabilities::none(),
        shared_bytes: 8,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "guaranteed-cas",
        // The width the CAS may use is checked against the run's own
        // `cas_width_bytes` in the builder, because the capability predicate is
        // a conjunction of booleans and does not compare widths.
        requires: FragmentCapabilities {
            atomic_cas: true,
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
        "mixed-width-mirror" => mixed_width_mirror(context, variant.name),
        "same-value-echo" => same_value_echo(context, variant.name),
        "runtime-init-invariant" => runtime_init_invariant(context, variant.name),
        "known-image-mirror" => known_image_mirror(context, variant.name),
        "guaranteed-cas" => guaranteed_cas(context, variant.name),
        _ => invariant_shared_update(context, variant.name),
    }
}

/// The shared span a body may touch: a bounded prefix of the shared window.
fn shared_span(context: &FragmentBuildContext<'_>, limit: u64) -> u64 {
    context.shared_rw_size.min(limit)
}

/// A nonzero generator constant masked to the access width.
fn nonzero_constant(rng: &mut SplitMix64, width: u8) -> u64 {
    let mask = if width >= 8 {
        u64::MAX
    } else {
        (1u64 << (u32::from(width) * 8)) - 1
    };
    (rng.constant() & mask) | 1
}

/// One same-value echo of `offset`: load and store the loaded value straight
/// back, so the write reintroduces the bytes that are already there.
fn echo_update(
    emitter: &mut HartEmitter,
    offset: u64,
    width: u8,
) -> Result<(), FragmentValidationError> {
    let registers = emitter.registers;
    emitter.data_address_at(offset).map_err(emit_error)?;
    emitter
        .load(registers.result, width, false, offset, false)
        .map_err(emit_error)?;
    emitter
        .store(registers.result, width, offset)
        .map_err(emit_error)?;
    emitter.mark_last_access_invariant();
    Ok(())
}

/// Consume the protected core's final ordinary AMO/load result in a bounded
/// GPR dataflow slot immediately after that core. Each operation reads the
/// preceding result and writes the same register, so the complete chain
/// cannot affect the stable shared image or change any of the core's shared
/// write events. The selected operation cycle is request-bounded and its
/// isolated seed is stable for this slot. A zero/off budget leaves the
/// historical stream untouched.
fn consume_result_with_alu(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    source: u8,
    stream: u64,
    span_id: Option<&'static str>,
) -> Result<(), FragmentValidationError> {
    if !context.randomization_enabled()
        || !super::reg::has_positive_weight_operation_for_slot(
            context,
            super::reg::AluSlotContract::LeftInput,
        )
    {
        return Ok(());
    }

    let hart = emitter.hart;
    let salt = RNG_SLOT_STABLE_UPDATE_RESULT_CONSUMER ^ stream;
    let mut rng = context.rng_for_slot_compatible(hart, salt, 0, salt ^ u64::from(hart));
    let consumer_budget = if span_id == Some(B3_RUNTIME_INIT_RESULT_CONSUMER_SPAN_ID)
        || span_id == Some(B3_STABLE_UPDATE_RESULT_CONSUMER_SPAN_ID)
    {
        context
            .request
            .b3_runtime_init_invariant_reduction
            .filter(|reduction| reduction.owner_instance_id == context.spec.instance_id)
            .map_or(context.spec.body_length, |reduction| {
                reduction.consumer_budget
            })
    } else {
        context.spec.body_length
    };
    let emit_chain = |emitter: &mut HartEmitter,
                      rng: &mut SplitMix64|
     -> Result<(), FragmentValidationError> {
        let mut operations = super::reg::AluOperationCycle::new(context, rng)?;
        for _ in 0..consumer_budget {
            let operation = operations.next(rng);
            // Tying rd to the producer register makes every operation consume the
            // preceding version directly, including catalog forms with a tied or
            // implicit destination. The next operation then consumes this write.
            super::reg::emit_operation(emitter, rng, &operation, source, source, source, false)?;
        }
        Ok(())
    };
    if let Some(span_id) = span_id {
        emitter.with_scene_span_named(span_id, |emitter| emit_chain(emitter, &mut rng))?;
    } else {
        emit_chain(emitter, &mut rng)?;
    }
    Ok(())
}

/// S16 V16 reuses the existing result consumers but gives their emitted
/// instruction boundaries stable evidence spans, so replay can bind the first
/// operation to the exact CAS/readback result versions.
fn consume_cas_result_with_alu_spanned(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    source: u8,
    stream: u64,
    span_id: &'static str,
    step_span_prefix: &'static str,
) -> Result<(), FragmentValidationError> {
    if !context.randomization_enabled()
        || !super::reg::has_positive_weight_operation_for_slot(
            context,
            super::reg::AluSlotContract::LeftInput,
        )
    {
        return Ok(());
    }

    let hart = emitter.hart;
    let salt = RNG_SLOT_STABLE_UPDATE_RESULT_CONSUMER ^ stream;
    let mut rng = context.rng_for_slot_compatible(hart, salt, 0, salt ^ u64::from(hart));
    emitter.with_scene_span_rng(span_id, &mut rng, |emitter, rng| {
        let mut operations = super::reg::AluOperationCycle::new(context, rng)?;
        for step in 0..context.spec.body_length {
            let operation = operations.next(rng);
            let step_span = format!("{step_span_prefix}{step}");
            emitter.with_scene_span_named(step_span, |emitter| {
                super::reg::emit_operation(
                    emitter,
                    rng,
                    &operation,
                    source,
                    source,
                    source,
                    false,
                )
            })?;
        }
        Ok(())
    })
}

/// Supported orderings for the AMOOR target used by S07's optional random
/// producer chain. Returning no forms keeps the historical identity update.
fn known_image_amoor_orderings(context: &FragmentBuildContext<'_>, width: u8) -> Vec<&'static str> {
    let suffix = match (width, context.request.xlen) {
        (1, _) => "b",
        (2, _) => "h",
        (4, _) => "w",
        (8, XLen::X64) => "d",
        _ => return Vec::new(),
    };
    ["", ".aq", ".rl", ".aqrl"]
        .into_iter()
        .filter(|ordering| {
            context
                .request
                .supports_instruction(&format!("amoor.{suffix}{ordering}"))
        })
        .collect()
}

fn has_positive_request_alu(context: &FragmentBuildContext<'_>, mnemonic: &str) -> bool {
    context
        .request
        .alu_ops
        .iter()
        .any(|candidate| candidate == mnemonic)
        && context.request.supports_instruction(mnemonic)
        && context
            .spec
            .opcode_weights
            .get(mnemonic)
            .copied()
            .unwrap_or(1.0)
            > 0.0
}

/// A BODY random result may feed an AMOOR only when the request supplies every
/// part of the construction and the exact low bit of K is in the initialized
/// image. `nonzero_constant` establishes that bit; masking the random result
/// to it yields a statically known 0/1 operand, so normal invariant-write
/// certification can independently prove AMOOR leaves K unchanged.
fn known_image_random_flow_available(context: &FragmentBuildContext<'_>, width: u8) -> bool {
    context.randomization_enabled()
        && context.spec.rng_scheme.uses_isolated_v7_behavior()
        && width <= context.word_width()
        && has_positive_request_alu(context, "andi")
        && has_positive_request_alu(context, "addi")
        && !known_image_amoor_orderings(context, width).is_empty()
}

/// Emit one producer -> stable AMO target -> consumer chain for S07.
///
/// The producer's randomized immediate is applied to a deterministic input,
/// then `andi ..., 1` makes the AMO operand an exactly known 0 or 1. S07's K
/// is odd, so `AMOOR(K, operand)` writes K for either value. The immediate
/// consumer observes the AMO's old-value result. Every ordinary GPR write
/// remains in the existing comparable event stream.
fn known_image_random_flow(
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
    offset: u64,
    width: u8,
    orderings: &[&str],
) -> Result<(), FragmentValidationError> {
    let registers = emitter.registers;
    let ordering = orderings[rng.index(orderings.len())];

    // Start from a reproducible random input. The producer's ordinary GPR
    // result stays live through the mask and into the shared target operand.
    emitter
        .li(registers.value, rng.constant(), None)
        .map_err(emit_error)?;
    super::reg::emit_operation(
        emitter,
        rng,
        "addi",
        registers.value,
        registers.value,
        registers.value,
        false,
    )?;
    emitter
        .alu_imm("andi", registers.accumulator, registers.value, 1)
        .map_err(emit_error)?;
    emitter.data_address_at(offset).map_err(emit_error)?;
    emitter
        .amo(
            registers.result,
            registers.accumulator,
            "or",
            width,
            ordering,
            offset,
            true,
        )
        .map_err(emit_error)?;
    // The request gate requires `addi`, giving the AMO result an ordinary,
    // directly following consumer without changing the shared image.
    super::reg::emit_operation(
        emitter,
        rng,
        "addi",
        registers.accumulator,
        registers.result,
        registers.value,
        false,
    )?;
    Ok(())
}

/// One identity AMO of `offset` at `width`.
fn identity_update(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
    offset: u64,
    width: u8,
    identities: &[IdentityAmo],
) -> Result<(), FragmentValidationError> {
    let registers = emitter.registers;
    let identity = identities[rng.index(identities.len())];
    // aq/rl bits change ordering strength, not the AMO's byte/result
    // function. Vary them only in randomized BODY mode, and derive the exact
    // forms from the request so a narrower profile never receives an
    // unrequested encoding. A zero budget keeps the original plain AMO form.
    let suffix = match (width, context.request.xlen) {
        (1, _) => "b",
        (2, _) => "h",
        (4, _) => "w",
        (8, XLen::X64) => "d",
        _ => {
            return Err(FragmentValidationError::CapabilityUnavailable(format!(
                "no AMO suffix for {width}-byte update under {:?}",
                context.request.xlen
            )));
        }
    };
    let ordering = if context.randomization_enabled() {
        let admitted: Vec<&str> = ["", ".aq", ".rl", ".aqrl"]
            .into_iter()
            .filter(|ordering| {
                context.request.supports_instruction(&format!(
                    "amo{}.{}{}",
                    identity.operation, suffix, ordering
                ))
            })
            .collect();
        if admitted.is_empty() {
            return Err(FragmentValidationError::CapabilityUnavailable(format!(
                "no request-supported ordering form for amo{}.{}",
                identity.operation, suffix
            )));
        }
        *rng.pick(&admitted)
    } else {
        ""
    };
    emitter.data_address_at(offset).map_err(emit_error)?;
    emitter
        .li(registers.value, identity.operand, None)
        .map_err(emit_error)?;
    // `amo` records both the read and the write, and the write is the
    // image-preserving half, so it is marked invariant by the emitter itself.
    emitter
        .amo(
            registers.result,
            registers.value,
            identity.operation,
            width,
            ordering,
            offset,
            true,
        )
        .map_err(emit_error)
}

/// Emit a selected, already request-validated identity AMO form. This path is
/// used by the V5 opcode cycle; the legacy random-selection path above stays
/// intact for replay compatibility.
fn emit_identity_update_form(
    emitter: &mut HartEmitter,
    offset: u64,
    width: u8,
    identity: IdentityAmo,
    ordering: &str,
) -> Result<(), FragmentValidationError> {
    let registers = emitter.registers;
    emitter.data_address_at(offset).map_err(emit_error)?;
    emitter
        .li(registers.value, identity.operand, None)
        .map_err(emit_error)?;
    emitter
        .amo(
            registers.result,
            registers.value,
            identity.operation,
            width,
            ordering,
            offset,
            true,
        )
        .map_err(emit_error)
}

/// Identity AMOs and same-value stores across several spaced slots.
///
/// Hart 0 initializes the whole span before READY; the body then only rewrites
/// bytes with the values it already holds. Without an atomic memory domain
/// there is no identity AMO, so the whole body is same-value echoes, which keep
/// the image too.
fn invariant_shared_update(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    let body_length = context.core_body_iterations();
    let width = context.amo_width_bytes();
    let word = context.word_width();
    let rw_base = context.shared_rw_base;
    let span = shared_span(context, MAX_SPAN);
    if span < u64::from(width) {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the invariant-update window cannot fit an admitted access width".into(),
        ));
    }
    let stride = u64::from(context.stride_bytes)
        .max(u64::from(width))
        .next_multiple_of(u64::from(width));
    let slots = (span - u64::from(width)) / stride + 1;
    let identities = identity_operations(width);
    let use_atomics = context.has_atomics();
    // Only V5-and-later randomization modes use a shuffled coverage cycle.
    // Older persisted schemes, and every randomization-off descriptor, retain
    // the historical random choice and AMO/echo cadence byte-for-byte.
    let randomized_v5_or_later =
        context.spec.rng_scheme.uses_isolated_v5_behavior() && context.randomization_enabled();
    // One instance-wide constant, so the image is the same on both harts and a
    // fresh seed reproduces it.
    let fill = context
        .rng_for_shared_slot_compatible(0x5354_4142_4c49_4e49, 0, 0x5354_4142_4c49_4e49)
        .constant();

    let mut emitters = Vec::with_capacity(hart_count as usize);
    let mut stable = ByteSet::new();
    stable.insert(ByteRange::new(rw_base, span));

    for hart in 0..hart_count {
        let mut emitter = emitter_for(hart, context);
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x5354_4142_4c45,
            0,
            0x5354_4142_4c45 ^ u64::from(hart),
        );
        let mut v5_amo_cycle = if randomized_v5_or_later && use_atomics {
            let cycle = IdentityAmoCycle::new(context, width, &mut rng);
            (!cycle.is_empty()).then_some(cycle)
        } else {
            None
        };
        // INIT: hart 0 owns the whole span; the peer writes nothing.
        if hart == 0 {
            init_span_at(&mut emitter, rw_base, span, word, fill)?;
        }
        super::ready(&mut emitter, context)?;

        // The two harts start on different slots so their concurrent updates
        // overlap without either hart's write changing any byte.
        let start_slot = u64::from(hart) % slots;
        for step in 0..body_length {
            let slot = (start_slot + step as u64) % slots;
            let offset = rw_base + slot * stride;
            if randomized_v5_or_later {
                if let Some(cycle) = v5_amo_cycle.as_mut() {
                    let (identity, ordering) = cycle.next();
                    emit_identity_update_form(&mut emitter, offset, width, identity, ordering)?;
                } else {
                    echo_update(&mut emitter, offset, width)?;
                }
            } else if use_atomics && step % 2 == 0 {
                identity_update(context, &mut emitter, &mut rng, offset, width, &identities)?;
            } else {
                echo_update(&mut emitter, offset, width)?;
            }
        }
        let result = emitter.registers.result;
        consume_result_with_alu(
            context,
            &mut emitter,
            result,
            0,
            Some(B3_STABLE_UPDATE_RESULT_CONSUMER_SPAN_ID),
        )?;
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), stable)
}

/// Several access widths that all rewrite bytes with the values already there.
///
/// Hart 0 initializes the window and then echoes a word; hart 1 echoes a
/// halfword two bytes in. Each write covers a sub-range whose new bytes equal
/// the old ones, and an identity AMO is added when the configuration admits
/// one. The image is unchanged even though the two harts use different widths
/// on overlapping bytes.
fn mixed_width_mirror(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    if hart_count != 2 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the mixed-width mirror is defined for exactly two harts".into(),
        ));
    }
    let word = context.word_width();
    let rw_base = context.shared_rw_base;
    let span = shared_span(context, u64::from(word));
    if span < u64::from(word) {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "the mixed-width mirror needs a {word}-byte shared window"
        )));
    }
    let use_atomics = context.has_atomics();
    let amo_width = context.amo_width_bytes();
    let emit_atomic = use_atomics && u64::from(amo_width) <= span;
    let fill = context
        .rng_for_shared_slot_compatible(0x4d49_5857_4944_5448, 0, 0x4d49_5857_4944_5448)
        .constant();
    let identities = known_preserving_operations(amo_width, fill);

    let mut emitters = Vec::with_capacity(2);
    for hart in 0..hart_count {
        let mut emitter = emitter_for(hart, context);
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x4d49_5857_0000,
            0,
            0x4d49_5857_0000 ^ u64::from(hart),
        );
        if hart == 0 {
            init_span_at(&mut emitter, rw_base, span, word, fill)?;
        }
        super::ready(&mut emitter, context)?;
        let (store_width, store_offset) = if hart == 0 {
            (4u8, rw_base)
        } else {
            (2u8, rw_base + 2)
        };
        // Materialize the address of the sub-range the echo actually touches,
        // so the recorded access is the instruction's real effective address.
        for _ in 0..context.core_body_iterations() {
            echo_update(&mut emitter, store_offset, store_width)?;
            if emit_atomic {
                identity_update(
                    context,
                    &mut emitter,
                    &mut rng,
                    rw_base,
                    amo_width,
                    &identities,
                )?;
            }
        }
        // Read the whole window back so the resulting image is compared.
        let registers = emitter.registers;
        emitter.data_address_at(rw_base).map_err(emit_error)?;
        emitter
            .load(registers.result, word, false, rw_base, false)
            .map_err(emit_error)?;
        consume_result_with_alu(
            context,
            &mut emitter,
            registers.result,
            0,
            Some(B3_STABLE_UPDATE_RESULT_CONSUMER_SPAN_ID),
        )?;
        emitters.push(emitter);
    }
    let mut stable = ByteSet::new();
    stable.insert(ByteRange::new(rw_base, span));
    finish_fragment(context, variant, emitters, Vec::new(), stable)
}

/// Each hart loads a slot and writes the loaded value back, over many slots.
///
/// The echo makes the write value a function of the pre-state rather than a
/// generator constant, so whatever hart 0 initialized is what gets written
/// back, on both harts.
fn same_value_echo(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    let body_length = context.core_body_iterations();
    let width = context.spec.access_widths[0].max(1);
    let word = context.word_width();
    let rw_base = context.shared_rw_base;
    let span = shared_span(context, MAX_SPAN);
    if span < u64::from(width) {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the same-value echo window cannot fit an admitted access width".into(),
        ));
    }
    let stride = u64::from(context.stride_bytes)
        .max(u64::from(width))
        .next_multiple_of(u64::from(width));
    let slots = (span - u64::from(width)) / stride + 1;
    let fill = context
        .rng_for_shared_slot_compatible(0x4543_484f_5f53_5041, 0, 0x4543_484f_5f53_5041)
        .constant();
    let mut emitters = Vec::with_capacity(hart_count as usize);
    for hart in 0..hart_count {
        let mut emitter = emitter_for(hart, context);
        if hart == 0 {
            init_span_at(&mut emitter, rw_base, span, word, fill)?;
        }
        super::ready(&mut emitter, context)?;
        let start_slot = u64::from(hart) % slots;
        for step in 0..body_length {
            let slot = (start_slot + step as u64) % slots;
            let offset = rw_base + slot * stride;
            echo_update(&mut emitter, offset, width)?;
        }
        let result = emitter.registers.result;
        consume_result_with_alu(
            context,
            &mut emitter,
            result,
            0,
            Some(B3_STABLE_UPDATE_RESULT_CONSUMER_SPAN_ID),
        )?;
        emitters.push(emitter);
    }
    let mut stable = ByteSet::new();
    stable.insert(ByteRange::new(rw_base, span));
    finish_fragment(context, variant, emitters, Vec::new(), stable)
}

/// Hart 0 initializes a nonzero known word before READY; the body then performs
/// only genuinely image-preserving updates.
///
/// This is the manual's B3. The initialization is hart 0's INIT work and the
/// READY rendezvous orders the peer's body after it. From then on every write
/// either hart performs is an identity AMO or a same-value echo, so the image
/// hart 0 established is what both harts and any later fragment observe.
fn runtime_init_invariant(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    if hart_count != 2 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the runtime-init invariant shape is defined for exactly two harts".to_string(),
        ));
    }
    let word = context.word_width();
    let rw_base = context.shared_rw_base;
    let span = shared_span(context, u64::from(word));
    if span < u64::from(word) {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the runtime-init invariant shape needs one shared word".to_string(),
        ));
    }
    let amo_width = context.amo_width_bytes().min(word);
    let use_atomics = context.has_atomics();
    // Instance-only randomness: the constant does not depend on which hart
    // writes it, so the image is the same on every conforming run.
    let mut constants =
        context.rng_for_shared_slot_compatible(0x5254_494e_4954_0000, 0, 0x5254_494e_4954_0000);
    let known = nonzero_constant(&mut constants, word);
    let identities = known_preserving_operations(amo_width, known);

    let mut emitters = Vec::with_capacity(2);
    for hart in 0..hart_count {
        let mut emitter = emitter_for(hart, context);
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x5254_494e_4954,
            0,
            0x5254_494e_4954 ^ u64::from(hart),
        );
        if hart == 0 {
            // INIT: the known nonzero word, before the READY rendezvous.
            init_span_at(&mut emitter, rw_base, span, word, known)?;
        }
        super::ready(&mut emitter, context)?;
        // BODY: only genuinely image-preserving updates.
        for step in 0..context.core_body_iterations() {
            if use_atomics && step % 2 == 0 {
                identity_update(
                    context,
                    &mut emitter,
                    &mut rng,
                    rw_base,
                    amo_width,
                    &identities,
                )?;
            } else {
                echo_update(&mut emitter, rw_base, amo_width)?;
            }
        }
        // Preserve a direct producer->consumer edge from the final update
        // result. The later image readback is a separate observation and
        // would otherwise overwrite the AMO/echo result before its consumer.
        let update_result = emitter.registers.result;
        consume_result_with_alu(
            context,
            &mut emitter,
            update_result,
            0,
            Some(B3_RUNTIME_INIT_RESULT_CONSUMER_SPAN_ID),
        )?;
        let result = emitter.registers.accumulator;
        emitter
            .load_at(result, word, false, rw_base)
            .map_err(emit_error)?;
        emitters.push(emitter);
    }

    let mut stable = ByteSet::new();
    stable.insert(ByteRange::new(rw_base, span));
    finish_fragment(context, variant, emitters, Vec::new(), stable)
}

/// A known byte image re-read and re-written at several widths and signs.
///
/// This is the manual's S07. Hart 0 writes a known image before READY; the body
/// then loads a sub-range at an admitted scalar width, signed or unsigned,
/// and stores the loaded register back at the *same* width. The
/// stored bytes are the loaded bytes, so the image is preserved, while the
/// loaded register differs between the signed and unsigned forms — that
/// difference is the sign extension the comparison observes. Admitted AMO
/// widths rotate independently across the harts and keep the same bytes,
/// including the architecturally sign-extended old value of a .w operation.
fn known_image_mirror(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    let body_length = context.core_body_iterations();
    let word = context.word_width();
    let rw_base = context.shared_rw_base;
    let span = shared_span(context, u64::from(word));
    if span < u64::from(word) {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the known-image mirror needs one shared word".to_string(),
        ));
    }
    // Instance-only randomness: the image does not depend on the hart.
    let mut constants =
        context.rng_for_shared_slot_compatible(0x4b49_4d47_0000_0000, 0, 0x4b49_4d47_0000_0000);
    let known = nonzero_constant(&mut constants, word);
    let widths = context.spec.access_widths.clone();
    let atomic_widths = &context.request.amo_width_bytes_domain;
    let mut emitters = Vec::with_capacity(hart_count as usize);
    let mut stable = ByteSet::new();
    stable.insert(ByteRange::new(rw_base, span));
    for hart in 0..hart_count {
        let mut emitter = emitter_for(hart, context);
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x4b49_4d47_414d_4f00,
            0,
            0x4b49_4d47_414d_4f00 ^ u64::from(hart),
        );
        let flow_salt = 0x4b49_4d47_524e_4400;
        let mut random_flow_rng = (context.randomization_enabled()
            && context.spec.rng_scheme.uses_isolated_v7_behavior()
            && has_positive_request_alu(context, "andi")
            && has_positive_request_alu(context, "addi"))
        .then(|| context.rng_for_slot_compatible(hart, flow_salt, 0, flow_salt ^ u64::from(hart)));
        let mut random_flow_emitted = false;
        let track_known_image_iterations = variant == "known-image-mirror"
            && context.randomization_enabled()
            && context.spec.rng_scheme.uses_isolated_v7_behavior()
            && body_length > 0;
        if hart == 0 {
            // INIT: the known byte image, before the READY rendezvous. The peer
            // writes nothing and reads only after the rendezvous.
            init_span_at(&mut emitter, rw_base, span, word, known)?;
        }
        super::ready(&mut emitter, context)?;
        let registers = emitter.registers;
        for step in 0..body_length {
            let iteration_start =
                track_known_image_iterations.then(|| emitter.traceable_count());
            let width = widths[step % widths.len()];
            // A sub-range aligned to the access width inside the word, so a
            // store-back covers exactly the bytes the load read.
            let sub_slots = u64::from(word) / u64::from(width);
            let sub = (step as u64 / widths.len() as u64) % sub_slots;
            let offset = rw_base + sub * u64::from(width);
            let signed = step % 2 == 0;
            emitter.data_address_at(offset).map_err(emit_error)?;
            emitter
                .load(registers.result, width, signed, offset, false)
                .map_err(emit_error)?;
            emitter
                .store(registers.result, width, offset)
                .map_err(emit_error)?;
            emitter.mark_last_access_invariant();
            if !atomic_widths.is_empty() {
                // Select independently on the two harts so admitted .w/.d
                // operations can overlap in one image. Their complete old
                // values remain ordinary outputs, including .w sign extension.
                let atomic_width = atomic_widths[(step + hart as usize) % atomic_widths.len()];
                let orderings = known_image_amoor_orderings(context, atomic_width);
                if !random_flow_emitted
                    && random_flow_rng.is_some()
                    && known_image_random_flow_available(context, atomic_width)
                {
                    emitter.with_scene_span(S07_KNOWN_IMAGE_RANDOM_FLOW_SPAN_ID, |emitter| {
                        known_image_random_flow(
                            emitter,
                            random_flow_rng.as_mut().expect("checked above"),
                            rw_base,
                            atomic_width,
                            &orderings,
                        )
                    })?;
                    random_flow_emitted = true;
                } else {
                    let operations = known_preserving_operations(atomic_width, known);
                    identity_update(
                        context,
                        &mut emitter,
                        &mut rng,
                        rw_base,
                        atomic_width,
                        &operations,
                    )?;
                }
            }
            if let Some(first_ordinal) = iteration_start {
                emitter
                    .record_scene_span_from(
                        format!("{S07_KNOWN_IMAGE_ITERATION_SPAN_PREFIX}h{hart}-i{step}"),
                        first_ordinal,
                    )
                    .map_err(emit_error)?;
            }
        }
        emitter
            .load_at(registers.accumulator, word, false, rw_base)
            .map_err(emit_error)?;
        consume_result_with_alu(
            context,
            &mut emitter,
            registers.accumulator,
            0,
            Some(S07_KNOWN_IMAGE_RESULT_CONSUMER_SPAN_ID),
        )?;
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), stable)
}

/// A guaranteed-success compare-and-swap whose compare value and replacement
/// are both prepared by the fragment.
///
/// This is the manual's S16. Hart 0 initializes the location to a known nonzero
/// `K` before READY; the body prepares the compare input `K` and the
/// replacement `K`, so the swap always succeeds and writes back the bytes it
/// read: the image is preserved and the swap's old-value output is a real
/// comparable observation. A run that did not declare `atomic_cas`, or whose
/// declared CAS width is not one the instruction set supports at this XLEN,
/// must not use this shape, so the builder fails closed rather than emitting a
/// CAS whose success is unchecked.
fn guaranteed_cas(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    let body_length = context.core_body_iterations();
    let capabilities = context.request.capabilities;
    if !capabilities.atomic_cas {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the guaranteed-success compare-and-swap needs the atomic_cas capability".to_string(),
        ));
    }
    let width = capabilities.cas_width_bytes;
    let supported = width == 4 || (width == 8 && context.request.xlen == XLen::X64);
    if !supported {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "the guaranteed-success compare-and-swap has no supported width {width} at this XLEN"
        )));
    }
    let rw_base = context.shared_rw_base;
    let span = shared_span(context, u64::from(width));
    if span < u64::from(width) {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the guaranteed-success compare-and-swap needs one shared word".to_string(),
        ));
    }
    // Instance-only randomness: both harts prepare the same `K`.
    let mut constants =
        context.rng_for_shared_slot_compatible(0x4341_5300_0000_0000, 0, 0x4341_5300_0000_0000);
    let randomized_target_producer = context.randomization_enabled()
        && context.spec.body_length > 0
        && context.spec.rng_scheme.uses_isolated_v16_behavior()
        && context.request.supports_instruction("xor")
        && context.request.supports_instruction("ori")
        && context.request.supports_instruction("addi")
        && super::reg::has_positive_weight_operation_for_slot(
            context,
            super::reg::AluSlotContract::LeftInput,
        );
    // `ori` accepts this positive signed-12-bit immediate, so the randomized
    // recurrence can fold any computed value to the exact INIT image K.
    let known = if randomized_target_producer {
        constants.range(1, 2047)
    } else {
        nonzero_constant(&mut constants, width)
    };
    let mut emitters = Vec::with_capacity(hart_count as usize);
    let mut stable = ByteSet::new();
    stable.insert(ByteRange::new(rw_base, span));
    for hart in 0..hart_count {
        let mut emitter = emitter_for(hart, context);
        let registers = emitter.registers;
        if hart == 0 {
            // INIT: the known value the swap will compare against.
            init_span_at(&mut emitter, rw_base, span, width, known)?;
        }
        super::ready(&mut emitter, context)?;

        // Keep S16's CAS protocol as a fixed, protected window while adding a
        // request-bounded GPR-only ALU slot immediately before it. The slot
        // uses only value/accumulator. CAS preparation redefines value and
        // result before each attempt, and the following readback overwrites
        // accumulator, so the slot cannot change the known compare/replacement
        // values or the shared byte image. Disabled randomization and a sampled
        // zero budget retain the original fixed instruction stream exactly.
        if context.randomization_enabled()
            && context.spec.body_length > 0
            && super::reg::has_positive_weight_operation_for_slot(
                context,
                super::reg::AluSlotContract::LeftInput,
            )
        {
            if randomized_target_producer {
                let salt = RNG_SLOT_GUARANTEED_CAS_PAYLOAD_PRODUCER;
                let mut rng = context.rng_for_slot_compatible(
                    hart,
                    salt,
                    0,
                    salt ^ u64::from(hart),
                );
                emitter.with_scene_span_rng(
                    S16_CAS_PAYLOAD_PRODUCER_SPAN_ID,
                    &mut rng,
                    |emitter, rng| {
                        let mut operations = super::reg::AluOperationCycle::new(context, rng)?;
                        emitter.li(registers.value, rng.constant(), None).map_err(emit_error)?;
                        emitter
                            .li(registers.accumulator, rng.constant(), None)
                            .map_err(emit_error)?;
                        for step in 0..context.spec.body_length {
                            let operation = operations.next(rng);
                            let step_span = format!(
                                "{S16_CAS_PAYLOAD_PRODUCER_STEP_SPAN_PREFIX}{step}"
                            );
                            emitter.with_scene_span_named(step_span, |emitter| {
                                super::reg::emit_operation_in_slot(
                                    emitter,
                                    rng,
                                    &operation,
                                    registers.accumulator,
                                    registers.accumulator,
                                    registers.value,
                                    super::reg::AluSlotContract::LeftInput,
                                )
                            })?;
                        }
                        emitter
                            .alu(
                                "xor",
                                registers.result,
                                registers.accumulator,
                                registers.accumulator,
                            )
                            .map_err(emit_error)?;
                        emitter
                            .alu_imm("ori", registers.result, registers.result, known as i64)
                            .map_err(emit_error)?;
                        emitter
                            .alu_imm("addi", registers.value, registers.result, 0)
                            .map_err(emit_error)
                    },
                )?;
            } else {
                // Preserve the pre-V16 independent work stream for older
                // descriptors and for requests that cannot express the exact
                // positive-K fold required by the guaranteed CAS contract.
                let salt = 0x4341_535f_414c_5500;
                let mut rng =
                    context.rng_for_slot_compatible(hart, salt, 0, salt ^ u64::from(hart));
                let mut operations = super::reg::AluOperationCycle::new(context, &mut rng)?;
                emitter
                    .li(registers.value, rng.constant(), None)
                    .map_err(emit_error)?;
                emitter
                    .li(registers.accumulator, rng.constant(), None)
                    .map_err(emit_error)?;
                for _ in 0..context.spec.body_length {
                    let operation = operations.next(&mut rng);
                    super::reg::emit_operation(
                        &mut emitter,
                        &mut rng,
                        &operation,
                        registers.accumulator,
                        registers.accumulator,
                        registers.value,
                        false,
                    )?;
                }
            }
        }

        for attempt in 0..body_length {
            // The compare input and the replacement are both prepared before
            // the swap; the swap's result register is the compare input, so it
            // must hold `known` again before every attempt.
            if !randomized_target_producer || attempt > 0 {
                emitter
                    .li(registers.result, known, None)
                    .map_err(emit_error)?;
                emitter
                    .li(registers.value, known, None)
                    .map_err(emit_error)?;
            }
            emitter
                .amo_compare_swap(registers.result, registers.value, width, rw_base)
                .map_err(emit_error)?;
            // Read the location back so the swap's effect on the image is an
            // ordinary comparable observation.
            emitter.data_address_at(rw_base).map_err(emit_error)?;
            emitter
                .load(registers.accumulator, width, false, rw_base, false)
                .map_err(emit_error)?;
        }
        if randomized_target_producer {
            consume_cas_result_with_alu_spanned(
                context,
                &mut emitter,
                registers.result,
                0,
                S16_CAS_RESULT_CONSUMER_SPAN_ID,
                S16_CAS_RESULT_CONSUMER_STEP_SPAN_PREFIX,
            )?;
            consume_cas_result_with_alu_spanned(
                context,
                &mut emitter,
                registers.accumulator,
                1,
                S16_CAS_READBACK_CONSUMER_SPAN_ID,
                S16_CAS_READBACK_CONSUMER_STEP_SPAN_PREFIX,
            )?;
        } else {
            consume_result_with_alu(context, &mut emitter, registers.result, 0, None)?;
            consume_result_with_alu(context, &mut emitter, registers.accumulator, 1, None)?;
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), stable)
}

/// Only hart 0 initializes the shared image. These are ordinary mutable INIT
/// writes; the invariant-content requirement applies after READY, in BODY.
fn init_span_at(
    emitter: &mut HartEmitter,
    base: u64,
    span: u64,
    word: u8,
    value: u64,
) -> Result<(), FragmentValidationError> {
    let registers = emitter.registers;
    let mut cursor = 0u64;
    while cursor < span {
        let offset = base + cursor;
        let width = [8u8, 4, 2, 1]
            .into_iter()
            .find(|width| {
                *width <= word
                    && u64::from(*width) <= span - cursor
                    && offset % u64::from(*width) == 0
            })
            .expect("a one-byte initializer always fits");
        // Preserve the repeated word image even when a custom allocation ends
        // in a partial word; each smaller tail store receives its own bytes.
        let shift = (cursor % u64::from(word)) * 8;
        emitter
            .li(registers.value, value >> shift, None)
            .map_err(emit_error)?;
        emitter.data_address_at(offset).map_err(emit_error)?;
        emitter
            .store(registers.value, width, offset)
            .map_err(emit_error)?;
        cursor += u64::from(width);
    }
    Ok(())
}
