//! `ORDERED_SHARED`: closed snapshot publication and the ordering shapes the
//! memory model is defined by.
//!
//! Every shape here is a *closed* protocol: it uses freshly allocated control
//! words that no other fragment touches. The fragment owns its READY/DONE shell (emitted by the
//! parent) and only its BODY lives here; `super::ready` is called once, after
//! the memory initialization that must be visible to both harts, and
//! `finish_fragment` appends the DONE shell.
//!
//! None of these shapes predicts a value. The generator only chooses input
//! constants and addresses; the guest produces every value the comparator
//! looks at, and the only schedule-dependent destination is the record-only
//! poll register of a declared wait.
//!
//! The message-passing shapes (the manual's `corr` S09, the data/control
//! dependency cycles S10/S11, PPO13 S12, PPO12 S13 and the control-dependent
//! AMO S14) keep a fixed protected skeleton: the ordering edges between the
//! producer's store and the flag, and between the flag observation and the
//! consumer's dependent access, are exactly the edges under test. Random
//! variation is confined to the constants, the addresses and random dataflow
//! placed outside that skeleton. Every load of a raced word is an ordinary comparable
//! result; the skeleton, not a missing edge, is what makes each one
//! single-valued.

use riscv_instruction_types::MultihartComparisonEffect;

use super::{FragmentBuildContext, VariantShape, emit_error, emitter_for, finish_fragment};
use crate::fragments::effect::{PairFragment, PollSite};
use crate::fragments::emitter::{
    DATA_SYMBOL, HartEmitter, ORDERED_SHARED_LOAD_CONSUMER_STEP_SPAN_ID,
    ORDERED_SHARED_STORE_PAYLOAD_CONSUMER_SPAN_ID,
    ORDERED_SHARED_STORE_PAYLOAD_CONSUMER_STEP_SPAN_ID, S10_DATA_DEPENDENCY_PRODUCER_SPAN_ID,
    S10_DATA_DEPENDENCY_PRODUCER_STEP_SPAN_ID, S11_CONTROL_DEPENDENCY_PRODUCER_SPAN_ID,
    S11_CONTROL_DEPENDENCY_PRODUCER_STEP_SPAN_ID, S12_PPO13_ZERO_FOLD_SPAN_ID,
    S12_PPO13_PRODUCER_V34_SPAN_ID,
    FALSE_SHARING_OWNER_STEP_SPAN_PREFIX, FALSE_SHARING_SCRATCH_CONSUMER_SPAN_PREFIX,
    FALSE_SHARING_SCRATCH_LOAD_SPAN_PREFIX,
};
use crate::fragments::resource::{
    ByteRange, ByteSet, FragmentMemoryRole, FragmentRegisterRole,
    FragmentResourceAliasPolicy, FragmentResourceAllocator,
};
use crate::fragments::scene_ir::plan_peer_payload_consumer;
use crate::fragments::spec::{
    integer_alu_shape, FragmentCapabilities, FragmentProgramRequest, IntegerAluShape,
    OwnerRandomBodyReductionShape, S14_AMO_PRODUCER_SEED_LIMIT,
    S14_AMO_REPLACEMENT_INPUTS,
};
use crate::fragments::validate::FragmentValidationError;

/// Width of every ordinary word a message-passing shape reads or writes.
///
/// The flag words are polled with a four-byte load and the control-dependent
/// shape swaps a four-byte word, so the whole protocol runs at one width.
const WORD_BYTES: u8 = 4;
const RNG_SLOT_FALSE_SHARING_PEER_CONSUMER: u64 = 0x4641_4c53_455f_5043;
const RNG_SLOT_S12_PPO13_ZERO_FOLD: u64 = 0x5331_325f_5a45_524f;
const RNG_SLOT_S12_PPO13_PRODUCER_V34: u64 = 0x5331_325f_5633_3450;
const RNG_SLOT_S13_PPO12_STORE_PRODUCER: u64 = 0x5331_335f_5050_4f31;
const RNG_SLOT_S10_DATA_DEPENDENCY_PRODUCER: u64 = 0x5331_305f_4441_5441;
const RNG_SLOT_S11_CONTROL_DEPENDENCY_PRODUCER: u64 = 0x5331_315f_4354_524c;
const RNG_SLOT_S14_AMO_REPLACEMENT: u64 = 0x5331_345f_414d_4f52;
const RNG_SLOT_S10_DATA_DEPENDENCY_ZERO_FOLD: u64 = 0x5331_305f_5a45_524f;
const RNG_SLOT_S09_CORR_SHARED_ADDRESS: u64 = 0x5330_395f_434f_5252;
const S10_DATA_DEPENDENCY_ZERO_FOLD_SPAN_ID: &str = "s10-data-dependency-zero-fold";

pub(super) const VARIANTS: &[VariantShape] = &[
    VariantShape {
        name: "bidirectional-snapshot",
        requires: FragmentCapabilities::none(),
        // Two request slots and two response slots. Keeping each slot at
        // least eight bytes carries a full XLEN value for RV64 and remains
        // naturally aligned on RV32.
        shared_bytes: 32,
        control_words: 4,
        internal_join: false,
    },
    VariantShape {
        name: "false-sharing",
        requires: FragmentCapabilities::none(),
        shared_bytes: 80,
        control_words: 2,
        internal_join: true,
    },
    VariantShape {
        name: "warm-handoff",
        requires: FragmentCapabilities::none(),
        shared_bytes: 8,
        control_words: 4,
        internal_join: true,
    },
    VariantShape {
        name: "corr",
        requires: FragmentCapabilities::none(),
        shared_bytes: 16,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "data-dependency-cycle",
        requires: FragmentCapabilities::none(),
        shared_bytes: 16,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "control-dependency-cycle",
        requires: FragmentCapabilities::none(),
        shared_bytes: 16,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "ppo13",
        requires: FragmentCapabilities::none(),
        shared_bytes: 24,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "ppo12",
        requires: FragmentCapabilities::none(),
        shared_bytes: 16,
        control_words: 1,
        internal_join: false,
    },
    VariantShape {
        name: "control-amo",
        requires: FragmentCapabilities::none(),
        shared_bytes: 16,
        control_words: 1,
        internal_join: false,
    },
];

/// Whether a shape is selectable for `request`.
///
/// Most shapes are gated only by `VariantShape::requires`, but `control-amo`
/// consumes a four-byte atomic swap, which no capability field describes. A
/// caller that filters shapes by the evidence a provider actually declared
/// must consult this predicate as well as `requires`.
pub(crate) fn variant_is_available(name: &str, request: &FragmentProgramRequest) -> bool {
    name != "control-amo" || request.amo_width_bytes_domain.contains(&WORD_BYTES)
}

pub(super) fn build(
    context: &mut FragmentBuildContext<'_>,
) -> Result<PairFragment, FragmentValidationError> {
    let variant = super::resolve_variant(context.spec.kind, &context.spec.variant);
    if !variant_is_available(variant.name, context.request) {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "the `{}` shape needs a four-byte atomic AMO the configuration did not grant",
            variant.name
        )));
    }
    match variant.name {
        "false-sharing" => false_sharing(context, variant.name),
        "warm-handoff" => warm_handoff(context, variant.name),
        "corr" => coherence_read(context, variant.name),
        "data-dependency-cycle" => data_dependency_cycle(context, variant.name),
        "control-dependency-cycle" => control_dependency_cycle(context, variant.name),
        "ppo12" => ppo12(context, variant.name),
        "ppo13" => ppo13(context, variant.name),
        "control-amo" => control_amo(context, variant.name),
        _ => bidirectional_snapshot(context, variant.name),
    }
}

/// Both harts publish a request snapshot, consume the peer's request, publish
/// a response derived from that request, then consume the peer's response.
///
/// Each hart owns one request slot and one response slot. It initializes both
/// slots before READY, computes a real request, stores it and publishes a
/// release flag, then performs independent work without changing either
/// outbox. Both harts acquire and consume the peer request, publish a response
/// in a separate frozen slot, and finally acquire and consume that response.
/// Separate slots avoid overwriting a request before its peer has loaded it.
/// Both sides publish before each corresponding wait, so the protocol cannot
/// deadlock by construction.
fn bidirectional_snapshot(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    if hart_count != 2 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the bidirectional snapshot protocol is defined for exactly two harts".to_string(),
        ));
    }
    if context.control_words.len() < 4 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the bidirectional request/response protocol needs four one-shot publication words"
                .to_string(),
        ));
    }
    let body_length = context.core_body_iterations();
    let diversify_peer_payload = context
        .spec
        .rng_scheme
        .uses_register_alias_diversification()
        && context.randomization_enabled();
    let width = context.word_width();
    let rw_base = context.shared_rw_base;
    let lane = u64::from(width).max(8);
    let request_outbox = [rw_base, rw_base + lane];
    let response_outbox = [rw_base + 2 * lane, rw_base + 3 * lane];
    // These four concrete shared words are the only data bytes used by the
    // request/response snapshot protocol. Keep an explicit lifetime lease per
    // owner slot; its peer read intentionally observes the same logical
    // outbox after publication, while all four physical outboxes remain
    // disjoint from each other.
    let mut resource_allocator = FragmentResourceAllocator::new(&context.spec.resources)
        .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
    let shared_object = context.spec.resources.shared_rw_mem.object_id.clone();
    for hart in 0..2usize {
        for (kind, address) in [
            ("request", request_outbox[hart]),
            ("response", response_outbox[hart]),
        ] {
            resource_allocator
                .reserve_bytes(
                    FragmentMemoryRole::SharedReadWrite,
                    format!("b4-{kind}-outbox-owner-h{hart}"),
                    &shared_object,
                    ByteRange::new(address, u64::from(width)),
                )
                .map_err(|error| {
                    FragmentValidationError::ResourceViolation(error.to_string())
                })?;
        }
    }
    let request_ready = [
        context.control_offset(context.control_words[0]),
        context.control_offset(context.control_words[1]),
    ];
    let response_ready = [
        context.control_offset(context.control_words[2]),
        context.control_offset(context.control_words[3]),
    ];

    let mut emitters = Vec::with_capacity(2);
    let mut poll_sites = Vec::new();
    for hart in 0..2usize {
        let peer = 1 - hart;
        let mut emitter = emitter_for(hart as u32, context);
        let mut rng = context.rng_for_slot_compatible(
            hart as u32,
            0x4f52_4445_5245_4400,
            0,
            0x4f52_4445_5245_4400 ^ hart as u64,
        );
        // Preserve the historical producer opcode/RNG path for persisted
        // schemes. Newly constructed V5 requests use the peer-payload chain
        // below so the actual request value is produced by the same
        // request-supported dataflow domain as its consumers.
        let mut legacy_operations = if diversify_peer_payload {
            None
        } else {
            Some(super::reg::AluOperationCycle::new(context, &mut rng)?)
        };
        let registers = emitter.registers;
        // Carry the last peer-chain opcode across request and response stages.
        // When the request exposes more than one supported binary operation,
        // this prevents a short response chain from accidentally repeating
        // the request chain's final opcode just because the two stages have
        // independent local shuffles.
        let mut peer_operation_history = None;

        // INIT: both outgoing slots have one local initializer. READY orders
        // these stores before either hart can acquire the corresponding data.
        store_constant(
            &mut emitter,
            registers.value,
            0,
            width,
            request_outbox[hart],
        )?;
        store_constant(
            &mut emitter,
            registers.value,
            0,
            width,
            response_outbox[hart],
        )?;
        super::ready(&mut emitter, context)?;

        // BODY: a real guest computation whose result becomes the snapshot.
        let mut producer_slot_state = (legacy_operations.clone(), peer_operation_history.clone());
        let stream_checkpoint = context.random_stream_checkpoint();
        let producer_result = context.with_randomized_slot_using_rng(
            &mut emitter,
            "payload-producer",
            &mut rng,
            stream_checkpoint,
            &mut producer_slot_state,
            |emitter, rng, state| {
            emitter
                .li(registers.result, rng.constant(), None)
                .map_err(emit_error)?;
            emitter
                .li(registers.value, rng.constant(), None)
                .map_err(emit_error)?;
            if diversify_peer_payload {
                // The request snapshot is itself a request-supported binary
                // dataflow chain. This makes the actual response payload
                // depend on a sequence of architectural opcodes before the
                // peer sees it, and uses the same resolved domain as the two
                // consumers.
                emit_peer_payload_chain(
                    context,
                    emitter,
                    rng,
                    registers.result,
                    registers.result,
                    registers.value,
                    &mut state.1,
                )?;
            } else if !context.randomization_enabled() {
                // The minimum fixed producer step keeps the legacy protocol
                // payload defined when randomization is off or this sampled
                // descriptor has a zero BODY budget. It is a required
                // scenario instruction, not a RandomBody coverage site. Keep
                // the historical operation-cycle and operand-binding path so
                // fixed-mode instruction encoding and RNG consumption remain
                // unchanged; only its lifecycle role differs.
                let operations = state.0.as_mut().ok_or_else(|| {
                    FragmentValidationError::CapabilityUnavailable(
                        "fixed B4 payload producer lost its legacy fallback operation".into(),
                    )
                })?;
                let operation = operations.next(rng);
                super::reg::emit_operation_in_slot_with_role(
                    emitter,
                    rng,
                    &operation,
                    registers.result,
                    registers.result,
                    registers.value,
                    super::reg::AluSlotContract::LeftInput,
                    riscv_instruction_types::FragmentInstructionRole::RequiredStep,
                )?;
            } else if let Some(operations) = state.0.as_mut() {
                for step in 0..body_length {
                    let operation = operations.next(rng);
                    super::reg::emit_operation(
                        emitter,
                        rng,
                        &operation,
                        registers.result,
                        registers.result,
                        registers.value,
                        step % 3 == 2,
                    )?;
                }
            }
            emitter
                .store_at(registers.result, width, request_outbox[hart])
                .map_err(emit_error)?;
            Ok::<_, FragmentValidationError>(())
            },
        );
        let (committed_legacy_operations, committed_peer_history) = producer_slot_state;
        legacy_operations = committed_legacy_operations;
        peer_operation_history = committed_peer_history;
        producer_result?;
        emitter.with_scene_span("publish", |emitter| {
            emitter
                .publish_flag(
                    request_ready[hart],
                    context.control_words[hart],
                    context.control_words[peer],
                )
                .map_err(emit_error)
        })?;

        // Keep the published request frozen while this hart performs
        // independent ALU work. The payload stays in its own slot until the
        // acquire and load below.
        emit_post_publish_independent_work_slot(
            context,
            &mut emitter,
            "independent-work",
            0x4234_504f_5354_0000,
        )?;

        let stem = format!("{}_h{hart}", context.label_stem);
        emitter.with_scene_span("acquire", |emitter| {
            emitter
                .wait_flag(
                    request_ready[peer],
                    context.control_words[hart],
                    context.control_words[peer],
                    &stem,
                )
                .map_err(emit_error)?;
            emitter
                .load_at(registers.result, width, false, request_outbox[peer])
                .map_err(emit_error)
        })?;
        // Consume the acquired request into an ordinary accumulator. That
        // accumulator becomes this hart's response payload; every arithmetic
        // result and the response store remain ordinary diff events.
        let mut consumer_history = peer_operation_history.clone();
        let stream_checkpoint = context.random_stream_checkpoint();
        let consumer_result = context.with_randomized_slot_using_rng(
            &mut emitter,
            "consumer",
            &mut rng,
            stream_checkpoint,
            &mut consumer_history,
            |emitter, rng, history| {
            emit_peer_payload_consumer(
                context,
                emitter,
                rng,
                registers.accumulator,
                registers.result,
                history,
            )
            },
        );
        peer_operation_history = consumer_history;
        consumer_result?;

        let response_stem = format!("{}_h{hart}_response", context.label_stem);
        emitter.with_scene_span("response-publish", |emitter| {
            emitter
                .store_at(registers.accumulator, width, response_outbox[hart])
                .map_err(emit_error)?;
            emitter
                .publish_flag(
                    response_ready[hart],
                    context.control_words[hart + 2],
                    context.control_words[peer + 2],
                )
                .map_err(emit_error)
        })?;
        emit_post_publish_independent_work_slot(
            context,
            &mut emitter,
            "response-independent-work",
            0x4234_5250_4f53_5400,
        )?;
        emitter.with_scene_span("response-acquire", |emitter| {
            emitter
                .wait_flag(
                    response_ready[peer],
                    context.control_words[hart + 2],
                    context.control_words[peer + 2],
                    &response_stem,
                )
                .map_err(emit_error)?;
            emitter
                .load_at(registers.result, width, false, response_outbox[peer])
                .map_err(emit_error)
        })?;
        let mut response_history = peer_operation_history.clone();
        let stream_checkpoint = context.random_stream_checkpoint();
        let response_result = context.with_randomized_slot_using_rng(
            &mut emitter,
            "response-consumer",
            &mut rng,
            stream_checkpoint,
            &mut response_history,
            |emitter, rng, history| {
            emit_peer_payload_consumer(
                context,
                emitter,
                rng,
                registers.accumulator,
                registers.result,
                history,
            )
            },
        );
        peer_operation_history = response_history;
        response_result?;

        poll_sites.push(PollSite {
            hart: hart as u32,
            offset: request_ready[peer],
            width_bytes: WORD_BYTES,
            published_value: 1,
        });
        poll_sites.push(PollSite {
            hart: hart as u32,
            offset: response_ready[peer],
            width_bytes: WORD_BYTES,
            published_value: 1,
        });
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, poll_sites, ByteSet::new())
}

/// Disjoint shared words on one line, hammered privately, then a joined read.
///
/// The manual's S06. Each hart owns one word of the same cache line and
/// performs real load/store pressure on it, plus genuine private load/store
/// pressure at its own base and one line further on, then the two harts
/// rendezvous and each reads the whole line: its own word and the peer's. The
/// shared words share no byte, so the join is what makes the peer read
/// single-valued: without it the read could precede the peer's write.
/// Everything before the join is concurrent and stays inside its own bytes.
fn false_sharing(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    if hart_count != 2 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the false-sharing shape is defined for exactly two harts".to_string(),
        ));
    }
    if context.control_words.len() < 2 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the false-sharing shape needs two one-shot join words".to_string(),
        ));
    }
    let width = context.word_width();
    if context.private_size < 64 + u64::from(width) {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "the false-sharing shape needs {} bytes of private window",
            64 + u64::from(width)
        )));
    }
    let body_length = context.core_body_iterations();
    let rw_base = context.shared_rw_base;
    let word = [rw_base, rw_base + u64::from(width).max(8)];
    let join = [
        context.control_offset(context.control_words[0]),
        context.control_offset(context.control_words[1]),
    ];

    let mut emitters = Vec::with_capacity(2);
    let mut poll_sites = Vec::new();
    let mut resource_allocator = FragmentResourceAllocator::new(&context.spec.resources)
        .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
    let shared_object = context.spec.resources.shared_rw_mem.object_id.clone();
    for hart in 0..2usize {
        let peer = 1 - hart;
        // Private pressure slots at the hart's own base and one line further
        // on, the same geometry the forwarding-guard shape uses. IsolatedV5+
        // random instances choose a naturally aligned word within that second
        // private line; the concrete offset is then reused by INIT and every
        // BODY read/write, so Scene evidence stays exact rather than claiming
        // a dynamic-address contract.
        let private = context.private_bases[hart];
        let line_bytes = 64u64;
        if private % line_bytes != 0 {
            return Err(FragmentValidationError::ResourceViolation(
                "false-sharing private owner base is not cache-line aligned".into(),
            ));
        }
        let second_line_start = private.checked_add(line_bytes).ok_or_else(|| {
            FragmentValidationError::ResourceViolation(
                "false-sharing private pressure line address overflows".into(),
            )
        })?;
        let second_line_span = (context.private_size - line_bytes).min(line_bytes);
        let far_slot_count = (second_line_span - u64::from(width)) / u64::from(width) + 1;
        let diversify_private_address = context.randomization_enabled()
            && context.spec.body_length > 0
            && context.spec.rng_scheme.uses_isolated_v5_behavior();
        let far_slot = if diversify_private_address {
            let mut address_rng = context.rng_for_slot_compatible(
                hart as u32,
                0x4641_4c53_455f_5052,
                0,
                0x4641_4c53_455f_5052 ^ hart as u64,
            );
            address_rng.index(far_slot_count as usize) as u64
        } else {
            0
        };
        let far = second_line_start + far_slot * u64::from(width);
        let far_end = far.checked_add(u64::from(width)).ok_or_else(|| {
            FragmentValidationError::ResourceViolation(
                "false-sharing private pressure footprint overflows".into(),
            )
        })?;
        let second_line_end = private.checked_add(2 * line_bytes).ok_or_else(|| {
            FragmentValidationError::ResourceViolation(
                "false-sharing private cache-line range overflows".into(),
            )
        })?;
        let private_end = private.checked_add(context.private_size).ok_or_else(|| {
            FragmentValidationError::ResourceViolation("false-sharing owner range overflows".into())
        })?;
        if far < second_line_start || far_end > second_line_end || far_end > private_end {
            return Err(FragmentValidationError::ResourceViolation(
                "false-sharing private pressure word escapes the owner's second cache line".into(),
            ));
        }
        let mut emitter = emitter_for(hart as u32, context);
        let mut rng = context.rng_for_slot_compatible(
            hart as u32,
            0x4641_4c53_4500,
            0,
            0x4641_4c53_4500 ^ hart as u64,
        );
        let mut peer_consumer_rng = context.rng_for_slot_compatible(
            hart as u32,
            RNG_SLOT_FALSE_SHARING_PEER_CONSUMER,
            0,
            RNG_SLOT_FALSE_SHARING_PEER_CONSUMER ^ hart as u64,
        );
        let mut peer_consumers = if context.randomization_enabled()
            && context.spec.rng_scheme.uses_isolated_v10_behavior()
            && super::reg::has_positive_weight_operation_for_slot(
                context,
                super::reg::AluSlotContract::LeftInput,
            ) {
            Some(super::reg::AluOperationCycle::for_slot(
                context,
                &mut peer_consumer_rng,
                super::reg::AluSlotContract::LeftInput,
            )?)
        } else {
            None
        };
        let registers = emitter.registers;
        // INIT: the hart's own shared word and both private slots start at
        // zero, so every read below is defined before the join.
        store_constant(&mut emitter, registers.value, 0, width, word[hart])?;
        store_constant(&mut emitter, registers.value, 0, width, private)?;
        store_constant(&mut emitter, registers.value, 0, width, far)?;
        super::ready(&mut emitter, context)?;

        // In randomized instances, make the shared-line payload a real
        // request-supported dataflow value. The operation before the store
        // produces the next payload; the load then feeds another operation
        // whose result is carried through the private pressure slot and into
        // the next iteration. Keep the fixed core path unchanged for zero/off
        // budgets.
        let randomized_payloads = context.randomization_enabled();
        let mut operations = None;
        let stream_checkpoint = context.random_stream_checkpoint();
        context.with_candidate_using_resource_state(
            &mut emitter,
            &mut rng,
            stream_checkpoint,
            &mut operations,
            &mut resource_allocator,
            |emitter, rng, operations, resources| {
                resources
                    .reserve_register_list(
                        hart as u32,
                        FragmentRegisterRole::Writable,
                        format!("s06-false-sharing-registers-h{hart}"),
                        &registers.ordinary(),
                    )
                    .map_err(|error| {
                        FragmentValidationError::ResourceViolation(error.to_string())
                    })?;
                resources
                    .reserve_bytes(
                        FragmentMemoryRole::SharedReadWrite,
                        format!("s06-false-sharing-word-h{hart}"),
                        &shared_object,
                        ByteRange::new(word[hart], u64::from(width)),
                    )
                    .map_err(|error| {
                        FragmentValidationError::ResourceViolation(error.to_string())
                    })?;
                let private_object = context
                    .spec
                    .resources
                    .private_mem
                    .get(hart)
                    .ok_or_else(|| {
                        FragmentValidationError::ResourceViolation(format!(
                            "private-memory permission is missing for hart {hart}"
                        ))
                    })?;
                for (name, address) in [("near", private), ("far", far)] {
                    resources
                        .reserve_bytes_with_alias_policy(
                            FragmentMemoryRole::Private(hart as u32),
                            format!("s06-false-sharing-{name}-h{hart}"),
                            &private_object.object_id,
                            ByteRange::new(address, u64::from(width)),
                            FragmentResourceAliasPolicy::Forbid,
                        )
                        .map_err(|error| {
                            FragmentValidationError::ResourceViolation(error.to_string())
                        })?;
                }
                if randomized_payloads {
                    *operations = Some(super::reg::AluOperationCycle::new(context, rng)?);
                    emitter
                        .li(registers.value, rng.constant(), None)
                        .map_err(emit_error)?;
                    emitter
                        .li(registers.accumulator, rng.constant(), None)
                        .map_err(emit_error)?;
                }

                // Own word only: the peer never addresses these bytes. At
                // least one post-READY write/read is part of the scenario;
                // larger budgets add pressure without changing ownership.
                for step in 0..body_length {
                    let mut emit_pressure_step =
                        |emitter: &mut HartEmitter| -> Result<(), FragmentValidationError> {
                            if let Some(operations) = operations.as_mut() {
                                let producer = operations.next(rng);
                                let emit_owner_producer =
                                    |emitter: &mut HartEmitter,
                                     rng: &mut crate::fragments::rng::SplitMix64|
                                     -> Result<(), FragmentValidationError> {
                                        super::reg::emit_operation(
                                            emitter,
                                            rng,
                                            &producer,
                                            registers.accumulator,
                                            registers.accumulator,
                                            registers.value,
                                            step % 3 == 2,
                                        )
                                    };
                                if step > 0 && step % 2 == 0 {
                                    // The preceding odd iteration read the
                                    // private scratch word into accumulator.
                                    // Name this exact next-step ALU endpoint so
                                    // Scene reconstruction can bind the real
                                    // memory producer to its ordinary consumer.
                                    let span_id = format!(
                                        "{FALSE_SHARING_SCRATCH_CONSUMER_SPAN_PREFIX}{}",
                                        step - 1
                                    );
                                    emitter.with_scene_span_named(span_id, |emitter| {
                                        emit_owner_producer(emitter, rng)
                                    })?;
                                } else {
                                    emit_owner_producer(emitter, rng)?;
                                }
                                emitter
                                    .store_at(registers.accumulator, width, word[hart])
                                    .map_err(emit_error)?;
                                // The byte-source load must feed the next ALU
                                // result; the sealed span binds this exact
                                // producer/target/readback recurrence.
                                emitter
                                    .load_at(registers.result, width, false, word[hart])
                                    .map_err(emit_error)?;
                                let consumer = operations.next(rng);
                                super::reg::emit_operation(
                                    emitter,
                                    rng,
                                    &consumer,
                                    registers.accumulator,
                                    registers.result,
                                    registers.value,
                                    step % 3 != 2,
                                )?;
                                emitter
                                    .store_at(registers.accumulator, width, far)
                                    .map_err(emit_error)?;
                                emitter
                                    .load_at(registers.accumulator, width, false, far)
                                    .map_err(emit_error)?;
                            } else {
                                store_constant(
                                    emitter,
                                    registers.value,
                                    rng.constant(),
                                    width,
                                    word[hart],
                                )?;
                                emitter
                                    .load_at(registers.result, width, false, word[hart])
                                    .map_err(emit_error)?;
                                store_constant(
                                    emitter,
                                    registers.value,
                                    rng.constant(),
                                    width,
                                    far,
                                )?;
                                emitter
                                    .load_at(registers.accumulator, width, false, far)
                                    .map_err(emit_error)?;
                            }
                            if step % 2 == 1 {
                                let span_id = format!(
                                    "{FALSE_SHARING_SCRATCH_LOAD_SPAN_PREFIX}{step}"
                                );
                                emitter.with_scene_span_named(span_id, |emitter| {
                                    store_constant(
                                        emitter,
                                        registers.value,
                                        rng.constant(),
                                        width,
                                        private,
                                    )?;
                                    emitter
                                        .load_at(registers.accumulator, width, false, private)
                                        .map_err(emit_error)
                                })?;
                            }
                            Ok(())
                        };
                    if randomized_payloads && context.spec.body_length > 0 {
                        let span_id = format!(
                            "{FALSE_SHARING_OWNER_STEP_SPAN_PREFIX}h{hart}-step{step}"
                        );
                        emitter.with_scene_span_named(span_id, emit_pressure_step)?;
                    } else {
                        emit_pressure_step(emitter)?;
                    }
                }
                Ok(())
            },
        )?;
        let stem = format!("{}_h{hart}", context.label_stem);
        emitter
            .pair_join(
                join[hart],
                join[peer],
                context.control_words[hart],
                context.control_words[peer],
                &stem,
            )
            .map_err(emit_error)?;
        // After the join both words of the line are final: the peer's own write
        // and this hart's are both visible, so the joined read is single-valued.
        emitter
            .load_at(registers.result, width, false, word[hart])
            .map_err(emit_error)?;
        emitter
            .load_at(registers.accumulator, width, false, word[peer])
            .map_err(emit_error)?;
        // V10 makes the post-JOIN peer-owned word a live ordinary input. The
        // first request-supported operation consumes that exact load result;
        // further budgeted steps recur through their preceding GPR version.
        // This stays after the byte-ownership window and does not add memory
        // traffic or ordering to the false-sharing core.
        if let Some(operations) = peer_consumers.as_mut() {
            for step in 0..context.spec.body_length {
                let operation = operations.next(&mut peer_consumer_rng);
                let source = if step == 0 {
                    registers.accumulator
                } else {
                    registers.result
                };
                let span_id = format!(
                    "{}{}",
                    super::super::emitter::FALSE_SHARING_PEER_CONSUMER_SPAN_PREFIX,
                    step
                );
                emitter.with_scene_span_named(span_id, |emitter| {
                    super::reg::emit_operation_in_slot(
                        emitter,
                        &mut peer_consumer_rng,
                        &operation,
                        registers.result,
                        source,
                        registers.accumulator,
                        super::reg::AluSlotContract::LeftInput,
                    )
                })?;
            }
        }

        poll_sites.push(PollSite {
            hart: hart as u32,
            offset: join[peer],
            width_bytes: WORD_BYTES,
            published_value: 1,
        });
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, poll_sites, ByteSet::new())
}

/// A warm read of one word, an internal join, then a handoff in each direction
/// over that same word.
///
/// The manual's S08. Both harts first read `X`, which hart 0 initialized to
/// zero, so both warm reads are zero; then they join, which is what keeps a
/// fast hart from overwriting `X` while the slow hart is still warming. Hart 0
/// publishes its locally computed accumulator; hart 1 consumes that payload,
/// folds it into its own accumulator and publishes the response; hart 0 then
/// consumes the response. Both directions use the same word, so this is a
/// genuine producer/consumer round trip rather than a second outbox.
fn warm_handoff(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    if hart_count != 2 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the warm handoff is defined for exactly two harts".to_string(),
        ));
    }
    if context.control_words.len() < 4 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the warm handoff needs two join words and two publish words".to_string(),
        ));
    }
    let rw_base = context.shared_rw_base;
    // One word, written once by each hart in request/response order.
    let x = rw_base;
    let mut resource_allocator = FragmentResourceAllocator::new(&context.spec.resources)
        .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
    resource_allocator
        .reserve_bytes(
            FragmentMemoryRole::SharedReadWrite,
            "s08-warm-handoff-payload",
            &context.spec.resources.shared_rw_mem.object_id,
            ByteRange::new(x, u64::from(WORD_BYTES)),
        )
        .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
    let join = [
        context.control_offset(context.control_words[0]),
        context.control_offset(context.control_words[1]),
    ];
    let flag = [
        context.control_offset(context.control_words[2]),
        context.control_offset(context.control_words[3]),
    ];

    let mut emitters = Vec::with_capacity(2);
    let mut poll_sites = Vec::new();
    for hart in 0..2usize {
        let peer = 1 - hart;
        let mut emitter = emitter_for(hart as u32, context);
        let mut operation_rng = context.rng_for_slot_compatible(
            hart as u32,
            0x5741_524d_5041_5900,
            0,
            0x5741_524d_5041_5900 ^ hart as u64,
        );
        let mut producer_rng = context.rng_for_slot_compatible(
            hart as u32,
            0x5741_524d_5052_4f44,
            0,
            0x5741_524d_5052_4f44 ^ hart as u64,
        );
        let registers = emitter.registers;
        let mut peer_operation_history = None;
        // Hart 0 owns the initial zero; both warm reads below are defined by it.
        if hart == 0 {
            store_constant(&mut emitter, registers.value, 0, WORD_BYTES, x)?;
        }
        super::ready(&mut emitter, context)?;
        emitter.with_scene_span("prelude-work", |emitter| {
            // The outer named span is S08's logical warmup slot. Emit its
            // instructions without nesting the generic dataflow-prelude span;
            // scenario slot policy assigns this named S08 slot to DATAFLOW.
            ordinary_prelude_body(emitter, context, 0x5741_524d_414c_5500)
        })?;
        let join_stem = format!("{}_h{hart}_warm_join", context.label_stem);

        // Warm read of the word before the join: both harts observe zero.
        emitter.with_scene_span("warm-read", |emitter| {
            emitter
                .load_at(registers.result, WORD_BYTES, false, x)
                .map_err(emit_error)
        })?;
        if hart == 0 {
            let mut producer_history = peer_operation_history.clone();
            let stream_checkpoint = context.random_stream_checkpoint();
            let producer_result = context.with_randomized_slot_using_rng(
                &mut emitter,
                "request-producer",
                &mut producer_rng,
                stream_checkpoint,
                &mut producer_history,
                |emitter, producer_rng, history| {
                emit_peer_payload_chain(
                    context,
                    emitter,
                    producer_rng,
                    registers.accumulator,
                    registers.accumulator,
                    registers.result,
                    history,
                )
                },
            );
            peer_operation_history = producer_history;
            producer_result?;
        } else {
            let mut producer_history = peer_operation_history.clone();
            let stream_checkpoint = context.random_stream_checkpoint();
            let producer_result = context.with_randomized_slot_using_rng(
                &mut emitter,
                "warm-accumulator",
                &mut producer_rng,
                stream_checkpoint,
                &mut producer_history,
                |emitter, producer_rng, history| {
                emit_peer_payload_chain(
                    context,
                    emitter,
                    producer_rng,
                    registers.accumulator,
                    registers.accumulator,
                    registers.result,
                    history,
                )
                },
            );
            peer_operation_history = producer_history;
            producer_result?;
        }
        // The join orders the warm reads before any later write to X.
        emitter.with_scene_span("warm-join", |emitter| {
            emitter
                .s08_warm_handoff_join(
                    join[hart],
                    join[peer],
                    context.control_words[hart],
                    context.control_words[peer],
                    &join_stem,
                )
                .map_err(emit_error)
        })?;

        if hart == 0 {
            let handoff_stem = format!("{}_h{hart}_warm_handoff", context.label_stem);
            // Publish the actual locally computed payload and keep it frozen
            // until hart 1 has consumed it.
            emitter.with_scene_span("request-publish", |emitter| {
                emitter
                    .store_at(registers.accumulator, WORD_BYTES, x)
                    .map_err(emit_error)?;
                emitter
                    .publish_flag(flag[0], context.control_words[2], context.control_words[3])
                    .map_err(emit_error)
            })?;
            emit_post_publish_independent_work_slot(
                context,
                &mut emitter,
                "request-independent-work",
                0x5330_3850_4f53_5400,
            )?;
            // Wait for the reverse publication and read the same word back.
            emitter.with_scene_span("response-acquire", |emitter| {
                emitter
                    .wait_flag(
                        flag[1],
                        context.control_words[2],
                        context.control_words[3],
                        &handoff_stem,
                    )
                    .map_err(emit_error)?;
                emitter
                    .load_at(registers.result, WORD_BYTES, false, x)
                    .map_err(emit_error)
            })?;
            let mut response_history = peer_operation_history.clone();
            let stream_checkpoint = context.random_stream_checkpoint();
            let response_result = context.with_randomized_slot_using_rng(
                &mut emitter,
                "response-consumer",
                &mut operation_rng,
                stream_checkpoint,
                &mut response_history,
                |emitter, operation_rng, history| {
                emit_peer_payload_consumer(
                    context,
                    emitter,
                    operation_rng,
                    registers.accumulator,
                    registers.result,
                    history,
                )
                },
            );
            peer_operation_history = response_history;
            response_result?;
            poll_sites.push(PollSite {
                hart: 0,
                offset: flag[1],
                width_bytes: WORD_BYTES,
                published_value: 1,
            });
        } else {
            let handoff_stem = format!("{}_h{hart}_warm_handoff", context.label_stem);
            // Wait for the request, then consume it in a randomized operation.
            emitter.with_scene_span("request-acquire", |emitter| {
                emitter
                    .wait_flag(
                        flag[0],
                        context.control_words[3],
                        context.control_words[2],
                        &handoff_stem,
                    )
                    .map_err(emit_error)?;
                emitter
                    .load_at(registers.result, WORD_BYTES, false, x)
                    .map_err(emit_error)
            })?;
            let mut request_history = peer_operation_history.clone();
            let stream_checkpoint = context.random_stream_checkpoint();
            let request_result = context.with_randomized_slot_using_rng(
                &mut emitter,
                "request-consumer",
                &mut operation_rng,
                stream_checkpoint,
                &mut request_history,
                |emitter, operation_rng, history| {
                emit_peer_payload_consumer(
                    context,
                    emitter,
                    operation_rng,
                    registers.accumulator,
                    registers.result,
                    history,
                )
                },
            );
            peer_operation_history = request_history;
            request_result?;
            // Publish the computed response on the same word, only after the
            // request load and its ordinary consumer have completed.
            emitter.with_scene_span("response-publish", |emitter| {
                emitter
                    .store_at(registers.accumulator, WORD_BYTES, x)
                    .map_err(emit_error)?;
                emitter
                    .publish_flag(flag[1], context.control_words[3], context.control_words[2])
                    .map_err(emit_error)
            })?;
            emit_post_publish_independent_work_slot(
                context,
                &mut emitter,
                "response-independent-work",
                0x5330_3850_4f53_5400,
            )?;
            poll_sites.push(PollSite {
                hart: 1,
                offset: flag[0],
                width_bytes: WORD_BYTES,
                published_value: 1,
            });
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, poll_sites, ByteSet::new())
}

/// Consume a published peer payload through a real two-source dataflow chain.
///
/// Every randomized step reads the acquired peer payload and the prior local
/// accumulator version, so the cross-hart value remains live through the
/// complete chain. The last selected opcode is carried between request and
/// response stages to avoid a redundant stage-boundary repeat when another
/// request-supported operation exists. At a zero/off randomization budget
/// retain the original fixed `add`.
fn emit_peer_payload_consumer(
    context: &FragmentBuildContext<'_>,
    emitter: &mut super::HartEmitter,
    rng: &mut super::SplitMix64,
    destination: u8,
    peer_payload: u8,
    previous_operation: &mut Option<String>,
) -> Result<(), FragmentValidationError> {
    emit_peer_payload_chain(
        context,
        emitter,
        rng,
        destination,
        destination,
        peer_payload,
        previous_operation,
    )
}

/// Build a producer or consumer chain that keeps both inputs live at every
/// step. In `warm-handoff`, the producer uses the local warm-read value; after
/// publication the consumer uses the acquired peer payload. The same
/// request-derived domain therefore supplies real opcode diversity on both
/// sides of the handoff without changing the fixed message protocol.
fn emit_peer_payload_chain(
    context: &FragmentBuildContext<'_>,
    emitter: &mut super::HartEmitter,
    rng: &mut super::SplitMix64,
    destination: u8,
    accumulator: u8,
    peer_value: u8,
    previous_operation: &mut Option<String>,
) -> Result<(), FragmentValidationError> {
    let plan = plan_peer_payload_consumer(context.request, context.spec)
        .map_err(FragmentValidationError::Request)?;
    if let Some(plan) = plan {
        let mut operation_order = plan.opcode_domain.clone();
        let mut legacy_previous_operation = None;
        let previous_operation = if context
            .spec
            .rng_scheme
            .uses_register_alias_diversification()
        {
            previous_operation
        } else {
            &mut legacy_previous_operation
        };
        for step in 0..plan.operation_budget {
            if step % operation_order.len() == 0 {
                for index in (1..operation_order.len()).rev() {
                    let other = rng.index(index + 1);
                    operation_order.swap(index, other);
                }
                if operation_order.len() > 1
                    && previous_operation.as_deref() == operation_order.first().map(String::as_str)
                {
                    if context
                        .spec
                        .rng_scheme
                        .uses_register_alias_diversification()
                    {
                        if let Some(distinct) = operation_order.iter().position(|candidate| {
                            Some(candidate.as_str()) != previous_operation.as_deref()
                        }) {
                            operation_order.swap(0, distinct);
                        }
                    } else {
                        operation_order.rotate_left(1);
                    }
                }
            }
            let operation = &operation_order[step % operation_order.len()];
            super::reg::emit_library_generated_integer_operation_in_slot(
                context,
                emitter,
                rng,
                operation,
                destination,
                &[accumulator, peer_value],
                super::reg::AluSlotContract::BothInputs,
            )?;
            *previous_operation = Some(operation.clone());
        }
        return Ok(());
    }

    emitter
        .alu("add", destination, accumulator, peer_value)
        .map_err(emit_error)
}

/// Run one local, request-supported ALU operation after publishing a payload.
/// It writes only the local accumulator; the published memory word and all
/// control objects stay untouched while the peer consumes the snapshot.
fn emit_post_publish_independent_work_slot(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    span_id: &'static str,
    salt: u64,
) -> Result<(), FragmentValidationError> {
    if !context.randomization_enabled()
        || context.spec.body_length == 0
        || !super::reg::has_positive_weight_operation_for_slot(
            context,
            super::reg::AluSlotContract::LeftInput,
        )
    {
        return emitter.with_scene_span(span_id, |_| Ok(()));
    }

    let hart = emitter.hart;
    context.with_randomized_slot(
        emitter,
        span_id,
        hart,
        salt,
        0,
        salt ^ u64::from(hart),
        &mut (),
        |emitter, rng, _| {
            emit_post_publish_independent_work_with_rng(context, emitter, rng)
        },
    )
}

fn emit_post_publish_independent_work_with_rng(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    rng: &mut super::SplitMix64,
) -> Result<(), FragmentValidationError> {
    let mut operations = super::reg::AluOperationCycle::new(context, rng)?;
    let operation = operations.next(rng);
    let registers = emitter.registers;
    // Turn this safe post-publication slot into a genuine bounded dataflow
    // chain. Every step reads the prior local accumulator version and the
    // already-computed local value; it cannot change the frozen outbox or any
    // poll input. The enclosing scene span remains one independent-work stage,
    // and the composer accounts for every emitted instruction when packing
    // the complete fragment under the per-hart machine-code budget.
    let body_length = context.core_body_iterations();
    for step in 0..body_length {
        let operation = if step == 0 {
            operation.clone()
        } else {
            operations.next(rng)
        };
        super::reg::emit_operation(
            emitter,
            rng,
            &operation,
            registers.accumulator,
            registers.accumulator,
            registers.value,
            false,
        )?;
    }
    Ok(())
}

/// Hart 1 publishes `X` first, then keeps finite pressure on the other word of
/// the same line; hart 0 waits for `X` and then issues ordinary same-width
/// reads of it.
///
/// The reads are not a fence: nothing between the wait and them orders them
/// beyond the observation itself. `X` has one writer and one published value,
/// so every post-wait read is an ordinary comparable load of that value. The
/// pressure word `Y` is initialized before READY and only ever written by hart
/// 1, so no read of it races.
fn coherence_read(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    if hart_count != 2 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the coherence read shape is defined for exactly two harts".to_string(),
        ));
    }
    let body_length = context.spec.body_length;
    // X and Y occupy adjacent eight-byte slots, covering separate words of
    // the line while X itself is always accessed at the poll's four-byte width.
    let (fixed_x, y) = message_words(context);
    let randomized_x_enabled = context.randomization_enabled()
        && body_length > 0
        && context.spec.rng_scheme.uses_isolated_v27_behavior();
    // This is a pair-wide choice. Deriving a hart-specific stream here would
    // let H0 poll/read a different word from H1's single publication store.
    // The dedicated shared stream is opened only for the new descriptor gate;
    // all old, Off, and zero-budget requests retain the historical address.
    let x = if randomized_x_enabled {
        let mut address_rng = context.rng_for_shared_slot_compatible(
            RNG_SLOT_S09_CORR_SHARED_ADDRESS,
            0,
            RNG_SLOT_S09_CORR_SHARED_ADDRESS,
        );
        fixed_x + 4 * address_rng.index(2) as u64
    } else {
        fixed_x
    };
    let mut emitters = Vec::with_capacity(2);
    let mut poll_sites = Vec::new();
    for hart in 0..2usize {
        let mut emitter = emitter_for(hart as u32, context);
        let mut rng = context.rng_for_slot_compatible(
            hart as u32,
            0x434f_5252_0000,
            0,
            0x434f_5252_0000 ^ hart as u64,
        );
        let registers = emitter.registers;
        if hart == 0 {
            if randomized_x_enabled {
                // Initialize the complete candidate set before READY. Both
                // aligned words begin at zero, so a successful poll of one
                // cannot be satisfied by an uninitialized alternative.
                store_constant(&mut emitter, registers.value, 0, WORD_BYTES, fixed_x)?;
                store_constant(
                    &mut emitter,
                    registers.value,
                    0,
                    WORD_BYTES,
                    fixed_x + u64::from(WORD_BYTES),
                )?;
            } else {
                store_constant(&mut emitter, registers.value, 0, WORD_BYTES, x)?;
            }
            store_constant(&mut emitter, registers.value, 0, WORD_BYTES, y)?;
        }
        super::ready(&mut emitter, context)?;

        // The randomized CoRR case needs ordinary work outside the observed
        // same-address load window. Keep its inputs in the value/accumulator
        // pair; the prelude cannot touch X, the poll state, or the load result.
        // Preserve the historical fixed stream when randomization is off or
        // this instance receives a zero BODY budget.
        if context.randomization_enabled() && context.spec.body_length > 0 {
            ordinary_prelude(&mut emitter, context, 0x434f_5252_414c_5500)?;
        }

        if hart == 0 {
            let stem = format!("{}_h0", context.label_stem);
            emitter.wait_raw(x, &stem).map_err(emit_error)?;
            // The independent delay chain must not consume the preceding
            // ordinary X load. Its final self-xor is numerically zero, so the
            // address remains X without testing a load-to-address dependency
            // in place of the intended same-address CoRR relation.
            // One traversal is part of the fixed CoRR relation; the budget
            // adds only repeated relation/pressure traversals.
            for _ in 0..body_length.max(1) {
                emitter
                    .load_at(registers.result, WORD_BYTES, false, x)
                    .map_err(emit_error)?;
                emitter
                    .li(registers.counter, 1024 + (rng.constant() & 0x3ff), None)
                    .map_err(emit_error)?;
                if context
                    .request
                    .alu_ops
                    .iter()
                    .any(|operation| operation == "divu")
                {
                    emitter.li(registers.value, 2, None).map_err(emit_error)?;
                    emitter
                        .alu(
                            "divu",
                            registers.counter,
                            registers.counter,
                            registers.value,
                        )
                        .map_err(emit_error)?;
                } else {
                    emitter
                        .alu_imm("srli", registers.counter, registers.counter, 1)
                        .map_err(emit_error)?;
                    emitter
                        .alu_imm("addi", registers.counter, registers.counter, 7)
                        .map_err(emit_error)?;
                }
                emitter
                    .alu(
                        "xor",
                        registers.scratch,
                        registers.counter,
                        registers.counter,
                    )
                    .map_err(emit_error)?;
                emitter.byte_address_at(x).map_err(emit_error)?;
                emitter
                    .alu(
                        "add",
                        registers.address,
                        registers.address,
                        registers.scratch,
                    )
                    .map_err(emit_error)?;
                emitter
                    .load(registers.result, WORD_BYTES, false, x, false)
                    .map_err(emit_error)?;
                emitter
                    .alu(
                        "add",
                        registers.accumulator,
                        registers.accumulator,
                        registers.result,
                    )
                    .map_err(emit_error)?;
            }
            // Keep the CoRR observation window above unchanged: all ordinary
            // loads still access X at the same width and address, with no
            // inserted memory operation or ordering instruction. Once that
            // protected sequence has completed, let a bounded request-backed
            // GPR chain consume its final ordinary load result. The first
            // operation reads `result`; every later operation reads and
            // updates the preceding accumulator version.
            emit_ordered_load_result_consumer(
                context,
                &mut emitter,
                "s09-corr-consumer",
                0x434f_5252_434f_4e53,
                registers.result,
            )?;
            poll_sites.push(PollSite {
                hart: 0,
                offset: x,
                width_bytes: WORD_BYTES,
                published_value: 1,
            });
        } else {
            // The single publication of X comes first; only then does the hart
            // keep finite, hart-private pressure on the other word of the line.
            if corr_publish_producer_enabled(context) {
                let mut producer_rng = context.rng_for_slot_compatible(
                    hart as u32,
                    0x434f_5252_5052_4f44,
                    0,
                    0x434f_5252_5052_4f44 ^ hart as u64,
                );
                let operation_domain = corr_publish_operation_domain(context);
                emitter.with_scene_span_rng(
                    "s09-corr-publish-producer",
                    &mut producer_rng,
                    |emitter, producer_rng| {
                        for _ in 0..context.spec.body_length {
                            let operation = operation_domain
                                .get(producer_rng.index(operation_domain.len()))
                                .expect("eligible CoRR producer has a nonempty opcode domain")
                                .clone();
                            super::reg::emit_operation_in_slot(
                                emitter,
                                producer_rng,
                                &operation,
                                registers.value,
                                registers.value,
                                registers.accumulator,
                                super::reg::AluSlotContract::LeftInput,
                            )?;
                        }
                        // Retain the invariant publication value while making
                        // it depend on the complete randomized ALU chain.
                        emitter
                            .alu("xor", registers.value, registers.value, registers.value)
                            .map_err(emit_error)?;
                        emitter
                            .alu_imm("ori", registers.value, registers.value, 1)
                            .map_err(emit_error)
                    },
                )?;
                emitter
                    .store_at(registers.value, WORD_BYTES, x)
                    .map_err(emit_error)?;
            } else {
                store_constant(&mut emitter, registers.value, 1, WORD_BYTES, x)?;
            }
            for _ in 0..body_length {
                store_constant(&mut emitter, registers.value, rng.constant(), WORD_BYTES, y)?;
                emitter
                    .alu_imm("addi", registers.counter, registers.counter, 1)
                    .map_err(emit_error)?;
            }
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, poll_sites, ByteSet::new())
}

/// Hart 0's store to `Y` data-depends on its ordinary load of `X`.
///
/// The load of `X` races with hart 1's write of `X`, so its value is a normal
/// comparable observation and stays in the ordinary result register. The fold
/// to one (`xor TEMP, result, result` then `or TEMP, TEMP, 1`) also reads that
/// observation, so the store to `Y` data-depends on the load while the value it
/// writes is deterministic. Hart 1 waits for `Y`, fences, and writes `X`. Hart
/// 0's data-dependency edge is the whole shape: no fence is emitted inside it.
fn data_dependency_cycle(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let (x, y) = message_words(context);
    let producer_ops = ordered_dependency_producer_domain(context);
    let zero_fold_domain = ppo13_zero_fold_operation_domain(context);
    let emit_random_producer = context.spec.rng_scheme.uses_isolated_v21_or_later_behavior()
        && context.randomization_enabled()
        && context.spec.body_length > 0
        && !producer_ops.is_empty();
    let randomize_zero_fold = context.spec.rng_scheme.uses_isolated_v26_or_later_behavior()
        && context.randomization_enabled()
        && context.spec.body_length > 0
        && !zero_fold_domain.is_empty();
    let mut emitters = Vec::with_capacity(2);
    let mut poll_sites = Vec::new();
    for hart in 0..2usize {
        let mut emitter = emitter_for(hart as u32, context);
        let registers = emitter.registers;
        if hart == 0 {
            store_constant(&mut emitter, registers.value, 0, WORD_BYTES, x)?;
            store_constant(&mut emitter, registers.value, 0, WORD_BYTES, y)?;
        }
        super::ready(&mut emitter, context)?;
        ordinary_prelude(&mut emitter, context, 0x4441_5441_414c_5500)?;

        if hart == 0 {
            // The raced load is an ordinary comparable result and stays
            // observable in `result`; the fold happens in a TEMP so the
            // dependency survives without overwriting it.
            emitter
                .load_at(registers.result, WORD_BYTES, true, x)
                .map_err(emit_error)?;
            // V21 inserts a request-supported ordinary GPR recurrence after
            // the raced load, then folds its last version to the same fixed
            // publication value. The load remains the recurrence's first
            // input and the protected load->fold->store syntax is preserved.
            let mut producer_rng = context.rng_for_slot_compatible(
                hart as u32,
                RNG_SLOT_S10_DATA_DEPENDENCY_PRODUCER,
                0,
                RNG_SLOT_S10_DATA_DEPENDENCY_PRODUCER,
            );
            emitter.with_scene_span_rng(
                S10_DATA_DEPENDENCY_PRODUCER_SPAN_ID,
                &mut producer_rng,
                |emitter, rng| {
                    if emit_random_producer {
                        for step in 0..context.spec.body_length {
                            let operation = rng.pick(&producer_ops).clone();
                            let input = if step == 0 {
                                registers.result
                            } else {
                                registers.accumulator
                            };
                            emitter.with_scene_span(
                                S10_DATA_DEPENDENCY_PRODUCER_STEP_SPAN_ID,
                                |emitter| {
                                    super::reg::emit_operation_in_slot(
                                        emitter,
                                        rng,
                                        &operation,
                                        registers.accumulator,
                                        input,
                                        registers.value,
                                        super::reg::AluSlotContract::LeftInput,
                                    )
                                },
                            )?;
                        }
                    }
                    Ok(())
                },
            )?;
            let fold_input = if emit_random_producer {
                registers.accumulator
            } else {
                registers.result
            };
            // Fold the exact load/producer version to zero in a TEMP, then
            // retain the fixed OR-to-one and Y-store core. V26 selects only
            // request-supported forms whose admitted input shape proves zero.
            if randomize_zero_fold {
                let mut fold_rng = context.rng_for_slot_compatible(
                    0,
                    RNG_SLOT_S10_DATA_DEPENDENCY_ZERO_FOLD,
                    0,
                    RNG_SLOT_S10_DATA_DEPENDENCY_ZERO_FOLD,
                );
                emitter.with_scene_span_rng(
                    S10_DATA_DEPENDENCY_ZERO_FOLD_SPAN_ID,
                    &mut fold_rng,
                    |emitter, fold_rng| {
                        let operation = fold_rng.pick(&zero_fold_domain);
                        emit_ppo13_zero_fold_operation(
                            emitter,
                            operation,
                            registers.scratch,
                            fold_input,
                        )
                    },
                )?;
            } else {
                // Preserve the fixed XOR core for old descriptors, disabled
                // randomization, zero budgets, or an empty legal input domain.
                emitter
                    .alu("xor", registers.scratch, fold_input, fold_input)
                    .map_err(emit_error)?;
            }
            emitter
                .alu_imm("ori", registers.scratch, registers.scratch, 1)
                .map_err(emit_error)?;
            emitter
                .store_at(registers.scratch, WORD_BYTES, y)
                .map_err(emit_error)?;
            // Keep the S10 load→TEMP-fold→store data-dependency skeleton
            // contiguous. The separately sealed consumer slot is checked
            // against the actual load and store versions during Scene
            // materialization; its per-operation spans let that checker
            // verify every recurrence edge without trusting the builder.
            emit_ordered_load_result_consumer(
                context,
                &mut emitter,
                "s10-load-consumer",
                0x4441_5441_434f_4e53,
                registers.result,
            )?;
        } else {
            let stem = format!("{}_h1", context.label_stem);
            poll_sites.push(observe_y(&mut emitter, x, y, &stem)?);
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, poll_sites, ByteSet::new())
}

/// Hart 0's store to `Y` control-depends on its ordinary load of `X`.
///
/// The fixed store payload is established before the load, then the load's
/// result optionally flows through a V21 ordinary-GPR recurrence into the
/// branch condition. The branch chooses between two equivalent one-shot Y
/// publications, so the peer's wait remains live while the selected store is
/// genuinely control-dependent on X.
fn control_dependency_cycle(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let (x, y) = message_words(context);
    let producer_ops = ordered_dependency_producer_domain(context);
    let emit_random_producer = context.spec.rng_scheme.uses_isolated_v21_or_later_behavior()
        && context.randomization_enabled()
        && context.spec.body_length > 0
        && !producer_ops.is_empty();
    let mut emitters = Vec::with_capacity(2);
    let mut poll_sites = Vec::new();
    for hart in 0..2usize {
        let mut emitter = emitter_for(hart as u32, context);
        let registers = emitter.registers;
        if hart == 0 {
            store_constant(&mut emitter, registers.value, 0, WORD_BYTES, x)?;
            store_constant(&mut emitter, registers.value, 0, WORD_BYTES, y)?;
        }
        super::ready(&mut emitter, context)?;
        ordinary_prelude(&mut emitter, context, 0x4354_524c_414c_5500)?;

        if hart == 0 {
            // The value the store writes is fixed before the load, so the load
            // can only control the path to the publication. V21 adds an
            // ordinary-GPR chain after the load; its final value becomes the
            // branch condition and makes the data-to-control edge visible.
            emitter.li(registers.value, 1, None).map_err(emit_error)?;
            emitter
                .load_at(registers.result, WORD_BYTES, true, x)
                .map_err(emit_error)?;
            let mut producer_rng = context.rng_for_slot_compatible(
                hart as u32,
                RNG_SLOT_S11_CONTROL_DEPENDENCY_PRODUCER,
                0,
                RNG_SLOT_S11_CONTROL_DEPENDENCY_PRODUCER,
            );
            emitter.with_scene_span_rng(
                S11_CONTROL_DEPENDENCY_PRODUCER_SPAN_ID,
                &mut producer_rng,
                |emitter, rng| {
                    if emit_random_producer {
                        for step in 0..context.spec.body_length {
                            let operation = rng.pick(&producer_ops).clone();
                            let input = if step == 0 {
                                registers.result
                            } else {
                                registers.accumulator
                            };
                            emitter.with_scene_span(
                                S11_CONTROL_DEPENDENCY_PRODUCER_STEP_SPAN_ID,
                                |emitter| {
                                    super::reg::emit_operation_in_slot(
                                        emitter,
                                        rng,
                                        &operation,
                                        registers.accumulator,
                                        input,
                                        registers.value,
                                        super::reg::AluSlotContract::LeftInput,
                                    )
                                },
                            )?;
                        }
                    }
                    Ok(())
                },
            )?;
            // Each branch arm publishes the same fixed payload. The taken
            // branch targets a distinct store, while fall-through reaches the
            // other store and jumps over the taken arm. This keeps the peer's
            // one-shot Y wait live on both paths and makes each publication
            // instruction genuinely control-dependent on the X load (or its
            // sealed V21 producer chain).
            let nonzero_store = format!("{}_h0_ctrl_nonzero", context.label_stem);
            let store_join = format!("{}_h0_ctrl_join", context.label_stem);
            let branch_source = if emit_random_producer {
                registers.accumulator
            } else {
                registers.result
            };
            emitter.branch_not_zero(branch_source, nonzero_store.clone());
            emitter
                .store_at(registers.value, WORD_BYTES, y)
                .map_err(emit_error)?;
            emitter.jump(store_join.clone());
            emitter.label(nonzero_store);
            emitter
                .store_at(registers.value, WORD_BYTES, y)
                .map_err(emit_error)?;
            emitter.label(store_join);
            // Preserve the control-dependency skeleton through its fixed
            // store. Only after that architectural event, make the value
            // written by the store feed an ordinary-GPR recurrence. The
            // separate span lets Scene materialization prove that this is the
            // exact store-data version and that every later step consumes the
            // immediately preceding accumulator version.
            emit_s11_store_payload_consumer(context, &mut emitter)?;
            // Keep the control-dependency window above intact. This sealed
            // post-store slot consumes the load value and carries each
            // accumulator version forward, with emitted evidence checked by
            // Scene materialization.
            emit_ordered_load_result_consumer(
                context,
                &mut emitter,
                "s11-load-consumer",
                0x4354_524c_434f_4e53,
                registers.result,
            )?;
        } else {
            let stem = format!("{}_h1", context.label_stem);
            poll_sites.push(observe_y(&mut emitter, x, y, &stem)?);
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, poll_sites, ByteSet::new())
}

/// Only direct catalog-derived operations with a real GPR input can enter the
/// S10/S11 recurrence. Focused forms that need operand adapters and immediate-
/// only constructors stay outside these sealed dependency windows.
fn ordered_dependency_producer_domain(context: &FragmentBuildContext<'_>) -> Vec<String> {
    context
        .request
        .alu_ops
        .iter()
        .filter(|operation| {
            context.request.supports_instruction(operation)
                && context
                    .spec
                    .opcode_weights
                    .get(*operation)
                    .copied()
                    .unwrap_or(1.0)
                    > 0.0
                && integer_alu_shape(operation, context.request.xlen)
                    .is_some_and(|shape| !matches!(shape, IntegerAluShape::ImmediateOnly { .. }))
        })
        .cloned()
        .collect()
}

/// Consume the S11 core store's ordinary payload after the protected
/// load→branch→store window. Only direct, request-supported GPR ALU forms are
/// admitted so each recorded step is one inspectable architectural operation.
/// The evidence spans are present even for descriptors that preserve the
/// legacy empty-slot behavior.
fn emit_s11_store_payload_consumer(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
) -> Result<(), FragmentValidationError> {
    const RNG_SLOT: u64 = 0x5331_315f_5354_4f52;
    let direct_operations = context
        .request
        .alu_ops
        .iter()
        .filter(|operation| {
            context.request.supports_instruction(operation)
                && context
                    .spec
                    .opcode_weights
                    .get(*operation)
                    .copied()
                    .unwrap_or(1.0)
                    > 0.0
                && integer_alu_shape(operation, context.request.xlen)
                    .is_some_and(|shape| !matches!(shape, IntegerAluShape::ImmediateOnly { .. }))
        })
        .cloned()
        .collect::<Vec<_>>();
    let enabled = context.spec.rng_scheme.uses_isolated_v14_behavior()
        && context.randomization_enabled()
        && context.spec.body_length > 0
        && !direct_operations.is_empty();
    let mut rng = context.rng_for_slot_compatible(0, RNG_SLOT, 0, RNG_SLOT);
    let registers = emitter.registers;
    emitter.with_scene_span_rng(
        ORDERED_SHARED_STORE_PAYLOAD_CONSUMER_SPAN_ID,
        &mut rng,
        |emitter, rng| {
            if !enabled {
                return Ok(());
            }
            for step in 0..context.spec.body_length {
                let operation = rng.pick(&direct_operations).clone();
                let input = if step == 0 {
                    registers.value
                } else {
                    registers.accumulator
                };
                emitter.with_scene_span(
                    ORDERED_SHARED_STORE_PAYLOAD_CONSUMER_STEP_SPAN_ID,
                    |emitter| {
                        super::reg::emit_operation_in_slot(
                            emitter,
                            rng,
                            &operation,
                            registers.accumulator,
                            input,
                            registers.value,
                            super::reg::AluSlotContract::LeftInput,
                        )
                    },
                )?;
            }
            Ok(())
        },
    )
}

/// Emit an optional ordinary-GPR chain after the fixed S09/S10/S11 observation
/// window or the S12 address-dependent Probe load. The outer span exists even
/// when randomization is off, the sampled budget is zero, or the request has
/// no admitted opcode; nested spans capture each requested operation.
fn emit_ordered_load_result_consumer(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    stage_id: &'static str,
    salt: u64,
    first_input: u8,
) -> Result<(), FragmentValidationError> {
    let registers = emitter.registers;
    let consumer_body_length = if stage_id == "s12-ppo13-consumer" {
        context
            .request
            .owner_random_body_reduction
            .filter(|reduction| {
                reduction.shape == OwnerRandomBodyReductionShape::S12Ppo13
                    && reduction.owner_instance_id == context.spec.instance_id
            })
            .map_or(context.spec.body_length, |reduction| reduction.body_length)
    } else {
        context.spec.body_length
    };
    let mut consumer_rng = context.rng_for_slot_compatible(0, salt, 0, salt);
    emitter.with_scene_span_rng(stage_id, &mut consumer_rng, |emitter, consumer_rng| {
        if context.randomization_enabled()
            && consumer_body_length > 0
            && super::reg::has_positive_weight_operation_for_slot(
                context,
                super::reg::AluSlotContract::LeftInput,
            )
        {
            let mut operations = super::reg::AluOperationCycle::for_slot(
                context,
                consumer_rng,
                super::reg::AluSlotContract::LeftInput,
            )?;
            for step in 0..consumer_body_length {
                let operation = operations.next(consumer_rng);
                let input = if step == 0 {
                    first_input
                } else {
                    registers.accumulator
                };
                emitter.with_scene_span(ORDERED_SHARED_LOAD_CONSUMER_STEP_SPAN_ID, |emitter| {
                    super::reg::emit_operation_in_slot(
                        emitter,
                        consumer_rng,
                        &operation,
                        registers.accumulator,
                        input,
                        registers.value,
                        super::reg::AluSlotContract::LeftInput,
                    )
                })?;
            }
        }
        Ok(())
    })
}

/// Hart 0's ordinary load of `X` is constrained only through the probe load
/// whose address it computes; the store to `Y` is independent of both.
///
/// The manual's S12 / PPO13. Hart 0 loads `X` into an ordinary comparable
/// result, folds that value to zero (using a request-constrained GPR operation
/// in the new isolated scheme, or the fixed `xor value, loaded, loaded` in the
/// compatibility path), computes the probe address as `probe + value`, and loads `Probe` through it. Probe is
/// initialized to 7 and never written, so the probe load is a fixed ordinary
/// value that nonetheless carries the address dependency on the `X` load. The
/// store to `Y` reads neither `X` nor the probe, so no ordering edge reaches it:
/// the PPO13 skeleton is what makes the `X` load read zero, not a missing edge.
fn ppo13(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let rw_base = context.shared_rw_base;
    let (x, y) = message_words(context);
    let probe = rw_base + 16;
    let zero_fold_domain = ppo13_zero_fold_operation_domain(context);
    let v34_producer_domain = ppo13_value_producer_operation_domain(context);
    let v34_chain_requested = context.spec.rng_scheme.uses_isolated_v34_behavior()
        && context.randomization_enabled()
        && context.request.body_length_range.max > 0
        && context.spec.body_length > 0;
    if v34_chain_requested
        && (context.spec.body_length < 2
            || v34_producer_domain.is_empty()
            || zero_fold_domain.is_empty())
    {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "S12 V34 requires a positive budget of at least two instructions, a supported deterministic producer ALU, and a supported zero-fold ALU".into(),
        ));
    }
    let randomized_zero_fold = context.spec.rng_scheme.uses_isolated_v17_behavior()
        && !v34_chain_requested
        && context.randomization_enabled()
        && !zero_fold_domain.is_empty();
    let mut emitters = Vec::with_capacity(2);
    let mut poll_sites = Vec::new();
    for hart in 0..2usize {
        let mut emitter = emitter_for(hart as u32, context);
        let registers = emitter.registers;
        if hart == 0 {
            store_constant(&mut emitter, registers.value, 0, WORD_BYTES, x)?;
            store_constant(&mut emitter, registers.value, 0, WORD_BYTES, y)?;
            store_constant(&mut emitter, registers.value, 7, WORD_BYTES, probe)?;
        }
        super::ready(&mut emitter, context)?;
        ordinary_prelude(&mut emitter, context, 0x5050_3133_414c_5500)?;

        if hart == 0 {
            // The raced load is an ordinary comparable result.
            emitter
                .load_at(registers.result, WORD_BYTES, true, x)
                .map_err(emit_error)?;
            if v34_chain_requested {
                let mut producer_rng = context.rng_for_slot_compatible(
                    0,
                    RNG_SLOT_S12_PPO13_PRODUCER_V34,
                    0,
                    RNG_SLOT_S12_PPO13_PRODUCER_V34,
                );
                emitter.with_scene_span_rng(
                    S12_PPO13_PRODUCER_V34_SPAN_ID,
                    &mut producer_rng,
                    |emitter, producer_rng| {
                        // One or more request-supported value producers are
                        // followed by a separately selected proven zero fold.
                        // The source register is kept live through each exact
                        // register version; only the final zero feeds Probe.
                        let maximum_producer_steps = context.spec.body_length.saturating_sub(1).min(3);
                        let producer_steps = 1 + producer_rng.index(maximum_producer_steps);
                        let mut source = registers.result;
                        for _ in 0..producer_steps {
                            let operation = producer_rng.pick(&v34_producer_domain);
                            emit_ppo13_value_producer_operation(
                                emitter,
                                operation,
                                registers.value,
                                source,
                            )?;
                            source = registers.value;
                        }
                        let operation = producer_rng.pick(&zero_fold_domain);
                        emit_ppo13_zero_fold_operation(
                            emitter,
                            operation,
                            registers.value,
                            registers.value,
                        )
                    },
                )?;
            } else if randomized_zero_fold {
                let mut fold_rng = context.rng_for_slot_compatible(
                    0,
                    RNG_SLOT_S12_PPO13_ZERO_FOLD,
                    0,
                    RNG_SLOT_S12_PPO13_ZERO_FOLD,
                );
                emitter.with_scene_span_rng(
                    S12_PPO13_ZERO_FOLD_SPAN_ID,
                    &mut fold_rng,
                    |emitter, fold_rng| {
                        let operation = fold_rng.pick(&zero_fold_domain);
                        emit_ppo13_zero_fold_operation(
                            emitter,
                            operation,
                            registers.value,
                            registers.result,
                        )
                    },
                )?;
            } else {
                // Keep the original fixed core for old descriptors, disabled
                // randomization, zero budget, and requests without a legal
                // positive-weight zero-fold operation.
                emitter
                    .alu("xor", registers.value, registers.result, registers.result)
                    .map_err(emit_error)?;
            }
            // Address dependency: the probe address is derived from the
            // observation through a value that is always zero, so the effective
            // address is fixed while the computation still reads the load.
            address_dependent_load_from_zero(
                &mut emitter,
                registers.value,
                registers.accumulator,
                probe,
            )?;
            // Consume the stable Probe load result without feeding the later
            // independent store to Y. This bounded recurrence starts from
            // Probe's ordinary load result and stays strictly after the PPO13
            // address edge and before Y, with no added memory access or
            // ordering operation.
            emit_ordered_load_result_consumer(
                context,
                &mut emitter,
                "s12-ppo13-consumer",
                0x5050_3133_434f_4e53,
                registers.accumulator,
            )?;
            store_constant(&mut emitter, registers.value, 1, WORD_BYTES, y)?;
        } else {
            let stem = format!("{}_h1", context.label_stem);
            poll_sites.push(observe_y(&mut emitter, x, y, &stem)?);
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, poll_sites, ByteSet::new())
}

/// A dependent store to `Z`, an ordinary read of that store, then the published
/// payload read through an address derived from the read-back.
///
/// The manual's S13 / PPO12. Hart 0 writes the data word and then publishes
/// `Msg` with a release. Hart 1 waits for `Msg`; the observed value is folded
/// to one in a TEMP, that constant is stored to `Z` (a store data-dependent on
/// the successful observation), and `Z` is read back through an independent
/// address. Only the data word's address depends on that ordinary read-back;
/// a direct flag-to-Z address dependency would bypass the PPO12 edge under
/// test. No write intervenes between the dependent store
/// and the read-back, not even a same-value one, so the read-back is proven to
/// read that store.
fn ppo12(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    if context.control_words.len() != 1 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "PPO12 needs one fresh one-shot message word".into(),
        ));
    }
    let rw_base = context.shared_rw_base;
    let data = rw_base;
    let msg = context.control_offset(context.control_words[0]);
    let z = rw_base + 8;
    let target_producer_ops = ppo12_target_producer_domain(context);
    let emit_target_producer = context.spec.rng_scheme.uses_isolated_v19_or_later_behavior()
        && context.randomization_enabled()
        && context.spec.body_length > 0
        && !target_producer_ops.is_empty();
    let mut emitters = Vec::with_capacity(2);
    let mut poll_sites = Vec::new();
    for hart in 0..2usize {
        let mut emitter = emitter_for(hart as u32, context);
        let mut rng = context.rng_for_slot_compatible(
            hart as u32,
            0x5050_4f31_3300,
            0,
            0x5050_4f31_3300 ^ hart as u64,
        );
        let registers = emitter.registers;
        if hart == 0 {
            store_constant(&mut emitter, registers.value, 0, WORD_BYTES, data)?;
        } else {
            store_constant(&mut emitter, registers.value, 0, WORD_BYTES, z)?;
        }
        super::ready(&mut emitter, context)?;
        ordinary_prelude(&mut emitter, context, 0x5050_3132_414c_5500)?;

        if hart == 0 {
            store_constant(
                &mut emitter,
                registers.value,
                rng.constant() | 1,
                WORD_BYTES,
                data,
            )?;
            emitter
                .publish_w(msg, context.control_words[0])
                .map_err(emit_error)?;
        } else {
            let stem = format!("{}_h1", context.label_stem);
            emitter.wait_raw(msg, &stem).map_err(emit_error)?;
            if emit_target_producer {
                // V19 adds a real request-constrained ordinary-GPR producer
                // before the old constant fold. The first producer consumes
                // the successful wait observation; each later operation
                // consumes the preceding ordinary GPR version. A separate
                // slot RNG leaves every older descriptor's stream unchanged.
                let producer_salt = RNG_SLOT_S13_PPO12_STORE_PRODUCER;
                let mut producer_rng = context.rng_for_slot_compatible(
                    hart as u32,
                    producer_salt,
                    0,
                    producer_salt ^ hart as u64,
                );
                emitter.with_scene_span_rng(
                    "s13-ppo12-producer",
                    &mut producer_rng,
                    |emitter, producer_rng| {
                    for step in 0..context.spec.body_length {
                        let operation = &target_producer_ops
                            [producer_rng.index(target_producer_ops.len())];
                        let source = if step == 0 {
                            registers.accumulator
                        } else {
                            registers.result
                        };
                        emitter.with_scene_span("s13-ppo12-producer-step", |emitter| {
                            super::reg::emit_operation_in_slot(
                                emitter,
                                producer_rng,
                                operation,
                                registers.result,
                                source,
                                registers.value,
                                super::reg::AluSlotContract::LeftInput,
                            )
                        })?;
                    }
                    Ok(())
                    },
                )?;
                // Fold both the ordinary producer and the successful poll to
                // zero before joining them and producing one. The poll's
                // TEMP value never reaches ordinary data; both required
                // syntactic dependencies still reach the unchanged Z-store
                // source register.
                emitter.with_scene_span("s13-ppo12-target-fold", |emitter| {
                    emitter
                        .alu("xor", registers.counter, registers.result, registers.result)
                        .map_err(emit_error)?;
                    emitter
                        .alu("xor", registers.scratch, registers.poll, registers.poll)
                        .map_err(emit_error)?;
                    emitter
                        .alu(
                            "add",
                            registers.counter,
                            registers.counter,
                            registers.scratch,
                        )
                        .map_err(emit_error)?;
                    emitter
                        .alu_imm("ori", registers.counter, registers.counter, 1)
                        .map_err(emit_error)
                })?;
            } else {
                // Compatibility path: fold the successful observation to the
                // constant one in a TEMP. Keep this exact sequence for older
                // descriptors, randomization-off, zero-budget, and requests
                // without a positive-weight direct ordinary-GPR ALU opcode.
                emitter
                    .alu("xor", registers.counter, registers.poll, registers.poll)
                    .map_err(emit_error)?;
                emitter
                    .alu_imm("ori", registers.counter, registers.counter, 1)
                    .map_err(emit_error)?;
            }
            // The dependent store; nothing overwrites Z before the read-back.
            emitter
                .store_at(registers.counter, WORD_BYTES, z)
                .map_err(emit_error)?;
            // Z's address must stay independent of the successful flag load;
            // otherwise a direct address edge would bypass the PPO12 under test.
            emitter
                .load_at(registers.result, WORD_BYTES, false, z)
                .map_err(emit_error)?;
            // The read-back value is one, so the data address is `data + 0`.
            address_dependent_load(&mut emitter, registers.result, registers.accumulator, data)?;
            // Keep the final protected load's ordinary result live in a
            // request-supported GPR operation after the PPO12 proof region.
            // This slot has no memory access and cannot alter the store-source
            // relation or either address dependency above.
            let salt = 0x5050_3132_434f_4e53;
            let mut consumer_rng =
                context.rng_for_slot_compatible(hart as u32, salt, 0, salt ^ hart as u64);
            emitter.with_scene_span_rng(
                "s13-ppo12-consumer",
                &mut consumer_rng,
                |emitter, consumer_rng| {
                if context.randomization_enabled()
                    && context.spec.body_length > 0
                    && super::reg::has_positive_weight_operation_for_slot(
                        context,
                        super::reg::AluSlotContract::LeftInput,
                    )
                {
                    let mut operations = super::reg::AluOperationCycle::for_slot(
                        context,
                        consumer_rng,
                        super::reg::AluSlotContract::LeftInput,
                    )?;
                    for _ in 0..context.spec.body_length {
                        let operation = operations.next(consumer_rng);
                        // The first step consumes the exact Data load result
                        // currently held in `accumulator`; each following
                        // step consumes the preceding accumulator version.
                        emitter.with_scene_span(
                            ORDERED_SHARED_LOAD_CONSUMER_STEP_SPAN_ID,
                            |emitter| {
                                super::reg::emit_operation_in_slot(
                                    emitter,
                                    consumer_rng,
                                    &operation,
                                    registers.accumulator,
                                    registers.accumulator,
                                    registers.value,
                                    super::reg::AluSlotContract::LeftInput,
                                )
                            },
                        )?;
                    }
                }
                Ok(())
                },
            )?;
            poll_sites.push(PollSite {
                hart: 1,
                offset: msg,
                width_bytes: WORD_BYTES,
                published_value: 1,
            });
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, poll_sites, ByteSet::new())
}

/// The S13 target producer intentionally accepts only direct, catalog-derived
/// ordinary integer ALU operations with an architectural source. Constrained
/// focused encodings that need operand-copy adapters stay outside this narrow
/// proof region.
fn ppo12_target_producer_domain(context: &FragmentBuildContext<'_>) -> Vec<String> {
    context
        .request
        .alu_ops
        .iter()
        .filter(|operation| {
            context.request.supports_instruction(operation)
                && context
                    .spec
                    .opcode_weights
                    .get(*operation)
                    .copied()
                    .unwrap_or(1.0)
                    > 0.0
                && integer_alu_shape(operation, context.request.xlen).is_some_and(|shape| {
                    !matches!(shape, IntegerAluShape::ImmediateOnly { .. })
                })
        })
        .cloned()
        .collect()
}

/// As [`ppo13`], but the consumer's dependent access is an atomic swap.
///
/// The manual's S14. After observing `Msg`, hart 1 performs an unordered
/// `amoswap` on `Z` (`0 -> 1`, no `aq`/`rl`) whose control edge comes from the
/// wait loop, then loads `Z` and reads the data word through an address derived
/// from that load. The swap's old value is an ordinary comparable result, so a
/// lost or duplicated swap is a value difference. Only selectable when the
/// configuration grants a four-byte atomic AMO.
fn control_amo(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    if !context.request.amo_width_bytes_domain.contains(&WORD_BYTES) {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the control-dependent AMO shape needs a four-byte atomic AMO".to_string(),
        ));
    }
    if context.control_words.len() != 1 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "the control-dependent AMO needs one fresh one-shot message word".into(),
        ));
    }
    let rw_base = context.shared_rw_base;
    let data = rw_base;
    let msg = context.control_offset(context.control_words[0]);
    let z = rw_base + 8;
    let mut emitters = Vec::with_capacity(2);
    let mut poll_sites = Vec::new();
    for hart in 0..2usize {
        let mut emitter = emitter_for(hart as u32, context);
        let mut rng = context.rng_for_slot_compatible(
            hart as u32,
            0x414d_4f00_0000,
            0,
            0x414d_4f00_0000 ^ hart as u64,
        );
        let registers = emitter.registers;
        if hart == 0 {
            store_constant(&mut emitter, registers.value, 0, WORD_BYTES, data)?;
        } else {
            store_constant(&mut emitter, registers.value, 0, WORD_BYTES, z)?;
        }
        super::ready(&mut emitter, context)?;
        ordinary_prelude(&mut emitter, context, 0x414d_4f43_414c_5500)?;

        if hart == 0 {
            store_constant(
                &mut emitter,
                registers.value,
                rng.constant() | 1,
                WORD_BYTES,
                data,
            )?;
            emitter
                .publish_w(msg, context.control_words[0])
                .map_err(emit_error)?;
        } else {
            let stem = format!("{}_h1", context.label_stem);
            emitter.wait_raw(msg, &stem).map_err(emit_error)?;
            // Unordered swap: the old value is zero on every serialization.
            emitter.byte_address_at(z).map_err(emit_error)?;
            let randomize_replacement = context.randomization_enabled()
                && context.spec.body_length > 0
                && context.spec.rng_scheme.uses_isolated_v25_behavior();
            let randomize_with_addi_producer = randomize_replacement
                && registers.accumulator != registers.address
                && registers.accumulator != registers.value
                && registers.accumulator != registers.result
                && context.request.alu_ops.iter().any(|operation| {
                    operation.eq_ignore_ascii_case("addi")
                        && context.request.supports_instruction(operation)
                        && context
                            .spec
                            .opcode_weights
                            .get(operation)
                            .copied()
                            .unwrap_or(1.0)
                            > 0.0
                });
            if randomize_with_addi_producer {
                let mut replacement_rng = context.rng_for_slot_compatible(
                    hart as u32,
                    RNG_SLOT_S14_AMO_REPLACEMENT,
                    0,
                    RNG_SLOT_S14_AMO_REPLACEMENT,
                );
                let seed = replacement_rng.index(S14_AMO_PRODUCER_SEED_LIMIT as usize) as u64;
                // The ordinary ADDI is the actual randomized operand
                // producer: a bounded random seed plus one guarantees a
                // nonzero AMOSWAP payload, while preserving the old-value
                // result (Z starts at zero) and all fixed memory relations.
                emitter
                    .li(registers.accumulator, seed, None)
                    .map_err(emit_error)?;
                emitter
                    .alu_imm("addi", registers.value, registers.accumulator, 1)
                    .map_err(emit_error)?;
            } else {
                let replacement = if randomize_replacement {
                    let mut replacement_rng = context.rng_for_slot_compatible(
                        hart as u32,
                        RNG_SLOT_S14_AMO_REPLACEMENT,
                        0,
                        RNG_SLOT_S14_AMO_REPLACEMENT,
                    );
                    S14_AMO_REPLACEMENT_INPUTS[
                        replacement_rng.index(S14_AMO_REPLACEMENT_INPUTS.len())
                    ]
                } else {
                    // Preserve the established S14 stream for old descriptors,
                    // randomization-off and zero-budget requests.
                    1
                };
                emitter
                    .li(registers.value, replacement, None)
                    .map_err(emit_error)?;
            }
            emitter
                .amo(
                    registers.result,
                    registers.value,
                    "swap",
                    WORD_BYTES,
                    "",
                    z,
                    false,
                )
                .map_err(emit_error)?;
            emitter
                .load_at(registers.accumulator, WORD_BYTES, false, z)
                .map_err(emit_error)?;
            address_dependent_load(&mut emitter, registers.accumulator, registers.value, data)?;
            // The final protected payload load and AMO old-value result feed a
            // local request-supported ALU chain only after the S14 dependency
            // window has ended. This adds no memory access or ordering edge.
            // The span is emitted even when empty so the independent Scene IR
            // checker can distinguish budget=0/off from a missing contract.
            let salt = 0x414d_4f00_434f_4e53;
            let mut consumer_rng =
                context.rng_for_slot_compatible(hart as u32, salt, 0, salt ^ hart as u64);
            emitter.with_scene_span_rng(
                "s14-amo-readback-consumer",
                &mut consumer_rng,
                |emitter, consumer_rng| {
                if context.randomization_enabled()
                    && context.spec.body_length > 0
                    && super::reg::has_positive_weight_operation_for_slot(
                        context,
                        super::reg::AluSlotContract::BothInputs,
                    )
                {
                    let mut both_input_operations = super::reg::AluOperationCycle::for_slot(
                        context,
                        consumer_rng,
                        super::reg::AluSlotContract::BothInputs,
                    )?;
                    let operation = both_input_operations.next(consumer_rng);
                    emitter.with_scene_span(
                        ORDERED_SHARED_LOAD_CONSUMER_STEP_SPAN_ID,
                        |emitter| {
                            super::reg::emit_operation_in_slot(
                                emitter,
                                consumer_rng,
                                &operation,
                                registers.accumulator,
                                registers.accumulator,
                                registers.result,
                                super::reg::AluSlotContract::BothInputs,
                            )
                        },
                    )?;

                    // The first operation consumes both the dependent payload
                    // and the AMO old value. Spend the remaining BODY budget
                    // on a recurrence over that new accumulator version.
                    let remaining = context.spec.body_length.saturating_sub(1);
                    if remaining > 0
                        && super::reg::has_positive_weight_operation_for_slot(
                            context,
                            super::reg::AluSlotContract::LeftInput,
                        )
                    {
                        let mut operations = super::reg::AluOperationCycle::for_slot(
                            context,
                            consumer_rng,
                            super::reg::AluSlotContract::LeftInput,
                        )?;
                        for _ in 0..remaining {
                            let operation = operations.next(consumer_rng);
                            emitter.with_scene_span(
                                ORDERED_SHARED_LOAD_CONSUMER_STEP_SPAN_ID,
                                |emitter| {
                                    super::reg::emit_operation_in_slot(
                                        emitter,
                                        consumer_rng,
                                        &operation,
                                        registers.accumulator,
                                        registers.accumulator,
                                        registers.result,
                                        super::reg::AluSlotContract::LeftInput,
                                    )
                                },
                            )?;
                        }
                    }
                }
                Ok(())
                },
            )?;
            poll_sites.push(PollSite {
                hart: 1,
                offset: msg,
                width_bytes: WORD_BYTES,
                published_value: 1,
            });
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, poll_sites, ByteSet::new())
}

// ---------------------------------------------------------------------------
// Shared pieces
// ---------------------------------------------------------------------------

/// V14's CoRR publication producer is limited to direct, request-supported
/// integer ALU forms. Focused/constrained encodings remain outside this slot
/// until their operand adapters have a separate scene contract.
fn corr_publish_operation_domain(context: &FragmentBuildContext<'_>) -> Vec<String> {
    context
        .request
        .alu_ops
        .iter()
        .filter(|operation| {
            context.request.supports_instruction(operation)
                && context
                    .spec
                    .opcode_weights
                    .get(*operation)
                    .copied()
                    .unwrap_or(1.0)
                    > 0.0
                && integer_alu_shape(operation, context.request.xlen)
                    .is_some_and(|shape| !matches!(shape, IntegerAluShape::ImmediateOnly { .. }))
        })
        .cloned()
        .collect()
}

fn corr_publish_producer_enabled(context: &FragmentBuildContext<'_>) -> bool {
    context.randomization_enabled()
        && context.spec.rng_scheme.uses_isolated_v14_behavior()
        && context.spec.body_length > 0
        && !corr_publish_operation_domain(context).is_empty()
}

/// Budgeted ALU pressure before a protected memory skeleton. It reads only
/// ordinary registers seeded here and never consumes a poll result, changes
/// an address, touches memory, or adds an ordering edge. No filler is emitted
/// inside a dependency/provenance window.
fn ordinary_prelude(
    emitter: &mut HartEmitter,
    context: &FragmentBuildContext<'_>,
    salt: u64,
) -> Result<(), FragmentValidationError> {
    // Preserve the fixed protocol stream when randomization is disabled or
    // this sealed instance receives a zero operation budget. In particular,
    // do not emit only the two seed writes for an empty optional slot.
    if !context.randomization_enabled() || context.spec.body_length == 0 {
        return Ok(());
    }
    emitter.with_scene_span("scene.ordered-shared.dataflow-prelude", |emitter| {
        ordinary_prelude_body(emitter, context, salt)
    })
}

/// Emit the deterministic ALU prelude without adding a span. The S08 warmup
/// stage supplies its own named DATAFLOW span; other variants use the generic
/// `scene.ordered-shared.dataflow-prelude` wrapper above.
fn ordinary_prelude_body(
    emitter: &mut HartEmitter,
    context: &FragmentBuildContext<'_>,
    salt: u64,
) -> Result<(), FragmentValidationError> {
    if !context.randomization_enabled() || context.spec.body_length == 0 {
        return Ok(());
    }
    let mut rng =
        context.rng_for_slot_compatible(emitter.hart, salt, 0, salt ^ u64::from(emitter.hart));
    let mut operations = super::reg::AluOperationCycle::new(context, &mut rng)?;
    let registers = emitter.registers;
    emitter
        .li(registers.value, rng.constant(), None)
        .map_err(emit_error)?;
    emitter
        .li(registers.accumulator, rng.constant(), None)
        .map_err(emit_error)?;
    for step in 0..context.spec.body_length {
        let operation = operations.next(&mut rng);
        let destination = if step % 2 == 0 {
            registers.value
        } else {
            registers.accumulator
        };
        super::reg::emit_operation(
            emitter,
            &mut rng,
            &operation,
            destination,
            registers.value,
            registers.accumulator,
            step % 3 == 2,
        )?;
    }
    Ok(())
}

/// The `X`/`Y` pair used by the message-passing shapes, at the head of the
/// fragment's shared read/write slice.
fn message_words(context: &FragmentBuildContext<'_>) -> (u64, u64) {
    let rw_base = context.shared_rw_base;
    (rw_base, rw_base + 8)
}

/// The consumer side shared by the dependency and ppo12 shapes: wait for `Y`,
/// fence `r,w`, then write one to `X`.
///
/// The fence is the litmus consumer's r,w edge: it orders the successful Y
/// observation before the later X store without introducing an acquire edge
/// for unrelated later reads.
fn observe_y(
    emitter: &mut HartEmitter,
    x: u64,
    y: u64,
    stem: &str,
) -> Result<PollSite, FragmentValidationError> {
    emitter.wait_raw(y, stem).map_err(emit_error)?;
    emitter.helper("fence r, w").map_err(emit_error)?;
    let value = emitter.registers.value;
    store_constant(emitter, value, 1, WORD_BYTES, x)?;
    Ok(PollSite {
        hart: emitter.hart,
        offset: y,
        width_bytes: WORD_BYTES,
        published_value: 1,
    })
}

/// Store `constant` through `value_register` at `offset`.
fn store_constant(
    emitter: &mut HartEmitter,
    value_register: u8,
    constant: u64,
    width: u8,
    offset: u64,
) -> Result<(), FragmentValidationError> {
    emitter
        .li(value_register, constant, None)
        .map_err(emit_error)?;
    emitter
        .store_at(value_register, width, offset)
        .map_err(emit_error)?;
    Ok(())
}

/// Load `payload` through an address derived from `register`.
///
/// `register` is first folded to zero in a TEMP with `xor TEMP, register,
/// register`, so the effective address is the fragment's own `payload` word
/// while the address computation still reads the value under test. Between the
/// register that carries the observation and the load there is nothing but
/// address arithmetic, which keeps the dependency edge exact. The loaded
/// population is the real access under test, so it is an ordinary comparable
/// result.
fn address_dependent_load(
    emitter: &mut HartEmitter,
    register: u8,
    destination: u8,
    payload: u64,
) -> Result<(), FragmentValidationError> {
    let zero = emitter.registers.scratch;
    emitter
        .alu("xor", zero, register, register)
        .map_err(emit_error)?;
    address_dependent_load_from_zero(emitter, zero, destination, payload)
}

/// Finish an address-dependent load after the caller has produced a proven
/// zero in `zero`. PPO13 V17 uses a request-selected operation here; older
/// shapes retain the fixed XOR fold above.
fn address_dependent_load_from_zero(
    emitter: &mut HartEmitter,
    zero: u8,
    destination: u8,
    payload: u64,
) -> Result<(), FragmentValidationError> {
    let address = emitter.registers.address;
    emitter.byte_address_at(payload).map_err(emit_error)?;
    emitter
        .instruction(
            &format!("add x{address}, x{address}, x{zero}"),
            Some(address),
            Some(MultihartComparisonEffect::RelocatedAddress {
                symbol: DATA_SYMBOL.to_string(),
                addend: payload as i64,
            }),
        )
        .map_err(emit_error)?;
    emitter
        .instruction(
            &format!("lw x{destination}, 0(x{address})"),
            Some(destination),
            Some(MultihartComparisonEffect::ComparableRegister),
        )
        .map_err(emit_error)?;
    emitter.record_access(payload, WORD_BYTES, false, false);
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ppo13ZeroFoldForm {
    EqualBinarySources,
    ZeroImmediate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ppo13ValueProducerForm {
    EqualBinarySources,
    AddOneImmediate,
}

/// S12 V34's bounded value producer deliberately admits only total, ordinary
/// GPR operations whose source version is explicit. The operation need not
/// predict a nonzero result: the final separately verified fold establishes
/// zero while preserving the syntax dependency from the X observation.
fn ppo13_value_producer_form(
    operation: &str,
    xlen: riscv_instruction_types::XLen,
) -> Option<Ppo13ValueProducerForm> {
    let shape = integer_alu_shape(operation, xlen)?;
    match operation.to_ascii_lowercase().as_str() {
        "add" | "and" | "or" | "sll"
            if matches!(shape, IntegerAluShape::Binary) =>
        {
            Some(Ppo13ValueProducerForm::EqualBinarySources)
        }
        "addi" if matches!(shape, IntegerAluShape::Immediate { .. }) => {
            Some(Ppo13ValueProducerForm::AddOneImmediate)
        }
        _ => None,
    }
}

fn ppo13_value_producer_operation_domain(
    context: &FragmentBuildContext<'_>,
) -> Vec<String> {
    context
        .request
        .alu_ops
        .iter()
        .filter(|operation| {
            context.request.supports_instruction(operation)
                && context
                    .spec
                    .opcode_weights
                    .get(*operation)
                    .copied()
                    .unwrap_or(1.0)
                    > 0.0
                && ppo13_value_producer_form(operation, context.request.xlen).is_some()
        })
        .cloned()
        .collect()
}

fn emit_ppo13_value_producer_operation(
    emitter: &mut HartEmitter,
    operation: &str,
    destination: u8,
    source: u8,
) -> Result<(), FragmentValidationError> {
    match ppo13_value_producer_form(operation, emitter.xlen) {
        Some(Ppo13ValueProducerForm::EqualBinarySources) => emitter
            .alu_with_role(
                operation,
                destination,
                source,
                source,
                riscv_instruction_types::FragmentInstructionRole::RandomBody,
            )
            .map_err(emit_error),
        Some(Ppo13ValueProducerForm::AddOneImmediate) => emitter
            .alu_imm_with_role(
                operation,
                destination,
                source,
                1,
                riscv_instruction_types::FragmentInstructionRole::RandomBody,
            )
            .map_err(emit_error),
        None => Err(FragmentValidationError::CapabilityUnavailable(format!(
            "`{operation}` cannot satisfy the S12 V34 value-producer contract"
        ))),
    }
}

/// Return the restricted request-supported operation domain that is
/// guaranteed to produce zero while reading the X load's exact GPR value.
/// Same-register subtraction/comparison/xor/andn forms are zero by their
/// architectural operation; ANDI and SLTIU use the explicitly fixed zero
/// immediate. Everything else keeps the original fixed PPO13 fold.
fn ppo13_zero_fold_form(
    operation: &str,
    xlen: riscv_instruction_types::XLen,
) -> Option<Ppo13ZeroFoldForm> {
    let shape = integer_alu_shape(operation, xlen)?;
    match operation.to_ascii_lowercase().as_str() {
        "xor" | "sub" | "subw" | "slt" | "sltu" | "andn"
            if matches!(shape, IntegerAluShape::Binary) =>
        {
            Some(Ppo13ZeroFoldForm::EqualBinarySources)
        }
        "andi" | "sltiu" if matches!(shape, IntegerAluShape::Immediate { .. }) => {
            Some(Ppo13ZeroFoldForm::ZeroImmediate)
        }
        _ => None,
    }
}

fn ppo13_zero_fold_operation_domain(context: &FragmentBuildContext<'_>) -> Vec<String> {
    context
        .request
        .alu_ops
        .iter()
        .filter(|operation| {
            context.request.supports_instruction(operation)
                && context
                    .spec
                    .opcode_weights
                    .get(*operation)
                    .copied()
                    .unwrap_or(1.0)
                    > 0.0
                && ppo13_zero_fold_form(operation, context.request.xlen).is_some()
        })
        .cloned()
        .collect()
}

fn emit_ppo13_zero_fold_operation(
    emitter: &mut HartEmitter,
    operation: &str,
    destination: u8,
    source: u8,
) -> Result<(), FragmentValidationError> {
    match ppo13_zero_fold_form(operation, emitter.xlen) {
        Some(Ppo13ZeroFoldForm::EqualBinarySources) => emitter
            .alu_with_role(
                operation,
                destination,
                source,
                source,
                riscv_instruction_types::FragmentInstructionRole::RandomBody,
            )
            .map_err(emit_error),
        Some(Ppo13ZeroFoldForm::ZeroImmediate) => emitter
            .alu_imm_with_role(
                operation,
                destination,
                source,
                0,
                riscv_instruction_types::FragmentInstructionRole::RandomBody,
            )
            .map_err(emit_error),
        None => Err(FragmentValidationError::CapabilityUnavailable(format!(
            "`{operation}` cannot satisfy the S12 request-constrained zero-fold contract"
        ))),
    }
}
