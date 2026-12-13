//! Extension-state shapes: a whole cache block, the FP rounding state and a
//! fragment-chosen vector `vtype`/`vl`.
//!
//! None is selectable without both the capability and the platform profile that
//! makes the observation attributable, so a run that never established the
//! contract never emits the shape. Every value the comparator looks at is
//! produced by the guest, never predicted. The caller routes these three names
//! before the kind dispatch; [`build`] owns them, and each per-name function is
//! exposed so a caller may invoke one.

use riscv_instruction_schema::AssemblySyntax;
use riscv_instruction_types::{
    AsmDecodeWithContext, FragmentInstructionRole, MultihartComparisonEffect, XLen,
};

use super::reg::{
    AluOperationCycle, AluSlotContract, emit_operation, emit_operation_in_slot_with_role,
    has_positive_weight_operation_for_slot,
};
use super::{FragmentBuildContext, VariantShape, emit_error, emitter_for, finish_fragment};
use crate::fragments::effect::PairFragment;
use crate::fragments::emitter::{
    FP_ACCRUED_FLAGS_CONSUMER_SPAN_ID, HartEmitter, VECTOR_CSR_ALIAS_DATAFLOW_SPAN_ID,
    VECTOR_POST_RESTORE_GPR_CONSUMER_SPAN_ID,
    VECTOR_PRIVATE_ROUNDTRIP_SPAN_ID,
};
use crate::fragments::resource::{ByteRange, ByteSet};
use crate::fragments::spec::{
    FragmentCapabilities, IntegerAluShape, integer_alu_shape, randomized_focused_integer_alu_shape,
};
use crate::fragments::validate::FragmentValidationError;

pub(super) const VARIANTS: &[VariantShape] = &[
    VariantShape {
        name: "cmo-preserve",
        requires: FragmentCapabilities {
            cache_block: true,
            ..FragmentCapabilities::none()
        },
        // The builder resolves the exact requirement from the profile's
        // attested cache-block size. A 16-byte block holds the fixed update,
        // flush, and readback relation on both RV32 and RV64.
        shared_bytes: super::super::profile::MIN_CMO_BLOCK_BYTES as u64,
        // One one-way handoff: the owner publishes after its flush, the peer
        // acquires and reads the block. No return publication is needed.
        control_words: 1,
        internal_join: false,
    },
    VariantShape {
        name: "fp-rounding",
        requires: FragmentCapabilities {
            fp: true,
            ..FragmentCapabilities::none()
        },
        // Only the hart's own private window is touched.
        shared_bytes: 0,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "vector-frozen",
        requires: FragmentCapabilities {
            vector: true,
            ..FragmentCapabilities::none()
        },
        // The four-word array the body loads.
        shared_bytes: 16,
        control_words: 0,
        internal_join: false,
    },
];

fn unavailable(message: impl Into<String>) -> FragmentValidationError {
    FragmentValidationError::CapabilityUnavailable(message.into())
}

/// Emit `text` whose integer destination is an ordinary comparable result.
fn comparable(
    emitter: &mut HartEmitter,
    text: &str,
    destination: u8,
) -> Result<(), FragmentValidationError> {
    emitter
        .instruction(
            text,
            Some(destination),
            Some(MultihartComparisonEffect::ComparableRegister),
        )
        .map_err(emit_error)
}

/// Shuffle a request-filtered operation list using the fragment's stable RNG.
/// Cycling through this order avoids wasting a randomized arithmetic budget on
/// repeated copies of one opcode when several legal forms are available.
fn shuffle<T>(items: &mut [T], rng: &mut super::super::SplitMix64) {
    for index in (1..items.len()).rev() {
        let swap = rng.index(index + 1);
        items.swap(index, swap);
    }
}

/// Exercise every request-supported standard CSR instruction form against a
/// CSR that this already-selected extension capsule owns and has just set to
/// zero. The forms are discovered from the instruction catalog and filtered
/// by the request's final XLEN/extension set; the catalog operand template is
/// used to bind `xd`, `csr`, and its zero register/immediate source. Thus the
/// sequence adds CSR opcode coverage without introducing an ambient CSR read
/// or changing the known zero state. Each non-x0 `xd` is an ordinary observed
/// GPR write.
fn emit_zero_source_csr_forms(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    csr: &str,
    destination: u8,
    rng: &mut super::super::SplitMix64,
) -> Result<(), FragmentValidationError> {
    let mut forms = crate::catalog_audit::checked_in_instruction_catalog()
        .iter()
        .filter_map(|instruction| {
            if instruction.semantics.csr.is_none()
                || !context.request.supports_instruction(&instruction.name)
            {
                return None;
            }
            let AssemblySyntax::Format(pattern) = &instruction.assembly_syntax else {
                return None;
            };
            if pattern.split_whitespace().next() != Some(instruction.name.as_str())
                || !pattern.contains("{xd}")
                || !pattern.contains("{csr}")
            {
                return None;
            }
            let has_register_source = pattern.contains("{xs1}");
            let has_immediate_source = pattern.contains("{uimm}");
            if has_register_source == has_immediate_source {
                return None;
            }
            let assembly = pattern
                .replace("{xd}", &format!("x{destination}"))
                .replace("{csr}", csr)
                .replace("{xs1}", "x0")
                .replace("{uimm}", "0");
            (!assembly.contains('{')).then_some(assembly)
        })
        .collect::<Vec<_>>();
    shuffle(&mut forms, rng);
    for assembly in forms {
        emitter
            .architectural_instruction(&assembly)
            .map_err(emit_error)?;
    }
    Ok(())
}

/// Dispatch a descriptor onto one of the three extension-state shapes.
///
/// The caller resolves these names before the kind dispatch, so an unknown name
/// here is a request error rather than a silent fallback to another shape.
pub(super) fn build(
    context: &mut FragmentBuildContext<'_>,
) -> Result<PairFragment, FragmentValidationError> {
    match context.spec.variant.as_str() {
        "cmo-preserve" => cmo_preserve(context),
        "fp-rounding" => fp_rounding(context),
        "vector-frozen" => vector_frozen(context),
        other => Err(FragmentValidationError::Request(format!(
            "unknown extension shape `{other}`"
        ))),
    }
}

/// The whole block size the shape acts on, taken from the attested profile.
///
/// A cache-block operation acts on the block containing its address, so that
/// block must fit entirely inside the fragment's own window. The profile
/// admits power-of-two sizes from 16 to 256 bytes; even the minimum block can
/// hold the fixed update, flush, and readback relation.
fn cache_block_bytes(context: &FragmentBuildContext<'_>) -> Result<u64, FragmentValidationError> {
    let bytes = context
        .request
        .execution_profile
        .cache_block_bytes
        .ok_or_else(|| unavailable("the cache-block shape needs an attested block size"))?;
    let bytes = u64::from(bytes);
    if !(u64::from(super::super::profile::MIN_CMO_BLOCK_BYTES)
        ..=u64::from(super::super::profile::MAX_CMO_BLOCK_BYTES))
        .contains(&bytes)
        || !bytes.is_power_of_two()
    {
        return Err(unavailable(format!(
            "the cache-block shape admits a power-of-two block of 16..=256 bytes, found {bytes}"
        )));
    }
    Ok(bytes)
}

const RNG_SLOT_CMO_BLOCK_PRODUCER: u64 = 0x434d_4f5f_5052_4f44;

/// A whole cache block the fragment owns, flushed through an address inside it.
///
/// Hart 0 owns the block: it initializes the whole block to one constant before
/// READY, so both harts see the same image after the rendezvous. In BODY it
/// mutates a seed-selected set of distinct words, fences, flushes the block
/// through a seed-selected byte address inside it, fences again, reads the
/// changed words back and publishes one one-shot word. Hart 1 waits for it,
/// acquires, then reads the entire block.
///
/// The flush is not a program store: only ordinary loads and stores are recorded
/// as accesses, and no write is synthesized for the cache-block operation.
/// Each instance changes several distinct words (up to the requested body
/// length, with a small instruction-budget cap), chooses an address inside the
/// containing block for its flush,
/// then reads the changed words back. Whole-block ownership is instead recorded
/// through the fragment's stable region, which the initializer and the peer's
/// full read already establish.
pub(super) fn cmo_preserve(
    context: &mut FragmentBuildContext<'_>,
) -> Result<PairFragment, FragmentValidationError> {
    if context.hart_count() != 2 {
        return Err(unavailable(
            "the cache-block protocol is defined for exactly two harts",
        ));
    }
    if context.control_words.len() != 1 {
        return Err(unavailable(
            "the cache-block protocol needs one one-shot join word",
        ));
    }
    let block_bytes = cache_block_bytes(context)?;
    if block_bytes > context.shared_rw_size {
        return Err(unavailable(format!(
            "the cache-block shape needs {block_bytes} bytes of shared window, found {}",
            context.shared_rw_size
        )));
    }
    let block_base = context.shared_rw_base;
    let word = context.word_width();
    let mut rng =
        context.rng_for_slot_compatible(0, 0x434d_4f50_5253_0042, 0, 0x434d_4f50_5253_0042);
    let word_count = (block_bytes / u64::from(word)) as usize;
    // One changed word, flush and readback form the fixed CMO relation;
    // additional distinct words scale to the scene budget and the complete
    // profile-attested cache block. The composer measures the resulting
    // machine instructions against the 400-instruction per-hart budget.
    let isolated_v3 = context.spec.rng_scheme.uses_isolated_v3_behavior();
    let update_count = if isolated_v3 {
        context.spec.body_length.max(1).min(word_count)
    } else {
        context.spec.body_length.max(1).min(8).min(word_count)
    };
    let randomized_body =
        context.randomization_enabled() && isolated_v3 && context.spec.body_length > 0;
    let initial_constant = rng.constant();
    // Clean and flush both preserve the architectural byte image. Select only
    // forms admitted by the request's exact extension set; prefer the
    // original flush operation in a fixed capsule when it is available.
    let cache_operations: Vec<&str> = ["cbo.clean", "cbo.flush"]
        .into_iter()
        .filter(|operation| context.request.supports_instruction(operation))
        .collect();
    if cache_operations.is_empty() {
        return Err(unavailable(
            "the cache-block shape needs an enabled content-preserving clean or flush instruction",
        ));
    }
    let cache_operation =
        if !context.randomization_enabled() && cache_operations.contains(&"cbo.flush") {
            "cbo.flush"
        } else {
            // Keep this choice on its own stream so expanding CMO instruction
            // coverage does not perturb the existing data and address choices.
            let mut operation_rng =
                context.rng_for_slot_compatible(0, 0x434d_4f5f_4f50_4552, 0, 0x434d_4f5f_4f50_4552);
            *operation_rng.pick(&cache_operations)
        };
    let mut word_indices = (0..word_count).collect::<Vec<_>>();
    // A per-instance permutation exercises different in-block store/flush
    // relationships while keeping each ordinary word single-versioned.
    for index in (1..word_indices.len()).rev() {
        let swap = rng.index(index + 1);
        word_indices.swap(index, swap);
    }
    // `+24` stays inside every admitted block; ownership depends on the
    // profile's actual block boundary rather than a fixed cache-line size.
    if block_base % block_bytes != 0 {
        return Err(unavailable(format!(
            "the cache-block shape needs a whole-block aligned window, found {block_base}"
        )));
    }
    let join = context.control_offset(context.control_words[0]);
    let mut emitters = Vec::with_capacity(2);
    for hart in 0..2u32 {
        let mut emitter = emitter_for(hart, context);
        let mut operation_rng = context.rng_for_slot_compatible(
            hart,
            0x434d_4f5f_414c_5500,
            0,
            0x434d_4f5f_414c_5500 ^ u64::from(hart),
        );
        let mut operations = if randomized_body
            && has_positive_weight_operation_for_slot(context, AluSlotContract::LeftInput)
        {
            Some(AluOperationCycle::new(context, &mut operation_rng)?)
        } else {
            None
        };
        // V8 adds a guest-computed payload before the block store. Keep the
        // prior consumer stream and V7 descriptors byte-for-byte stable by
        // assigning the producer its own versioned slot stream.
        let mut producer_rng = context.rng_for_slot_compatible(
            hart,
            RNG_SLOT_CMO_BLOCK_PRODUCER,
            0,
            RNG_SLOT_CMO_BLOCK_PRODUCER ^ u64::from(hart),
        );
        let mut producer_operations = if hart == 0
            && randomized_body
            && context.spec.rng_scheme.uses_isolated_v8_behavior()
            && operations.is_some()
        {
            Some(AluOperationCycle::new(context, &mut producer_rng)?)
        } else {
            None
        };
        let registers = emitter.registers;
        // INIT: hart 0 is the block's only writer, so every byte the peer later
        // reads has exactly one version.
        if hart == 0 {
            for cursor in (0..block_bytes).step_by(usize::from(word)) {
                emitter
                    .data_address_at(block_base + cursor)
                    .map_err(emit_error)?;
                emitter
                    .li(registers.value, initial_constant, None)
                    .map_err(emit_error)?;
                emitter
                    .store(registers.value, word, block_base + cursor)
                    .map_err(emit_error)?;
            }
        }
        if operations.is_some() {
            emitter
                .li(registers.accumulator, operation_rng.constant(), None)
                .map_err(emit_error)?;
        }
        super::ready(&mut emitter, context)?;

        if hart == 0 {
            // Mutate distinct words so each data value remains independent of
            // scheduling, while still stressing multiple dirty sectors within
            // the same owned block.
            for (ordinal, word_index) in word_indices.iter().take(update_count).enumerate() {
                let offset = block_base + (*word_index as u64) * u64::from(word);
                let mut value = rng.constant() ^ (ordinal as u64 + 1);
                if value == initial_constant {
                    value ^= 1;
                }
                if let Some(producer_operations) = producer_operations.as_mut() {
                    let producer = producer_operations.next(&mut producer_rng);
                    let needs_second_source = integer_alu_shape(&producer, context.request.xlen)
                        .is_some_and(|shape| matches!(shape, IntegerAluShape::Binary))
                        || randomized_focused_integer_alu_shape(&producer, context.request.xlen)
                            .is_some_and(|shape| matches!(shape.dataflow, IntegerAluShape::Binary));
                    if needs_second_source {
                        emitter
                            .li(registers.value, value, None)
                            .map_err(emit_error)?;
                    }
                    let producer_span = format!(
                        "s20-cmo-preserve-producer-h{hart}-i{ordinal}"
                    );
                    emitter.with_scene_span_named(producer_span, |emitter| {
                        emit_operation(
                            emitter,
                            &mut producer_rng,
                            &producer,
                            registers.accumulator,
                            registers.accumulator,
                            registers.value,
                            false,
                        )?;
                        // The store commits the slot's computed payload to
                        // one word inside the scene-owned cache block.
                        emitter.data_address_at(offset).map_err(emit_error)?;
                        emitter
                            .store(registers.accumulator, word, offset)
                            .map_err(emit_error)
                    })?;
                } else {
                    emitter.data_address_at(offset).map_err(emit_error)?;
                    emitter
                        .li(registers.value, value, None)
                        .map_err(emit_error)?;
                    emitter
                        .store(registers.value, word, offset)
                        .map_err(emit_error)?;
                }
            }
            emitter.full_fence().map_err(emit_error)?;
            // The operation covers the whole containing block regardless of
            // which byte within it supplies the operand address.
            let operation_address = block_base + rng.range(0, block_bytes - 1);
            emitter
                .byte_address_at(operation_address)
                .map_err(emit_error)?;
            emitter
                .architectural_instruction(&format!("{cache_operation} (x{})", registers.address))
                .map_err(emit_error)?;
            emitter.full_fence().map_err(emit_error)?;
            for word_index in word_indices.iter().take(update_count) {
                let offset = block_base + (*word_index as u64) * u64::from(word);
                if let Some(operations) = operations.as_mut() {
                    let operation = operations.next(&mut operation_rng);
                    let consumer_span = format!(
                        "s20-cmo-preserve-consumer-h{hart}-i{word_index}"
                    );
                    emitter.with_scene_span_named(consumer_span, |emitter| {
                        emitter
                            .load_at(registers.result, word, false, offset)
                            .map_err(emit_error)?;
                        emit_operation(
                            emitter,
                            &mut operation_rng,
                            &operation,
                            registers.accumulator,
                            registers.result,
                            registers.accumulator,
                            false,
                        )
                    })?;
                } else {
                    emitter
                        .load_at(registers.result, word, false, offset)
                        .map_err(emit_error)?;
                }
            }
            emitter.publish_w(join, 1).map_err(emit_error)?;
        } else {
            let stem = format!("{}_h1", context.label_stem);
            emitter
                .wait_flag(
                    join,
                    context.control_words[0],
                    context.control_words[0],
                    &stem,
                )
                .map_err(emit_error)?;
            // The acquire orders the peer's flush before this whole-block read.
            for cursor in (0..block_bytes).step_by(usize::from(word)) {
                if let Some(operations) = operations.as_mut() {
                    let operation = operations.next(&mut operation_rng);
                    let consumer_span = format!(
                        "s20-cmo-preserve-consumer-h{hart}-i{}",
                        cursor / u64::from(word)
                    );
                    emitter.with_scene_span_named(consumer_span, |emitter| {
                        emitter
                            .load_at(registers.result, word, false, block_base + cursor)
                            .map_err(emit_error)?;
                        emit_operation(
                            emitter,
                            &mut operation_rng,
                            &operation,
                            registers.accumulator,
                            registers.result,
                            registers.accumulator,
                            false,
                        )
                    })?;
                } else {
                    emitter
                        .load_at(registers.result, word, false, block_base + cursor)
                        .map_err(emit_error)?;
                }
            }
        }
        emitters.push(emitter);
    }
    let mut owned = ByteSet::new();
    owned.insert(ByteRange::new(block_base, block_bytes));
    finish_fragment(context, "cmo-preserve", emitters, Vec::new(), owned)
}

/// The rounding state a conversion reads, kept hart-private.
///
/// Each hart seeds `f0` from a set of safe positive fractional binary32 values
/// and `f1` with exactly representable 0.25. When Zfh, D or Q arithmetic is
/// enabled under the observed FLEN, those exact binary32 values can seed
/// half-, double- or quad-precision chains through request-supported widening
/// conversions. Each hart clears `fcsr`, chooses
/// a legal dynamic rounding mode and a bounded arithmetic chain, then observes
/// the guest-produced flags rather than predicting them.
/// The body converts `f0` with
/// `rm=dyn`, so results and flags are guest-produced. `frm`/`fflags` read back
/// as ordinary comparable results, and a private store pins the final source
/// without introducing a software lock. Every hart restores `fcsr` to zero
/// before DONE.
pub(super) fn fp_rounding(
    context: &mut FragmentBuildContext<'_>,
) -> Result<PairFragment, FragmentValidationError> {
    if context.hart_count() != 2 {
        return Err(unavailable(
            "the rounding-state shape is defined for exactly two harts",
        ));
    }
    if context.private_size < 8 {
        return Err(unavailable(format!(
            "the rounding-state shape needs 8 bytes of private window, found {}",
            context.private_size
        )));
    }
    // Keep values exactly representable as binary32 while varying the operand,
    // conversion mnemonic and all five architecturally valid rounding modes.
    // Fractional inputs make NX deterministic without predicting the integer
    // conversion result in the generator.
    const FRACTIONAL_INPUTS: [u32; 8] = [
        0x3fc0_0000, // 1.5
        0x4020_0000, // 2.5
        0x4050_0000, // 3.25
        0x4090_0000, // 4.5
        0x412c_0000, // 10.75
        0x41f6_0000, // 30.75
        0x42f7_0000, // 123.5
        0x447a_6000, // 1001.5
    ];
    let mut legacy_rng =
        context.rng_for_shared_slot_compatible(0x4650_5f52_4f55_4e44, 0, 0x4650_5f52_4f55_4e44);
    let mut emitters = Vec::with_capacity(2);
    for hart in 0..2u32 {
        let mut emitter = emitter_for(hart, context);
        let mut hart_rng =
            context.rng_for_slot_compatible(hart, 0x4650_5f52_4f55_4e44, 0, 0x4650_5f52_4f55_4e44);
        let rng = if context.spec.rng_scheme == super::super::spec::FragmentRngScheme::LegacyV1 {
            &mut legacy_rng
        } else {
            &mut hart_rng
        };
        let registers = emitter.registers;
        let randomized_body = context.randomization_enabled() && context.spec.body_length > 0;
        // New instruction/dataflow additions are a V3-only evolution. Keep
        // legacy and V2 descriptors byte-for-byte replayable while retaining
        // their pre-existing FP precision/opcode randomization below.
        let randomized_v3 = randomized_body && context.spec.rng_scheme.uses_isolated_v3_behavior();
        let fflags_dataflow = context.request.admits_fp_fflags_dataflow(&context.spec);
        let fp_gpr_move_dataflow =
            context.request.admits_fp_gpr_move_dataflow(&context.spec);
        let fp_target_gpr_consumer = context
            .request
            .admits_fp_target_gpr_consumer(&context.spec);
        let fp_accrued_flags_consumer = context
            .request
            .admits_fp_accrued_flags_consumer(&context.spec);
        let fp_gpr_move_operations = context.request.supported_fp_gpr_move_operations();
        // This capsule intentionally draws from the FP forms constructible
        // with its fixed f0/f1/f2 operands and complete-state observation
        // contract; the list is not the complete enabled FP ISA.
        let fp_opcodes = context.request.supported_fp_opcodes();
        let focused_precision = if randomized_body {
            context
                .spec
                .focused_fp_opcode
                .as_deref()
                .and_then(|operation| operation.rsplit_once('.'))
                .and_then(|(_, suffix)| match suffix {
                    "h" => Some(".h"),
                    "s" => Some(".s"),
                    "d" => Some(".d"),
                    "q" => Some(".q"),
                    _ => None,
                })
        } else {
            None
        };
        let available_precisions = [".h", ".s", ".d", ".q"]
            .into_iter()
            .filter(|suffix| {
                fp_opcodes
                    .iter()
                    .any(|operation| operation.ends_with(suffix))
            })
            // Keep a precision in the random domain only when its final
            // architectural snapshot fits this hart's private window. Q also
            // needs the actual per-hart slot address to be 16-byte aligned.
            // A profile may support Q while a resource assignment only has
            // room for S/D; those lower precisions remain usable.
            .filter(|suffix| match *suffix {
                ".q" => {
                    context.private_size >= 16 && context.private_bases[hart as usize] % 16 == 0
                }
                ".d" => context.private_size >= 8,
                ".h" | ".s" => context.private_size >= 8,
                _ => false,
            })
            .collect::<Vec<_>>();
        // In an isolated randomized pair, give the two independent hart-local
        // FP capsules different enabled precisions whenever the request has
        // more than one resource-compatible choice. This broadens a single
        // generated pair's extension coverage without sharing FP state or
        // changing either hart's deterministic input/rounding contract.
        let precision_start = if randomized_v3 && focused_precision.is_none() {
            let mut precision_rng = context.rng_for_shared_slot_compatible(
                0x4650_5f50_5245_4349,
                0,
                0x4650_5f50_5245_4349,
            );
            (!available_precisions.is_empty())
                .then(|| precision_rng.index(available_precisions.len()))
        } else {
            None
        };
        let precision_suffix = if !randomized_body {
            // Budget-zero keeps the original binary32 capsule unchanged.
            ".s"
        } else if let Some(focused) = focused_precision {
            focused
        } else if let Some(start) = precision_start {
            available_precisions[(start + hart as usize) % available_precisions.len()]
        } else if available_precisions.is_empty() {
            ".s"
        } else {
            available_precisions[rng.index(available_precisions.len())]
        };
        let fp_private_memory_gpr_dataflow = context
            .request
            .admits_fp_private_memory_gpr_dataflow(&context.spec)
            && precision_suffix == ".s"
            && context.private_size >= 8
            && context.private_bases[hart as usize] % 4 == 0;
        let half_precision = precision_suffix == ".h";
        let double_precision = precision_suffix == ".d";
        let quad_precision = precision_suffix == ".q";
        if quad_precision && context.private_size < 16 {
            return Err(unavailable(format!(
                "quad-precision snapshot needs 16 bytes of private window, found {}",
                context.private_size
            )));
        }
        if half_precision && !context.request.supports_instruction("fcvt.h.s") {
            return Err(unavailable(
                "half-precision arithmetic needs the request-supported `fcvt.h.s` input conversion",
            ));
        }
        if quad_precision
            && !["fcvt.q.s", "fcvt.w.q", "fcvt.wu.q", "fsq"]
                .iter()
                .all(|mnemonic| context.request.supports_instruction(mnemonic))
        {
            return Err(unavailable(
                "quad-precision arithmetic needs request-supported widening, integer-conversion and 128-bit store instructions",
            ));
        }
        // Keep the snapshot naturally aligned and inside the hart's own
        // window. Half results are NaN-boxed and use the same four-byte
        // floating store as binary32; binary64 and binary128 use their full
        // eight- and sixteen-byte formats.
        let slot = context.private_bases[hart as usize]
            + if double_precision || quad_precision {
                0
            } else {
                4
            };
        let fp_store = if quad_precision {
            "fsq"
        } else if double_precision {
            "fsd"
        } else {
            "fsw"
        };
        let fp_memory_width = if quad_precision {
            16
        } else if double_precision {
            8
        } else {
            4
        };
        let memory_roundtrip = if half_precision {
            context.request.supports_instruction("fsh")
                && context.request.supports_instruction("flh")
        } else if quad_precision {
            context.request.supports_instruction("fsq")
                && context.request.supports_instruction("flq")
        } else if double_precision {
            context.request.supports_instruction("fsd")
                && context.request.supports_instruction("fld")
        } else {
            context.request.supports_instruction("fsw")
                && context.request.supports_instruction("flw")
        };
        let (fp_store_for_roundtrip, fp_load_for_roundtrip, roundtrip_width) = if half_precision {
            ("fsh", "flh", 2)
        } else if quad_precision {
            ("fsq", "flq", 16)
        } else if double_precision {
            ("fsd", "fld", 8)
        } else {
            ("fsw", "flw", 4)
        };
        let input_bits = FRACTIONAL_INPUTS[rng.index(FRACTIONAL_INPUTS.len())];
        let rounding_mode = rng.index(5);
        let conversion_widths: &[&str] = if randomized_v3 && context.request.xlen == XLen::X64 {
            // RV64 supports both word and XLEN-wide FP-to-integer conversions.
            // The capsule's finite inputs are all small positive values, so
            // each form has a deterministic in-range result under the FRM
            // established below. Check the active ISA request before selecting
            // an extension-specific spelling.
            &["w", "wu", "l", "lu"]
        } else {
            &["w", "wu"]
        };
        let conversion_candidates = conversion_widths
            .iter()
            .map(|width| {
                format!(
                    "fcvt.{width}.{suffix}",
                    suffix = precision_suffix.trim_start_matches('.')
                )
            })
            .filter(|operation| context.request.supports_instruction(operation))
            .collect::<Vec<_>>();
        if randomized_body && conversion_candidates.is_empty() {
            return Err(unavailable(format!(
                "the request does not support an FP-to-GPR conversion for precision {}",
                precision_suffix.trim_start_matches('.')
            )));
        }
        let conversion = if randomized_v3 {
            conversion_candidates[rng.index(conversion_candidates.len())].clone()
        } else {
            format!(
                "fcvt.{}.{}",
                if rng.index(2) == 0 { "w" } else { "wu" },
                precision_suffix.trim_start_matches('.')
            )
        };
        if randomized_body && !context.request.supports_instruction(&conversion) {
            return Err(unavailable(format!(
                "the request does not support the `{conversion}` consumer for the selected FP precision"
            )));
        }
        let candidates = fp_opcodes
            .iter()
            .map(String::as_str)
            .filter(|operation| operation.ends_with(precision_suffix))
            .collect::<Vec<_>>();
        if randomized_body && candidates.is_empty() {
            return Err(unavailable(format!(
                "the FP profile admits no randomized arithmetic form at precision {}",
                precision_suffix.trim_start_matches('.')
            )));
        }
        let focused_operation = if randomized_body {
            context.spec.focused_fp_opcode.as_deref()
        } else {
            None
        };
        if let Some(focused) = focused_operation {
            if !candidates.contains(&focused) {
                return Err(unavailable(format!(
                    "focused FP operation `{focused}` is not supported at this hart's selected precision"
                )));
            }
        }
        let mut operation_order = candidates.clone();
        if randomized_body {
            shuffle(&mut operation_order, rng);
            // Preserve the focused slot as the first randomized operation;
            // the remaining slots still use the shuffled candidate cycle.
            if let Some(focused) = focused_operation {
                if let Some(position) = operation_order
                    .iter()
                    .position(|operation| *operation == focused)
                {
                    operation_order.swap(0, position);
                }
            }
        }
        let integer_to_single = ["fcvt.s.w", "fcvt.s.wu"]
            .into_iter()
            .find(|operation| context.request.supports_instruction(operation));
        let mut integer_rng = context.rng_for_slot_compatible(
            hart,
            0x4650_5f47_5052_4642,
            0,
            0x4650_5f47_5052_4642 ^ u64::from(hart),
        );
        let mut integer_operations = if randomized_v3
            && integer_to_single.is_some()
            && has_positive_weight_operation_for_slot(context, AluSlotContract::LeftInput)
        {
            Some(AluOperationCycle::new(context, &mut integer_rng)?)
        } else {
            None
        };
        let (mut fp_target_consumer_rng, fp_target_consumer) = if fp_target_gpr_consumer {
            let mut rng = context.rng_for_slot_compatible(
                hart,
                0x4650_5f54_4750_5230,
                0,
                0x4650_5f54_4750_5230 ^ u64::from(hart),
            );
            let consumers = context
                .request
                .fp_private_memory_gpr_consumers(&context.spec);
            let consumer = consumers
                .get(rng.index(consumers.len()))
                .cloned();
            (Some(rng), consumer)
        } else {
            (None, None)
        };
        emitter
            .li(registers.value, u64::from(input_bits), None)
            .map_err(emit_error)?;
        emitter
            .architectural_instruction(&format!("fmv.w.x f0, x{}", registers.value))
            .map_err(emit_error)?;
        if half_precision {
            // Every seed below is exactly representable in binary16. Static
            // RNE makes the format conversion independent of the randomized
            // dynamic FRM selected later for the target arithmetic chain.
            emitter
                .architectural_instruction("fcvt.h.s f0, f0, rne")
                .map_err(emit_error)?;
        } else if double_precision {
            emitter
                .architectural_instruction("fcvt.d.s f0, f0")
                .map_err(emit_error)?;
        } else if quad_precision {
            emitter
                .architectural_instruction("fcvt.q.s f0, f0")
                .map_err(emit_error)?;
        }
        if randomized_body {
            emitter
                .li(registers.value, 0x3e80_0000, None)
                .map_err(emit_error)?;
            emitter
                .architectural_instruction(&format!("fmv.w.x f1, x{}", registers.value))
                .map_err(emit_error)?;
            if half_precision {
                emitter
                    .architectural_instruction("fcvt.h.s f1, f1, rne")
                    .map_err(emit_error)?;
            } else if double_precision {
                emitter
                    .architectural_instruction("fcvt.d.s f1, f1")
                    .map_err(emit_error)?;
            } else if quad_precision {
                emitter
                    .architectural_instruction("fcvt.q.s f1, f1")
                    .map_err(emit_error)?;
            }
            // Fused multiply-add forms use a third, exactly representable
            // finite source. Keep it in a distinct architectural FP register
            // so every supported FMA variant has a real, initialized input.
            emitter
                .li(registers.value, 0x3f00_0000, None)
                .map_err(emit_error)?;
            emitter
                .architectural_instruction(&format!("fmv.w.x f2, x{}", registers.value))
                .map_err(emit_error)?;
            if half_precision {
                emitter
                    .architectural_instruction("fcvt.h.s f2, f2, rne")
                    .map_err(emit_error)?;
            } else if double_precision {
                emitter
                    .architectural_instruction("fcvt.d.s f2, f2")
                    .map_err(emit_error)?;
            } else if quad_precision {
                emitter
                    .architectural_instruction("fcvt.q.s f2, f2")
                    .map_err(emit_error)?;
            }
        }
        emitter
            .architectural_instruction("csrrwi x0, fcsr, 0")
            .map_err(emit_error)?;
        if randomized_v3 {
            // The CSR starts at the value this capsule just established. Its
            // zero-source register/immediate forms therefore all observe and
            // preserve that same value, while every supported Zicsr encoding
            // gets a real retired site in randomized FP scenarios.
            let mut csr_rng = context.rng_for_slot_compatible(
                hart,
                0x4650_5f43_5352_464d,
                0,
                0x4650_5f43_5352_464d ^ u64::from(hart),
            );
            emit_zero_source_csr_forms(
                context,
                &mut emitter,
                "fcsr",
                registers.result,
                &mut csr_rng,
            )?;
        }
        emitter
            .architectural_instruction(&format!("csrrwi x0, frm, {rounding_mode}"))
            .map_err(emit_error)?;
        if randomized_v3 && memory_roundtrip {
            emitter.data_address_at(slot).map_err(emit_error)?;
            emitter
                .architectural_instruction(&format!(
                    "{fp_store_for_roundtrip} f0, 0(x{})",
                    registers.address
                ))
                .map_err(emit_error)?;
            emitter.record_access(slot, roundtrip_width, true, false);
        }
        super::ready(&mut emitter, context)?;

        if randomized_v3 && memory_roundtrip {
            emitter.data_address_at(slot).map_err(emit_error)?;
            emitter
                .architectural_instruction(&format!(
                    "{fp_load_for_roundtrip} f0, 0(x{})",
                    registers.address
                ))
                .map_err(emit_error)?;
            emitter.record_access(slot, roundtrip_width, false, false);
        }
        if fp_gpr_move_dataflow {
            let mut bridge_rng = context.rng_for_slot_compatible(
                hart,
                0x4650_5f47_5052_5631,
                0,
                0x4650_5f47_5052_5631 ^ u64::from(hart),
            );
            let input_bits = super::super::spec::FP_GPR_MOVE_INPUTS
                [bridge_rng.index(super::super::spec::FP_GPR_MOVE_INPUTS.len())];
            let operation = fp_gpr_move_operations
                .get(bridge_rng.index(fp_gpr_move_operations.len()))
                .ok_or_else(|| unavailable("the admitted FP/GPR move domain is empty"))?;
            emitter.with_scene_span("fp-gpr-bit-dataflow", |emitter| {
                emitter
                    .li(registers.value, u64::from(input_bits), None)
                    .map_err(emit_error)?;
                emitter
                    .architectural_instruction(&format!(
                        "addi x{}, x{}, 0",
                        registers.data, registers.value
                    ))
                    .map_err(emit_error)?;
                emitter
                    .architectural_instruction(&format!(
                        "fmv.w.x f3, x{}",
                        registers.data
                    ))
                    .map_err(emit_error)?;
                emitter
                    .li(registers.value, 0x3f00_0000, None)
                    .map_err(emit_error)?;
                emitter
                    .architectural_instruction(&format!("fmv.w.x f4, x{}", registers.value))
                    .map_err(emit_error)?;
                emitter
                    .architectural_instruction(&format!("{operation} f3, f3, f4"))
                    .map_err(emit_error)?;
                emitter
                    .architectural_instruction(&format!(
                        "fmv.x.w x{}, f3",
                        registers.result
                    ))
                    .map_err(emit_error)?;
                emitter
                    .architectural_instruction(&format!(
                        "add x{}, x{}, x{}",
                        registers.value, registers.result, registers.data
                    ))
                    .map_err(emit_error)?;
                Ok(())
            })?;
        }
        if fp_private_memory_gpr_dataflow {
            // V14 adds a separate binary32 object at the start of each
            // private window. The existing single-precision snapshot stays
            // at +4, so neither the earlier FP round trip nor the final
            // snapshot aliases these four bytes.
            let private_word = context.private_bases[hart as usize];
            let mut fp_memory_rng = context.rng_for_slot_compatible(
                hart,
                0x4650_5f4d_454d_5631,
                0,
                0x4650_5f4d_454d_5631 ^ u64::from(hart),
            );
            let input_bits = super::super::spec::FP_GPR_MOVE_INPUTS
                [fp_memory_rng.index(super::super::spec::FP_GPR_MOVE_INPUTS.len())];
            let consumers = context
                .request
                .fp_private_memory_gpr_consumers(&context.spec);
            let Some(consumer) = consumers
                .get(fp_memory_rng.index(consumers.len()))
                .cloned()
            else {
                return Err(unavailable(
                    "the admitted FP/private-memory chain has no positive-weight ordinary ALU consumer",
                ));
            };
            emitter
                .li(registers.value, u64::from(input_bits), None)
                .map_err(emit_error)?;
            emitter
                .architectural_instruction(&format!("fmv.w.x f3, x{}", registers.value))
                .map_err(emit_error)?;
            emitter
                .data_address_at(private_word)
                .map_err(emit_error)?;
            emitter
                .architectural_instruction(&format!("fsw f3, 0(x{})", registers.address))
                .map_err(emit_error)?;
            emitter.record_access(private_word, 4, true, false);
            emitter
                .architectural_instruction(&format!("flw f4, 0(x{})", registers.address))
                .map_err(emit_error)?;
            emitter.record_access(private_word, 4, false, false);
            emitter
                .architectural_instruction(&format!("fmv.x.w x{}, f4", registers.result))
                .map_err(emit_error)?;
            emitter.with_scene_span(
                "s21-fp-memory-gpr-consumer",
                |emitter| {
                    emit_operation(
                        emitter,
                        &mut fp_memory_rng,
                        &consumer,
                        registers.accumulator,
                        registers.result,
                        registers.value,
                        false,
                    )
                },
            )?;
        }
        if integer_operations.is_some() {
            emitter
                .li(registers.accumulator, integer_rng.constant(), None)
                .map_err(emit_error)?;
        }

        // `rm=dyn` selects the FRM this hart set, so the conversion is a real
        // guest result rather than a generator prediction. Randomized mode
        // adds a guest-executed arithmetic chain at the selected precision;
        // budget-zero/off mode preserves the original fixed conversion
        // capsule byte for byte.
        if randomized_body {
            let mut operation_index = 0usize;
            for index in 0..context.spec.body_length {
                // The first cycle visits every request-supported operation
                // once before a candidate can repeat. A focused coverage
                // descriptor remains first in the sequence.
                if operation_index == operation_order.len() {
                    shuffle(&mut operation_order, rng);
                    operation_index = 0;
                }
                let operation = operation_order[operation_index];
                operation_index += 1;
                debug_assert!(
                    index != 0
                        || focused_operation.is_none()
                        || operation == focused_operation.unwrap()
                );
                let target_assembly =
                    super::super::spec::FragmentProgramRequest::fp_arithmetic_assembly(operation);
                if fp_target_gpr_consumer && index + 1 == context.spec.body_length {
                    let consumer = fp_target_consumer.as_deref().ok_or_else(|| {
                        unavailable("the admitted S21 FP target has no ordinary GPR consumer")
                    })?;
                    emitter.with_scene_span("fp-target-gpr-consumer", |emitter| {
                        let target = crate::RiscvInstruction::decode_asm_with_context(
                            &target_assembly,
                            emitter.decode_context(),
                        )
                        .map_err(|error| {
                            unavailable(format!(
                                "cannot decode randomized FP target `{target_assembly}`: {error}"
                            ))
                        })?;
                        emitter.push_with_role(
                            target,
                            None,
                            None,
                            FragmentInstructionRole::RandomBody,
                        );
                        emitter
                            .instruction(
                                &format!(
                                    "fcvt.w.{} x{}, f0, dyn",
                                    precision_suffix.trim_start_matches('.'),
                                    registers.result
                                ),
                                Some(registers.result),
                                Some(MultihartComparisonEffect::ComparableRegister),
                            )
                            .map_err(emit_error)?;
                        emit_operation(
                            emitter,
                            fp_target_consumer_rng
                                .as_mut()
                                .expect("S21 consumer gate initializes its isolated RNG"),
                            consumer,
                            registers.accumulator,
                            registers.result,
                            registers.value,
                            false,
                        )?;
                        Ok(())
                    })?;
                } else {
                    let span_id = format!("s21-fp-target-step-h{hart}-i{index}");
                    emitter.with_scene_span_named(span_id, |emitter| {
                        let target = crate::RiscvInstruction::decode_asm_with_context(
                            &target_assembly,
                            emitter.decode_context(),
                        )
                        .map_err(|error| {
                            unavailable(format!(
                                "cannot decode randomized FP target `{target_assembly}`: {error}"
                            ))
                        })?;
                        emitter.push_with_role(
                            target,
                            None,
                            None,
                            FragmentInstructionRole::RandomBody,
                        );
                        Ok(())
                    })?;
                }
                if (index + 1 < context.spec.body_length
                    || context.spec.rng_scheme.uses_isolated_v7_behavior())
                    && let (Some(operations), Some(integer_to_single)) =
                        (integer_operations.as_mut(), integer_to_single)
                {
                    // Close a real FP -> GPR -> randomized GPR -> FP producer/
                    // consumer chain before the next FP target. V7 also opts
                    // into the terminal chain, including a one-instruction
                    // BODY; V6 and older descriptors retain their historical
                    // instruction stream. The converted value becomes `f1`
                    // for subsequent FP sites.
                    emitter
                        .architectural_instruction(&format!(
                            "{conversion} x{}, f0, dyn",
                            registers.result
                        ))
                        .map_err(emit_error)?;
                    let integer_operation = operations.next(&mut integer_rng);
                    let producer_span =
                        format!("s21-fp-gpr-producer-step-h{hart}-i{index}");
                    emitter.with_scene_span_named(producer_span, |emitter| {
                        emit_operation(
                            emitter,
                            &mut integer_rng,
                            &integer_operation,
                            registers.accumulator,
                            registers.result,
                            registers.accumulator,
                            false,
                        )
                    })?;
                    emitter
                        .architectural_instruction(&format!(
                            "{integer_to_single} f1, x{}, dyn",
                            registers.accumulator
                        ))
                        .map_err(emit_error)?;
                    let widen_f1 = match precision_suffix {
                        ".h" => Some("fcvt.h.s f1, f1, rne"),
                        ".d" => Some("fcvt.d.s f1, f1"),
                        ".q" => Some("fcvt.q.s f1, f1"),
                        _ => None,
                    };
                    if let Some(widen_f1) = widen_f1 {
                        emitter
                            .architectural_instruction(widen_f1)
                            .map_err(emit_error)?;
                    }
                }
            }
        }
        comparable(
            &mut emitter,
            &format!("{conversion} x{}, f0, dyn", registers.result),
            registers.result,
        )?;
        comparable(
            &mut emitter,
            &format!("csrrs x{}, frm, x0", registers.value),
            registers.value,
        )?;
        comparable(
            &mut emitter,
            &format!("csrrs x{}, fflags, x0", registers.accumulator),
            registers.accumulator,
        )?;
        if fp_accrued_flags_consumer {
            let salt = 0x5633_365f_4650_4646;
            let mut flags_rng = context.rng_for_slot_compatible(
                hart,
                salt,
                0,
                salt ^ u64::from(hart),
            );
            let mut consumers = AluOperationCycle::for_slot(
                context,
                &mut flags_rng,
                AluSlotContract::LeftInput,
            )?;
            let operation = consumers.next(&mut flags_rng);
            emitter.with_scene_span(FP_ACCRUED_FLAGS_CONSUMER_SPAN_ID, |emitter| {
                emit_operation(
                    emitter,
                    &mut flags_rng,
                    &operation,
                    registers.result,
                    registers.accumulator,
                    registers.value,
                    false,
                )
            })?;
        }
        if fflags_dataflow {
            // V9 makes the observed flags a real CSR-to-GPR-to-GPR data path.
            // The source is a nonzero value wholly inside the architectural
            // five-bit fflags field. The pre-write read and CSRRW old-value
            // destination stay ordinary comparable writes; the readback then
            // feeds a normal ADD together with the exact source version.
            let mut fflags_rng = context.rng_for_slot_compatible(
                hart,
                0x4650_5f46_464c_4147,
                0,
                0x4650_5f46_464c_4147 ^ u64::from(hart),
            );
            let source_value = fflags_rng.range(1, 31);
            emitter.with_scene_span("fp-fflags-dataflow", |emitter| {
                emitter
                    .li(registers.value, source_value, None)
                    .map_err(emit_error)?;
                emitter
                    .instruction(
                        &format!("csrrw x{}, fflags, x{}", registers.data, registers.value),
                        Some(registers.data),
                        Some(MultihartComparisonEffect::ComparableRegister),
                    )
                    .map_err(emit_error)?;
                emitter
                    .instruction(
                        &format!("csrrs x{}, fflags, x0", registers.result),
                        Some(registers.result),
                        Some(MultihartComparisonEffect::ComparableRegister),
                    )
                    .map_err(emit_error)?;
                emitter
                    .instruction(
                        &format!(
                            "add x{}, x{}, x{}",
                            registers.accumulator, registers.result, registers.value
                        ),
                        Some(registers.accumulator),
                        Some(MultihartComparisonEffect::ComparableRegister),
                    )
                    .map_err(emit_error)?;
                Ok(())
            })?;
        }
        // Store the result in this hart's own window at the selected FP width.
        emitter.data_address_at(slot).map_err(emit_error)?;
        emitter
            .architectural_instruction(&format!("{} f0, 0(x{})", fp_store, registers.address))
            .map_err(emit_error)?;
        emitter.record_access(slot, fp_memory_width, true, false);
        emitter
            .architectural_instruction("csrrwi x0, fcsr, 0")
            .map_err(emit_error)?;
        // The terminal conversion and classification results were previously
        // only observed as GPR writes. In the isolated randomized mode, consume
        // them with request-supported ordinary ALU operations. Keep these
        // consumers after FP/CSR cleanup so they cannot alter the rounding
        // result or fflags, and use only registers so the fragment's memory
        // footprint is unchanged.
        let mut classification_rng = context.rng_for_slot_compatible(
            hart,
            0x4650_5f43_4c53_434e,
            0,
            0x4650_5f43_4c53_434e ^ u64::from(hart),
        );
        let mut classification_consumers = if randomized_v3
            && has_positive_weight_operation_for_slot(context, AluSlotContract::LeftInput)
        {
            Some(AluOperationCycle::for_slot(
                context,
                &mut classification_rng,
                AluSlotContract::LeftInput,
            )?)
        } else {
            None
        };
        if let Some(consumers) = classification_consumers.as_mut() {
            let operation = consumers.next(&mut classification_rng);
            emitter.with_scene_span("s21-fp-classification-consumer-seed", |emitter| {
                emit_operation(
                    emitter,
                    &mut classification_rng,
                    &operation,
                    registers.result,
                    registers.result,
                    registers.data,
                    false,
                )
            })?;
        }
        // Classification is a separate catalog-derived FP-to-GPR operation
        // family, not an expansion of the same-format arithmetic target
        // list. The capsule has already initialized f0 and fully observes its
        // FP state, so each enabled fclass form has a deterministic source and
        // an ordinary comparable GPR destination.
        for (index, operation) in context
            .request
            .supported_fp_to_gpr_classification_opcodes()
            .iter()
            .enumerate()
        {
            let destination = if index == 0 {
                registers.result
            } else {
                registers.value
            };
            let assembly =
                super::super::spec::FragmentProgramRequest::fp_to_gpr_classification_assembly(
                    operation,
                    destination,
                    0,
                )
                .ok_or_else(|| {
                    unavailable(format!(
                        "catalog FP-to-GPR form `{operation}` has no supported assembly binding"
                    ))
                })?;
            comparable(&mut emitter, &assembly, destination)?;
            if let Some(consumers) = classification_consumers.as_mut() {
                let operation = consumers.next(&mut classification_rng);
                let span_id = format!("s21-fp-classification-consumer-{index}");
                emitter.with_scene_span_named(span_id, |emitter| {
                    emit_operation(
                        emitter,
                        &mut classification_rng,
                        &operation,
                        destination,
                        destination,
                        registers.data,
                        false,
                    )
                })?;
            }
        }
        emitters.push(emitter);
    }
    finish_fragment(context, "fp-rounding", emitters, Vec::new(), ByteSet::new())
}

/// Clear the vector control state a fragment must not leave behind.
fn clear_vector_control(emitter: &mut HartEmitter) -> Result<(), FragmentValidationError> {
    for csr in ["vstart", "vxrm", "vxsat"] {
        emitter
            .architectural_instruction(&format!("csrrwi x0, {csr}, 0"))
            .map_err(emit_error)?;
    }
    Ok(())
}

/// Per-hart vector plan. Hart-local vtype selection lets one pair cover more
/// than one enabled SEW while keeping each hart's BODY internally uniform,
/// which is the shape independently checked by the sealed-fragment verifier.
struct VectorBodyPlan {
    vl: u8,
    vtype: u8,
    load_mnemonic: &'static str,
    operations: Vec<String>,
    consumer_operation: Option<String>,
}

struct VectorOperationPlan {
    sew: u16,
    shuffled: Vec<String>,
    start: usize,
    post_focus: Vec<String>,
    post_focus_start: usize,
}

/// A vector read and bounded integer-operation sequence over a fixed 16-byte
/// array under one active `vtype`, frozen at DONE. Catalog `.vi`/`.vv`/`.vx`
/// forms are admitted when their exact operands fit this capsule. Ordinary
/// forms use e32; Zvbc carry-less multiply forms use e64.
///
/// Hart 0 initializes the shared four-word array to `[1, 2, 3, 4]` before READY
/// and hart 1 never writes it, so it has one writer. Each hart configures a
/// baseline (`e8`, `m1`), fully initializes `v1`, `v2`, `v3` and `v4` under it, and
/// only then reaches READY. The body reconfigures to `e32,m1,vl=4` or
/// `e64,m1,vl=2` via `vsetivli`, loads the same 16 bytes into `v2`, and emits a
/// bounded request-supported
/// sequence of element-wise operations alternating destinations `v3` and
/// `v4`. The first operation uses frozen `v2`; every later operation consumes
/// the preceding result from the other destination register. This keeps the
/// destination disjoint from the data source for slide-up instructions.
/// `.vv` operations also use distinct initialized `v1`; `.vx`/`.vi` use their
/// scalar or immediate input. It moves the final element zero out with
/// `vmv.x.s`, then stores/reads it back through its own private window. Every
/// complete `v3`/`v4` write is observable. Before DONE it restores
/// the baseline `vtype`, `vl` and control state. Isolated V15 additionally
/// stores the final complete VLEN=128 result to the hart's private bytes,
/// reloads it into a distinct vector register, and consumes that version with
/// a full-register vector operation before restoring the environment.
pub(super) fn vector_frozen(
    context: &mut FragmentBuildContext<'_>,
) -> Result<PairFragment, FragmentValidationError> {
    if context.hart_count() != 2 {
        return Err(unavailable(
            "the frozen-vector shape is defined for exactly two harts",
        ));
    }
    if context.shared_rw_size < 16 {
        return Err(unavailable(format!(
            "the frozen-vector shape needs 16 bytes of shared window, found {}",
            context.shared_rw_size
        )));
    }
    if context.private_size < 8 {
        return Err(unavailable(format!(
            "the frozen-vector shape needs 8 bytes of private window, found {}",
            context.private_size
        )));
    }
    let randomized_body = context.randomization_enabled() && context.spec.body_length > 0;
    let randomized_v3 = randomized_body && context.spec.rng_scheme.uses_isolated_v3_behavior();
    let requires_vector_result_consumer = randomized_body
        && context
            .request
            .admits_vector_result_consumer(&context.spec);
    let requires_vector_private_memory_round_trip = randomized_body
        && context
            .request
            .admits_vector_private_memory_round_trip(&context.spec);
    let array = context.shared_rw_base;
    let mut input_rng =
        context.rng_for_slot_compatible(0, 0x5645_4354_4f52_494e, 0, 0x5645_4354_4f52_494e);
    // Keep generation, target scheduling, and validation on the same
    // request-filtered safe candidate subset constructible by this capsule.
    // A `.vx` target counts as cross-bank dataflow only when this same request
    // can construct a positive-weight ordinary GPR producer for its scalar
    // operand. Keep otherwise-valid immediate/vector-vector domains usable,
    // but do not silently substitute a literal for the promised producer.
    let admits_gpr_to_vector_scalar = randomized_v3
        && has_positive_weight_operation_for_slot(context, AluSlotContract::LeftInput);
    let admits_vector_consumer_scalar = randomized_body
        && context
            .request
            .has_positive_weight_left_input_alu(&context.spec);
    let mut supported_vector_operations = context.request.supported_vector_opcodes();
    if randomized_v3 && !admits_gpr_to_vector_scalar {
        supported_vector_operations.retain(|operation| !operation.ends_with(".vx"));
    }
    if supported_vector_operations.is_empty() {
        return Err(unavailable(
            "the vector profile does not support any admitted integer operation",
        ));
    }
    let operation_count = if randomized_body {
        context.spec.body_length
    } else {
        1
    };
    let focused = if randomized_body {
        context.spec.focused_vector_opcode.as_deref()
    } else {
        None
    };
    if let Some(operation) = focused {
        if randomized_v3
            && operation.ends_with(".vx")
            && !admits_gpr_to_vector_scalar
        {
            return Err(unavailable(format!(
                "focused vector operation `{operation}` needs a positive-weight request-supported GPR LeftInput producer"
            )));
        }
        if !supported_vector_operations
            .iter()
            .any(|candidate| candidate == operation)
        {
            return Err(unavailable(format!(
                "focused vector operation `{operation}` is not supported by this request"
            )));
        }
    }
    // One shuffled request-filtered cycle feeds each hart. Each hart consumes
    // `body_length` vector operations when randomization is enabled; the
    // composer measures their full expansion against its global ASM cap.
    let mut operation_rng =
        context.rng_for_slot_compatible(0, 0x5645_4354_4f50_4552, 0, 0x5645_4354_4f50_4552);
    let required_vl = |sew: u16| -> Option<u8> {
        match sew {
            32 => Some(4),
            64 => Some(2),
            _ => None,
        }
    };
    // The admitted catalog list is instruction/extension aware. Tighten it
    // with the exact VLMAX required by this capsule's byte-complete load:
    // e32 consumes all four initialized words, e64 consumes both doublewords.
    // A smaller VLMAX would make the recorded 16-byte load exceed the actual
    // vector memory effect and is therefore not a certifiable candidate.
    let mut supported_sews = supported_vector_operations
        .iter()
        .filter_map(|operation| context.request.vector_arithmetic_sew(operation))
        .filter(|sew| {
            required_vl(*sew).is_some_and(|vl| {
                context
                    .request
                    .execution_profile
                    .vlen_bits
                    .is_some_and(|vlen| vlen / u32::from(*sew) >= u32::from(vl))
            })
        })
        .collect::<Vec<_>>();
    supported_sews.sort_unstable();
    supported_sews.dedup();
    if supported_sews.is_empty() {
        return Err(unavailable(
            "no supported vector arithmetic SEW has enough VLMAX for the complete 16-byte input",
        ));
    }
    let sew_by_hart = if let Some(focused) = focused {
        let sew = context
            .request
            .vector_arithmetic_sew(focused)
            .filter(|sew| supported_sews.contains(sew))
            .ok_or_else(|| unavailable(format!("no complete VLMAX contract for `{focused}`")))?;
        [sew, sew]
    } else if randomized_body
        && context.spec.rng_scheme.uses_isolated_v3_behavior()
        && supported_sews.len() > 1
    {
        // The two harts have independent vector files and may use different
        // legal vtypes. Rotate the pair through the enabled SEW choices so an
        // ordinary V+Zvbc request covers its e32 and e64 arithmetic domains
        // in one run without mixing vtype inside either dependency chain.
        let start = operation_rng.index(supported_sews.len());
        [
            supported_sews[start],
            supported_sews[(start + 1) % supported_sews.len()],
        ]
    } else if randomized_body {
        let sew = supported_sews[operation_rng.index(supported_sews.len())];
        [sew, sew]
    } else {
        if !supported_sews.contains(&32)
            || !supported_vector_operations
                .iter()
                .any(|operation| operation == "vadd.vi")
        {
            return Err(unavailable(
                "fixed vector capsules require request-supported e32 `vadd.vi`",
            ));
        }
        [32, 32]
    };
    let mut operation_plans = Vec::new();
    for body_sew in sew_by_hart {
        if operation_plans
            .iter()
            .any(|plan: &VectorOperationPlan| plan.sew == body_sew)
        {
            continue;
        }
        let vector_operations = supported_vector_operations
            .iter()
            .filter(|operation| context.request.vector_arithmetic_sew(operation) == Some(body_sew))
            .cloned()
            .collect::<Vec<_>>();
        if vector_operations.is_empty() {
            return Err(unavailable(format!(
                "the vector profile has no admitted arithmetic form for SEW={body_sew}"
            )));
        }
        let mut vector_operation_order = vector_operations;
        if randomized_body {
            shuffle(&mut vector_operation_order, &mut operation_rng);
        }
        let start = if randomized_body {
            operation_rng.index(vector_operation_order.len())
        } else {
            0
        };
        let mut post_focus = vector_operation_order
            .iter()
            .filter(|candidate| Some(candidate.as_str()) != focused)
            .cloned()
            .collect::<Vec<_>>();
        if randomized_body && !post_focus.is_empty() {
            shuffle(&mut post_focus, &mut operation_rng);
        }
        let post_focus_start = if randomized_body && !post_focus.is_empty() {
            operation_rng.index(post_focus.len())
        } else {
            0
        };
        operation_plans.push(VectorOperationPlan {
            sew: body_sew,
            shuffled: vector_operation_order,
            start,
            post_focus,
            post_focus_start,
        });
    }
    let mut vector_plans = Vec::with_capacity(2);
    for hart in 0..2usize {
        let body_sew = sew_by_hart[hart];
        let operation_plan = operation_plans
            .iter()
            .find(|plan| plan.sew == body_sew)
            .ok_or_else(|| unavailable("missing vector operation plan for selected SEW"))?;
        let mut operations = Vec::with_capacity(operation_count);
        if let Some(focused) = focused {
            operations.push(focused.to_string());
            for operation_index in 0..operation_count.saturating_sub(1) {
                if operation_plan.post_focus.is_empty() {
                    operations.push(focused.to_string());
                } else {
                    let cycle_index = (operation_plan.post_focus_start
                        + hart * operation_count.saturating_sub(1)
                        + operation_index)
                        % operation_plan.post_focus.len();
                    operations.push(operation_plan.post_focus[cycle_index].clone());
                }
            }
        } else if randomized_body {
            for operation_index in 0..operation_count {
                let cycle_index = (operation_plan.start + hart * operation_count + operation_index)
                    % operation_plan.shuffled.len();
                operations.push(operation_plan.shuffled[cycle_index].clone());
            }
        } else {
            operations.push("vadd.vi".into());
        }
        let (vl, vtype, load_mnemonic) = match body_sew {
            // `e32, m1, tu, mu` at `vl=4` is vtypei 16.
            32 => (4, 16, "vle32.v"),
            // `e64, m1, tu, mu` at `vl=2` is vtypei 24.
            64 => (2, 24, "vle64.v"),
            _ => return Err(unavailable(format!("unsupported vector SEW={body_sew}"))),
        };
        let consumer_operation = if requires_vector_result_consumer {
            let consumer_index = operations.len();
            let (consumer_destination, consumer_data_source) =
                super::super::spec::FragmentProgramRequest::vector_arithmetic_registers(
                    consumer_index,
                );
            let final_target_register = if consumer_index % 2 == 1 { 3 } else { 4 };
            let mut candidates = context
                .request
                .supported_vector_result_consumers(body_sew, admits_vector_consumer_scalar)
                .into_iter()
                .filter(|operation| {
                    super::super::spec::FragmentProgramRequest::vector_arithmetic_assembly(
                        operation,
                        context.request.registers.value,
                        context.request.xlen,
                        consumer_destination,
                        consumer_data_source,
                    )
                    .is_some()
                })
                .filter(|_| consumer_data_source == final_target_register)
                .collect::<Vec<_>>();
            if candidates.is_empty() {
                return Err(unavailable(format!(
                    "V12 vector BODY has no request-supported full-result consumer for SEW={body_sew}"
                )));
            }
            let salt = 0x5645_4354_5631_3243;
            let mut consumer_rng = context.rng_for_slot_compatible(
                hart as u32,
                salt,
                0,
                salt ^ u64::from(hart as u32),
            );
            let selected = consumer_rng.index(candidates.len());
            Some(candidates.swap_remove(selected))
        } else {
            None
        };
        vector_plans.push(VectorBodyPlan {
            vl,
            vtype,
            load_mnemonic,
            operations,
            consumer_operation,
        });
    }
    let mut emitters = Vec::with_capacity(2);
    for hart in 0..2u32 {
        let plan = &vector_plans[hart as usize];
        let scalar_vector_source = randomized_v3
            && (plan
                .operations
                .iter()
                .any(|operation| operation.ends_with(".vx"))
                || plan
                    .consumer_operation
                    .as_ref()
                    .is_some_and(|operation| operation.ends_with(".vx")));
        let mut emitter = emitter_for(hart, context);
        let mut scalar_rng = context.rng_for_slot_compatible(
            hart,
            0x5645_4354_4f52_4750,
            0,
            0x5645_4354_4f52_4750 ^ u64::from(hart),
        );
        let mut scalar_operations = if scalar_vector_source {
            Some(AluOperationCycle::new(context, &mut scalar_rng)?)
        } else {
            None
        };
        let registers = emitter.registers;
        let slot = context.private_bases[hart as usize] + 4;
        clear_vector_control(&mut emitter)?;
        if randomized_body && context.spec.rng_scheme.uses_isolated_v3_behavior() {
            // vstart, vxrm and vxsat have just been cleared. Exercise the
            // catalog-supported CSR register/immediate forms on each owned
            // vector-state CSR while it is still known to be zero.
            let mut csr_rng = context.rng_for_slot_compatible(
                hart,
                0x5645_4354_4353_5253,
                0,
                0x5645_4354_4353_5253 ^ u64::from(hart),
            );
            for csr in ["vstart", "vxrm", "vxsat"] {
                emit_zero_source_csr_forms(
                    context,
                    &mut emitter,
                    csr,
                    registers.result,
                    &mut csr_rng,
                )?;
            }
        }
        if context
            .request
            .admits_vector_csr_alias_dataflow(&context.spec)
        {
            let mut csr_rng = context.rng_for_slot_compatible(
                hart,
                0x5633_365f_4353_5253,
                0,
                0x5633_365f_4353_5253 ^ u64::from(hart),
            );
            // Keep both aliased fields nonzero while varying the legal
            // rounding mode: zimm[2:1] selects VXRM and zimm[0] sets VXSAT.
            let immediate = [3u64, 5, 7][csr_rng.index(3)];
            emitter.with_scene_span(VECTOR_CSR_ALIAS_DATAFLOW_SPAN_ID, |emitter| {
                emitter
                    .architectural_instruction(&format!(
                        "csrrwi x{}, vcsr, {immediate}",
                        registers.result
                    ))
                    .map_err(emit_error)?;
                emitter
                    .architectural_instruction(&format!(
                        "csrrs x{}, vxrm, x0",
                        registers.value
                    ))
                    .map_err(emit_error)?;
                emitter
                    .architectural_instruction(&format!(
                        "csrrs x{}, vxsat, x0",
                        registers.data
                    ))
                    .map_err(emit_error)?;
                emitter
                    .architectural_instruction(&format!(
                        "csrrs x{}, vcsr, x0",
                        registers.accumulator
                    ))
                    .map_err(emit_error)?;
                emitter
                    .architectural_instruction(&format!(
                        "add x{}, x{}, x{}",
                        registers.data, registers.value, registers.data
                    ))
                    .map_err(emit_error)?;
                emitter
                    .architectural_instruction(&format!(
                        "add x{}, x{}, x{}",
                        registers.result, registers.result, registers.accumulator
                    ))
                    .map_err(emit_error)?;
                Ok::<(), FragmentValidationError>(())
            })?;
        }
        // Baseline `e8, m1`: `rs1=x0` takes VLMAX as AVL, so the register file
        // below is filled across the whole baseline element count even though
        // the body later narrows `vl` to four. The destination is never x0, so
        // the resulting VL is itself observable.
        comparable(
            &mut emitter,
            &format!("vsetvli x{}, x0, 0", registers.result),
            registers.result,
        )?;
        emitter
            .architectural_instruction("vmv.v.i v2, 0")
            .map_err(emit_error)?;
        emitter
            .architectural_instruction("vmv.v.i v3, 0")
            .map_err(emit_error)?;
        emitter
            .architectural_instruction("vmv.v.i v4, 0")
            .map_err(emit_error)?;
        // `.vv` candidates use a second, distinct vector source. Initialize
        // it over the full baseline vector length so every observed bit is
        // deterministic at either supported BODY SEW while v2 carries the
        // frozen array input.
        emitter
            .architectural_instruction("vmv.v.i v1, 1")
            .map_err(emit_error)?;
        if scalar_operations.is_some() {
            emitter
                .li(registers.value, scalar_rng.constant(), None)
                .map_err(emit_error)?;
            emitter
                .li(registers.accumulator, scalar_rng.constant(), None)
                .map_err(emit_error)?;
        }
        // INIT: the array has exactly one writer, so every body read of it has a
        // single version on both harts.
        if hart == 0 {
            for index in 0..4u64 {
                let offset = array + index * 4;
                emitter.data_address_at(offset).map_err(emit_error)?;
                let input = input_rng.next_u64() as u32;
                emitter
                    .li(registers.value, u64::from(input), None)
                    .map_err(emit_error)?;
                emitter
                    .store(registers.value, 4, offset)
                    .map_err(emit_error)?;
            }
        }
        super::ready(&mut emitter, context)?;

        comparable(
            &mut emitter,
            &format!(
                "vsetivli x{}, {}, {}",
                registers.result, plan.vl, plan.vtype
            ),
            registers.result,
        )?;
        emitter.data_address_at(array).map_err(emit_error)?;
        emitter
            .architectural_instruction(&format!(
                "{} v2, (x{})",
                plan.load_mnemonic, registers.address
            ))
            .map_err(emit_error)?;
        // The selected VL/SEW pair moves the fixed sixteen-byte array in full.
        emitter.record_access(array, 16, false, false);
        for (operation_index, operation) in plan.operations.iter().enumerate() {
            if operation.ends_with(".vx") {
                let scalar_operations = scalar_operations.as_mut().ok_or_else(|| {
                    unavailable(
                        "a randomized vector `.vx` target has no admitted GPR producer slot",
                    )
                })?;
                let scalar_operation = scalar_operations.next(&mut scalar_rng);
                let producer_span =
                    format!("s22-vector-gpr-producer-step-h{hart}-i{operation_index}");
                emitter.with_scene_span_named(producer_span, |emitter| {
                    emit_operation(
                        emitter,
                        &mut scalar_rng,
                        &scalar_operation,
                        registers.value,
                        registers.value,
                        registers.accumulator,
                        false,
                    )
                })?;
            }
            let (vector_destination, vector_data_source) =
                super::super::spec::FragmentProgramRequest::vector_arithmetic_registers(
                    operation_index,
                );
            let target_assembly =
                super::super::spec::FragmentProgramRequest::vector_arithmetic_assembly(
                    operation,
                    registers.value,
                    context.request.xlen,
                    vector_destination,
                    vector_data_source,
                )
                .ok_or_else(|| {
                    unavailable(format!("no catalog assembly template for `{operation}`"))
                })?;
            let target_span = format!("s22-vector-target-step-h{hart}-i{operation_index}");
            emitter.with_scene_span_named(target_span, |emitter| {
                let target = crate::RiscvInstruction::decode_asm_with_context(
                    &target_assembly,
                    emitter.decode_context(),
                )
                .map_err(|error| {
                    unavailable(format!(
                        "cannot decode randomized vector target `{target_assembly}`: {error}"
                    ))
                })?;
                emitter.push_with_role(
                    target,
                    None,
                    None,
                    FragmentInstructionRole::RandomBody,
                );
                Ok(())
            })?;
        }
        let final_target_register = if plan.operations.len() % 2 == 1 { 3 } else { 4 };
        let final_vector_register = if let Some(operation) = &plan.consumer_operation {
            let consumer_index = plan.operations.len();
            let (consumer_destination, consumer_data_source) =
                super::super::spec::FragmentProgramRequest::vector_arithmetic_registers(
                    consumer_index,
                );
            if consumer_data_source != final_target_register {
                return Err(unavailable(
                    "V12 vector consumer does not source the final target's whole register version",
                ));
            }
            let assembly = super::super::spec::FragmentProgramRequest::vector_arithmetic_assembly(
                operation,
                registers.value,
                context.request.xlen,
                consumer_destination,
                consumer_data_source,
            )
            .ok_or_else(|| unavailable(format!("no catalog assembly template for `{operation}`")))?;
            emitter.with_scene_span("vector-result-consumer", |emitter| {
                if operation.ends_with(".vx") {
                    let scalar_operations = scalar_operations.as_mut().ok_or_else(|| {
                        unavailable(
                            "a V12 vector `.vx` consumer has no admitted GPR producer cycle",
                        )
                    })?;
                    let scalar_operation = scalar_operations
                        .next_positive_base_integer_operation(
                            &mut scalar_rng,
                            context.request.xlen,
                        )
                        .ok_or_else(|| {
                            unavailable(
                                "a V12 vector `.vx` consumer has no positive-weight base GPR producer",
                            )
                        })?;
                    emit_operation_in_slot_with_role(
                        emitter,
                        &mut scalar_rng,
                        &scalar_operation,
                        registers.value,
                        registers.value,
                        registers.accumulator,
                        AluSlotContract::LeftInput,
                        FragmentInstructionRole::RequiredStep,
                    )?;
                }
                emitter
                    .architectural_instruction(&assembly)
                    .map_err(emit_error)?;
                Ok(())
            })?;
            consumer_destination
        } else {
            final_target_register
        };
        comparable(
            &mut emitter,
            &format!("vmv.x.s x{}, v{final_vector_register}", registers.result),
            registers.result,
        )?;
        emitter
            .store_at(registers.result, 4, slot)
            .map_err(emit_error)?;
        emitter
            .load_at(registers.result, 4, false, slot)
            .map_err(emit_error)?;
        if requires_vector_private_memory_round_trip {
            // This profile deliberately fixes VLEN=128, so e8,m1 with
            // AVL=VLMAX transfers exactly the complete 16-byte vector group.
            // The dedicated range starts after the scalar result word and is
            // private to this hart throughout the sealed BODY.
            let vector_slot = context.private_bases[hart as usize] + 16;
            comparable(
                &mut emitter,
                &format!("vsetvli x{}, x0, 0", registers.result),
                registers.result,
            )?;
            emitter.data_address_at(vector_slot).map_err(emit_error)?;
            emitter.with_scene_span(VECTOR_PRIVATE_ROUNDTRIP_SPAN_ID, |emitter| {
                emitter
                    .architectural_instruction(&format!(
                        "vse8.v v{final_vector_register}, (x{})",
                        registers.address
                    ))
                    .map_err(emit_error)?;
                emitter.record_access(vector_slot, 16, true, false);
                emitter
                    .architectural_instruction(&format!(
                        "vle8.v v5, (x{})",
                        registers.address
                    ))
                    .map_err(emit_error)?;
                emitter.record_access(vector_slot, 16, false, false);
                emitter
                    .architectural_instruction("vadd.vv v6, v5, v1")
                    .map_err(emit_error)?;
                Ok::<(), FragmentValidationError>(())
            })?;
        }
        clear_vector_control(&mut emitter)?;
        emitter
            .architectural_instruction("vsetivli x0, 0, 0")
            .map_err(emit_error)?;
        // The extracted vector result is now a normal loadback value and the
        // vector state has been restored. Consume it with one request-supported
        // GPR operation; this does not read or modify vector state or memory.
        if randomized_body
            && has_positive_weight_operation_for_slot(context, AluSlotContract::LeftInput)
        {
            let salt = 0x5645_4354_434f_4e53;
            let mut consumer_rng =
                context.rng_for_slot_compatible(hart, salt, 0, salt ^ u64::from(hart));
            let mut consumers = AluOperationCycle::for_slot(
                context,
                &mut consumer_rng,
                AluSlotContract::LeftInput,
            )?;
            let operation = consumers.next(&mut consumer_rng);
            emitter.with_scene_span("s22-vector-result-gpr-consumer", |emitter| {
                emit_operation(
                    emitter,
                    &mut consumer_rng,
                    &operation,
                    registers.accumulator,
                    registers.result,
                    registers.value,
                    false,
                )
            })?;
        }
        if context
            .request
            .admits_vector_frozen_gpr_consumer_tail(&context.spec)
        {
            let tail_budget = context.spec.vector_frozen_gpr_consumer_body_budget;
            let salt = 0x5645_4354_5441_494c;
            let mut tail_rng = context.rng_for_slot_compatible(
                hart,
                salt,
                0,
                salt ^ u64::from(hart),
            );
            let mut tail_cycle = AluOperationCycle::for_slot(
                context,
                &mut tail_rng,
                AluSlotContract::LeftInput,
            )?;
            emitter.with_scene_span(VECTOR_POST_RESTORE_GPR_CONSUMER_SPAN_ID, |emitter| {
                for index in 0..tail_budget {
                    let operation = tail_cycle
                        .next_positive_base_integer_operation(
                            &mut tail_rng,
                            context.request.xlen,
                        )
                        .ok_or_else(|| {
                            unavailable(
                                "S22 vector consumer tail has no positive-weight ordinary GPR ALU form",
                            )
                        })?;
                    let left = if index == 0 {
                        registers.result
                    } else {
                        registers.accumulator
                    };
                    emit_operation(
                        emitter,
                        &mut tail_rng,
                        &operation,
                        registers.accumulator,
                        left,
                        registers.value,
                        false,
                    )?;
                }
                Ok::<(), FragmentValidationError>(())
            })?;
        }
        emitters.push(emitter);
    }
    finish_fragment(
        context,
        "vector-frozen",
        emitters,
        Vec::new(),
        ByteSet::new(),
    )
}
