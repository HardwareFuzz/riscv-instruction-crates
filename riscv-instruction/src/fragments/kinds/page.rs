//! Complete cross-page accesses over two reserved private pages.

use super::reg::{
    AluOperationCycle, AluSlotContract, emit_operation_in_slot,
    has_positive_weight_operation_for_slot,
};
use super::{FragmentBuildContext, VariantShape, emit_error, emitter_for, finish_fragment};
use crate::fragments::{ByteSet, FragmentCapabilities, FragmentValidationError, PairFragment};

const RNG_SLOT_CROSS_PAGE_LOAD_CONSUMER: u64 = 0x5041_4745_5f43_4f4e;
const RNG_SLOT_CROSS_PAGE_STORE_PRODUCER: u64 = 0x5041_4745_5f50_524f;

pub(super) const VARIANTS: &[VariantShape] = &[VariantShape {
    name: "cross-page-access",
    requires: FragmentCapabilities {
        misaligned_complete: true,
        ..FragmentCapabilities::none()
    },
    shared_bytes: 8,
    control_words: 0,
    internal_join: false,
}];

pub(super) fn build(
    context: &mut FragmentBuildContext<'_>,
) -> Result<PairFragment, FragmentValidationError> {
    let profile = &context.request.execution_profile;
    if profile.page_bytes != Some(4096)
        || !profile.contiguous_private_pages
        || !profile.architectural_byte_effects
        || context.private_size < 8192
        || context.private_bases.iter().any(|base| base % 4096 != 0)
    {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "cross-page access needs two mapped, identically permitted private 4 KiB pages".into(),
        ));
    }
    let width = context.word_width();
    let mut emitters = Vec::new();
    for hart in 0..2 {
        let mut emitter = emitter_for(hart, context);
        let r = emitter.registers;
        let offset = context.private_bases[hart as usize] + 4096 - u64::from(width / 2);
        for byte in 0..u64::from(width) {
            emitter.store_at(0, 1, offset + byte).map_err(emit_error)?;
        }
        let mut rng =
            context.rng_for_slot_compatible(hart, 0x5041_4745, 0, 0x5041_4745 ^ u64::from(hart));
        let mut consumer_rng = context.rng_for_slot_compatible(
            hart,
            RNG_SLOT_CROSS_PAGE_LOAD_CONSUMER,
            0,
            RNG_SLOT_CROSS_PAGE_LOAD_CONSUMER ^ u64::from(hart),
        );
        let randomized_pipeline = context.randomization_enabled()
            && context.spec.body_length > 0
            && has_positive_weight_operation_for_slot(context, AluSlotContract::LeftInput);
        let mut producer_rng = context.rng_for_slot_compatible(
            hart,
            RNG_SLOT_CROSS_PAGE_STORE_PRODUCER,
            0,
            RNG_SLOT_CROSS_PAGE_STORE_PRODUCER ^ u64::from(hart),
        );
        let mut producer_operations = if randomized_pipeline {
            Some(AluOperationCycle::for_slot(
                context,
                &mut producer_rng,
                AluSlotContract::LeftInput,
            )?)
        } else {
            None
        };
        let mut consumer_operations = if randomized_pipeline {
            Some(AluOperationCycle::for_slot(
                context,
                &mut consumer_rng,
                AluSlotContract::LeftInput,
            )?)
        } else {
            None
        };
        if randomized_pipeline {
            // The page-crossing store now carries the result of ordinary
            // request-supported dataflow. Seed both producer inputs before
            // READY so the first iteration is independent of prior fragments.
            emitter
                .li(r.value, rng.constant(), None)
                .map_err(emit_error)?;
            emitter
                .li(r.accumulator, rng.constant(), None)
                .map_err(emit_error)?;
        }
        super::ready(&mut emitter, context)?;
        for iteration in 0..context.core_body_iterations() {
            emitter.with_scene_span_named(
                format!("s05-cross-page-h{hart}-i{iteration}-complete-iteration"),
                |emitter| {
            if let Some(operations) = producer_operations.as_mut() {
                let operation = operations.next(&mut producer_rng);
                // This ALU result is the actual data input to the wide store
                // that crosses the page boundary. The later full-width load
                // feeds the same-iteration consumer, which writes r.value so
                // its version becomes the next iteration's producer input.
                emitter.with_scene_span_named(
                    format!("s05-cross-page-h{hart}-i{iteration}-payload-producer"),
                    |emitter| {
                        emit_operation_in_slot(
                            emitter,
                            &mut producer_rng,
                            &operation,
                            r.value,
                            r.value,
                            r.accumulator,
                            AluSlotContract::LeftInput,
                        )
                    },
                )?;
            } else {
                emitter
                    .li(r.value, rng.constant(), None)
                    .map_err(emit_error)?;
            }
            emitter
                .store_at(r.value, width, offset)
                .map_err(emit_error)?;
            for byte in 0..u64::from(width) {
                emitter
                    .load_at(r.result, 1, false, offset + byte)
                    .map_err(emit_error)?;
            }
            emitter
                .load_at(r.accumulator, width, false, offset)
                .map_err(emit_error)?;
            // Make the completed cross-page value live in a comparable
            // ordinary GPR operation. Write its result back to r.value so the
            // next producer consumes this version. Keep the slot after the
            // defining load so it cannot disturb the byte stores/loads or
            // their fault ordering; a zero/off budget retains the fixed path.
            if let Some(operations) = consumer_operations.as_mut() {
                let operation = operations.next(&mut consumer_rng);
                emitter.with_scene_span_named(
                    format!("s05-cross-page-h{hart}-i{iteration}-readback-consumer"),
                    |emitter| {
                        emit_operation_in_slot(
                            emitter,
                            &mut consumer_rng,
                            &operation,
                            r.value,
                            r.accumulator,
                            r.value,
                            AluSlotContract::LeftInput,
                        )
                    },
                )?;
            }
            Ok(())
                },
            )?;
        }
        emitters.push(emitter);
    }
    finish_fragment(
        context,
        "cross-page-access",
        emitters,
        Vec::new(),
        ByteSet::new(),
    )
}
