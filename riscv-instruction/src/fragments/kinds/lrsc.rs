//! `LRSC_RETRY`: the bounded Zalrsc constrained loop over owner-private bytes.
//!
//! Both harts own a naturally aligned four-byte word in their own private
//! window. INIT stores a known old value there and prepares the new value the
//! body will install; the body then runs the constrained loop
//!
//! ```text
//! retry:
//!   lr.w  TEMP-old,    (base)
//!   sc.w  TEMP-status, value, (base)
//!   bnez  TEMP-status, retry
//! ```
//!
//! and afterwards copies the reserved old value into an ordinary result
//! register and reads the word back.
//!
//! The window holds exactly three instructions, so no counter, spill, fence or
//! other memory access of this fragment can fall between the reservation and
//! its store conditional. Exactly one SC succeeds: every earlier attempt
//! reports a nonzero status and writes no memory, the final attempt reports
//! zero and writes the prepared new value. The old value the loop eventually
//! reserves is therefore the same under every legal scheduling, and the final
//! byte image is the prepared new value.
//!
//! The generator does not claim the first attempt succeeds, and it never
//! predicts a status. The only assumption is the declared platform contract
//! (`admits_lrsc`: eventuality plus a bounded retry), which makes a future
//! success certain rather than immediate.
//!
//! W is admitted on RV32 and RV64; D is additionally admitted on RV64 when
//! the request's explicit LR/SC width domain and ISA extensions support it.
//! The same constrained retry adapter covers either complete architectural
//! write footprint, and the runtime manifest records the selected width.

use super::{FragmentBuildContext, VariantShape, emit_error, emitter_for, finish_fragment};
use crate::fragments::effect::PairFragment;
use crate::fragments::emitter::{S15_LRSC_AUX_CONSUMER_SPAN_ID, S15_LRSC_AUX_PRELUDE_SPAN_ID};
use crate::fragments::resource::ByteSet;
use crate::fragments::spec::FragmentCapabilities;
use crate::fragments::validate::FragmentValidationError;

const RNG_SLOT_LRSC_ALU_PRELUDE: u64 = 0x4c52_5343_414c_5500;
const RNG_SLOT_LRSC_WIDTH: u64 = 0x4c52_5343_5749_4454;
const RNG_SLOT_LRSC_ALU_CONSUMER: u64 = 0x4c52_5343_434f_4e53;

pub(super) const VARIANTS: &[VariantShape] = &[VariantShape {
    name: "lr-sc-retry",
    requires: FragmentCapabilities {
        lrsc: true,
        ..FragmentCapabilities::none()
    },
    shared_bytes: 8,
    control_words: 0,
    internal_join: false,
}];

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
    build_lr_sc_retry(context, variant.name)
}

/// Choose an explicitly declared LR/SC width supported by the ISA and by the
/// request's ordinary load/store width domain. The capsule initializes and
/// verifies each reservation word with ordinary accesses of this same width.
/// Keep W when available and randomization is off; randomized instances can
/// exercise every width that fits both domains and the private regions.
fn retry_width(context: &FragmentBuildContext<'_>) -> Result<u8, FragmentValidationError> {
    let domain = super::admitted_lrsc_widths(context.request)
        .into_iter()
        .filter(|width| {
            let bytes = u64::from(*width);
            context.private_bases.iter().all(|base| {
                context.private_size >= bytes
                    && base % bytes == 0
                    && base
                        .checked_add(bytes)
                        .is_some_and(|end| end <= context.control_base)
            })
        })
        .collect::<Vec<_>>();
    if domain.is_empty() {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "the constrained retry shape needs a request-supported W or D LR/SC width, found {:?}",
            context.request.lrsc_width_bytes_domain
        )));
    }
    if !context.randomization_enabled() {
        return Ok(domain
            .iter()
            .copied()
            .find(|width| *width == 4)
            .unwrap_or(domain[0]));
    }
    let mut rng = context.rng_for_slot_compatible(0, RNG_SLOT_LRSC_WIDTH, 0, RNG_SLOT_LRSC_WIDTH);
    Ok(domain[rng.index(domain.len())])
}

/// The private, naturally aligned word this hart reserves and conditionally
/// updates.
///
/// The target must sit below the one-shot control pool and inside the hart's
/// own window, so the bnez's control word and the reservation can never share a
/// cache block or a layout line.
fn retry_target_span(
    context: &FragmentBuildContext<'_>,
    hart: u32,
    width: u8,
) -> Result<u64, FragmentValidationError> {
    let base = *context.private_bases.get(hart as usize).ok_or_else(|| {
        FragmentValidationError::CapabilityUnavailable("missing private base".into())
    })?;
    if u64::from(width) > context.private_size
        || base % u64::from(width) != 0
        || base
            .checked_add(u64::from(width))
            .is_none_or(|end| end > context.control_base)
    {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "the constrained retry needs a naturally aligned {width}-byte word inside hart {hart}'s private window below the control pool, found base {base} size {}",
            context.private_size
        )));
    }
    Ok(base)
}

fn build_lr_sc_retry(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    if !context.request.capabilities.lrsc {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the constrained retry shape needs the lrsc capability".to_string(),
        ));
    }
    if !context.request.execution_profile.admits_lrsc() {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the constrained retry shape needs a common provider profile with explicit bounded LR/SC success, eventuality, retry-trace identity and per-byte observation"
                .to_string(),
        ));
    }
    let guaranteed_success_attempt_bound = context
        .request
        .execution_profile
        .lrsc_success_attempt_bound()
        .ok_or_else(|| {
            FragmentValidationError::CapabilityUnavailable(
                "S15 needs an explicit common-provider guarantee for the maximum successful LR/SC attempt count".into(),
            )
        })?;
    let width = retry_width(context)?;
    let hart_count = context.hart_count();
    // At least one bounded LR/SC unit is the fixed shape's defining test;
    // positive budgets add independent units after that core relation.
    let body_length = context.spec.body_length.max(1);
    let mut emitters = Vec::with_capacity(hart_count as usize);
    for hart in 0..hart_count {
        let base = retry_target_span(context, hart, width)?;
        // Instance- and hart-local constants: the old value every hart reserves
        // and the new value a successful SC installs.
        let old_value = 0x10 + u64::from(hart) * 0x10;
        let new_value = 0x11 + u64::from(hart) * 0x10;
        let mut emitter = emitter_for(hart, context);
        let registers = emitter.registers;
        // INIT: the known old word in this hart's own window, before the READY
        // rendezvous, and the new value the SC will read from an ordinary
        // register. Nothing in the body writes that register again.
        emitter.data_address_at(base).map_err(emit_error)?;
        emitter
            .li(registers.value, old_value, None)
            .map_err(emit_error)?;
        emitter
            .store(registers.value, width, base)
            .map_err(emit_error)?;
        emitter
            .li(registers.value, new_value, None)
            .map_err(emit_error)?;
        super::ready(&mut emitter, context)?;

        // Keep optional ALU diversity outside the constrained reservation
        // window. The two scratch ordinary roles are deliberately used here:
        // the address and value roles remain live for the LR/SC units below.
        // The fixed/off path emits nothing extra and preserves the established
        // LR/SC-only body.
        let auxiliary_budget = if context.spec.rng_scheme.uses_isolated_v28_behavior() {
            context.spec.lrsc_auxiliary_body_budget
        } else {
            context.spec.body_length
        };
        let auxiliary_work_enabled = if context.spec.rng_scheme.uses_isolated_v28_behavior() {
            context.request.randomization == super::super::spec::FragmentRandomization::On
                && context.request.body_length_range.max > 0
                && auxiliary_budget > 0
        } else {
            context.randomization_enabled() && context.spec.body_length > 0
        };
        if auxiliary_work_enabled {
            if context.spec.rng_scheme.uses_isolated_v28_behavior() {
                emitter.with_scene_span(S15_LRSC_AUX_PRELUDE_SPAN_ID, |emitter| {
                    ordinary_alu_prelude(emitter, context, auxiliary_budget)
                })?;
            } else {
                ordinary_alu_prelude(&mut emitter, context, auxiliary_budget)?;
            }
        }

        for unit in 0..body_length {
            // One generation-unrolled constrained loop. Each unit has its own
            // local label, so two units never share a retry target.
            let stem = format!("{}_retry{unit}", context.label_stem);
            emitter
                .lr_sc_retry(
                    width,
                    base,
                    registers.value,
                    &stem,
                    guaranteed_success_attempt_bound,
                )
                .map_err(emit_error)?;
            // The reserved old value becomes an ordinary comparable result.
            emitter
                .alu_imm("addi", registers.result, registers.counter, 0)
                .map_err(emit_error)?;
            // Read the word back so the successful SC's byte image is an
            // ordinary observation rather than an inferred one.
            emitter
                .load_at(registers.accumulator, width, true, base)
                .map_err(emit_error)?;
        }
        // In randomized mode, carry the final successful SC readback into a
        // normal GPR operation. Keep this outside every constrained LR/SC
        // window and leave the fixed/off and zero-budget shapes unchanged.
        if auxiliary_work_enabled {
            if context.spec.rng_scheme.uses_isolated_v28_behavior() {
                emitter.with_scene_span(S15_LRSC_AUX_CONSUMER_SPAN_ID, |emitter| {
                    ordinary_alu_consumer(emitter, context, auxiliary_budget)
                })?;
            } else {
                ordinary_alu_consumer(&mut emitter, context, auxiliary_budget)?;
            }
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), ByteSet::new())
}

/// Consume the final ordinary readback of the value installed by the
/// successful SC. This only touches GPRs and only emits an opcode/form already
/// supported by the bound request and this left-input slot.
fn ordinary_alu_consumer(
    emitter: &mut super::super::emitter::HartEmitter,
    context: &FragmentBuildContext<'_>,
    steps: usize,
) -> Result<(), FragmentValidationError> {
    let contract = super::reg::AluSlotContract::LeftInput;
    if !super::reg::has_positive_weight_operation_for_slot(context, contract) {
        return Ok(());
    }
    let hart = emitter.hart;
    let mut rng = context.rng_for_slot_compatible(
        hart,
        RNG_SLOT_LRSC_ALU_CONSUMER,
        0,
        RNG_SLOT_LRSC_ALU_CONSUMER ^ u64::from(hart),
    );
    let mut operations = super::reg::AluOperationCycle::for_slot(context, &mut rng, contract)?;
    let registers = emitter.registers;
    // The successful SC readback seeds this chain. Every bounded step reads
    // the preceding accumulator version and writes the next one; the saved
    // LR result remains a deterministic second input where the selected form
    // uses one. Keep the entire chain after the constrained retry units.
    for _ in 0..steps {
        let operation = operations.next(&mut rng);
        super::reg::emit_operation_in_slot(
            emitter,
            &mut rng,
            &operation,
            registers.accumulator,
            registers.accumulator,
            registers.result,
            contract,
        )?;
    }
    Ok(())
}

/// Emit request-supported ordinary ALU work before the protected retry loop.
/// Only `result` and `accumulator` are touched, leaving the LR/SC address and
/// store operand live and unchanged. All emitted writes remain ordinary
/// compared GPR events.
fn ordinary_alu_prelude(
    emitter: &mut super::super::emitter::HartEmitter,
    context: &FragmentBuildContext<'_>,
    steps: usize,
) -> Result<(), FragmentValidationError> {
    if !super::reg::has_positive_weight_operation_for_slot(
        context,
        super::reg::AluSlotContract::LeftInput,
    ) {
        return Ok(());
    }
    let hart = emitter.hart;
    let mut rng = context.rng_for_slot_compatible(
        hart,
        RNG_SLOT_LRSC_ALU_PRELUDE,
        0,
        RNG_SLOT_LRSC_ALU_PRELUDE ^ u64::from(hart),
    );
    let mut operations = super::reg::AluOperationCycle::new(context, &mut rng)?;
    let registers = emitter.registers;
    emitter
        .li(registers.result, rng.constant(), None)
        .map_err(emit_error)?;
    emitter
        .li(registers.accumulator, rng.constant(), None)
        .map_err(emit_error)?;
    for step in 0..steps {
        let operation = operations.next(&mut rng);
        let (destination, left, right) = if step % 2 == 0 {
            (registers.result, registers.result, registers.accumulator)
        } else {
            (
                registers.accumulator,
                registers.accumulator,
                registers.result,
            )
        };
        super::reg::emit_operation(
            emitter,
            &mut rng,
            &operation,
            destination,
            left,
            right,
            step % 3 == 2,
        )?;
    }
    Ok(())
}
