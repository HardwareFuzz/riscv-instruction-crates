//! `REG`: ordinary register computation.
//!
//! A register fragment produces a long data-dependency chain over the
//! fragment's ordinary registers. Its BODY touches no data memory. The shell
//! still publishes its compared READY/DONE stores, and each instance seeds
//! its own register inputs before READY so a common permutation cannot expose
//! a predecessor's register state as an undeclared input.
//!
//! The manual's B0 shape: initialize every general-purpose source the body
//! reads, then run only deterministic ALU operations and closed branches. A
//! branch predicate is computed from values this fragment itself produced, so
//! its selected safe path is fixed for each hart across correct CPUs.

use super::{FragmentBuildContext, VariantShape, emit_error, emitter_for, finish_fragment};
use crate::RiscvInstruction;
use crate::fragments::effect::PairFragment;
use crate::fragments::emitter::{
    HartEmitter, REG_LOCAL_CALL_V23_SPAN_ID, REG_LOCAL_INDIRECT_CALL_V31_SPAN_ID,
    REGISTER_CHAIN_BODY_SPAN_ID,
};
use crate::fragments::resource::{
    ByteSet, FragmentRegisterRole, FragmentResourceAllocator,
};
use crate::fragments::rng::SplitMix64;
use crate::fragments::scene_ir::{SceneIntegerDataflowSlotPlan, plan_integer_dataflow_slot};
use crate::fragments::spec::{
    B0_BOUNDED_LOOP_TRIP_COUNT, DataflowRelationGoal, FragmentCapabilities,
    FragmentProgramRequest, IntegerAluShape,
    focused_integer_alu_shape, integer_alu_shape, randomized_focused_integer_alu_shape,
    width_state_transition_input_witness,
};
use crate::fragments::validate::FragmentValidationError;
use crate::march_util::{InstructionMetadataLookup, lookup_instruction_metadata};
use riscv_instruction_schema::ImmediateKind;
use riscv_instruction_types::{
    AsmDecodeWithContext, FragmentInstructionRole, FragmentKind, MultihartComparisonEffect,
    RegisterBank, RuntimeOperandAccess, RuntimeOperandUsage,
};

/// Architectural inputs a randomized ALU slot must preserve. A recurrence
/// over one input may use unary or immediate operations; a load consumer that
/// also carries an accumulator must read both pre-instruction values.
#[derive(Debug, Clone, Copy)]
pub(super) enum AluSlotContract {
    LeftInput,
    FirstResult,
    BothInputs,
}

impl AluSlotContract {
    fn permits(self, shape: IntegerAluShape, reads_destination: bool) -> bool {
        match self {
            // Ordinary recurrence steps must consume the preceding version.
            // Only an explicitly selected first result may be a source-free
            // constructor such as LUI.
            Self::LeftInput => !matches!(shape, IntegerAluShape::ImmediateOnly { .. }),
            Self::FirstResult => true,
            // A tied destination is itself one of the architectural inputs,
            // so it cannot satisfy a slot whose contract requires two
            // independent explicit source operands.
            Self::BothInputs => matches!(shape, IntegerAluShape::Binary) && !reads_destination,
        }
    }
}

/// Return whether the request has at least one positive-weight instruction
/// that can satisfy an optional ALU slot. Optional diversity must not make a
/// valid scenario unavailable when, for example, the request supports only a
/// source-free constructor such as `lui`.
pub(super) fn has_positive_weight_operation_for_slot(
    context: &FragmentBuildContext<'_>,
    contract: AluSlotContract,
) -> bool {
    if !context.randomization_enabled() {
        return true;
    }
    context.request.alu_ops.iter().any(|operation| {
        if !context.request.supports_instruction(operation) {
            return false;
        }
        let (shape, reads_destination) =
            if let Some(shape) = integer_alu_shape(operation, context.request.xlen) {
                (shape, false)
            } else if let Some(shape) =
                randomized_focused_integer_alu_shape(operation, context.request.xlen)
            {
                (shape.dataflow, shape.reads_destination)
            } else {
                return false;
            };
        contract.permits(shape, reads_destination)
            && context
                .spec
                .opcode_weights
                .get(operation)
                .copied()
                .unwrap_or(1.0)
                > 0.0
    })
}

pub(super) const VARIANTS: &[VariantShape] = &[
    VariantShape {
        name: "register-chain",
        requires: FragmentCapabilities::none(),
        shared_bytes: 0,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "dependent-branch",
        requires: FragmentCapabilities::none(),
        shared_bytes: 0,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "forward-diamond",
        requires: FragmentCapabilities::none(),
        shared_bytes: 0,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "bounded-loop",
        requires: FragmentCapabilities {
            fixed_bounded_loop: true,
            ..FragmentCapabilities::none()
        },
        shared_bytes: 0,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "independent-chains",
        requires: FragmentCapabilities::none(),
        shared_bytes: 0,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "waw-chain",
        requires: FragmentCapabilities::none(),
        shared_bytes: 0,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "dataflow-mesh",
        requires: FragmentCapabilities::none(),
        shared_bytes: 0,
        control_words: 0,
        internal_join: false,
    },
];

// Stable logical slot ID. Never derive this from instruction position so
// adding a sibling slot cannot perturb the register-chain random stream.
const RNG_SLOT_REGISTER_CHAIN: u64 = 0x5245_475f_4348_4149;
pub(super) const RNG_SLOT_SCENE_ALU_TAIL: u64 = 0x5343_454e_455f_414c;
const RNG_SLOT_REGISTER_LOCAL_CALL_V23: u64 = 0x4230_4c4f_4341_4c43;
const RNG_SLOT_REGISTER_LOCAL_INDIRECT_CALL_V31: u64 = 0x4230_494e_4449_5231;

/// Resolve the exact ALU target assigned to this descriptor. A request can
/// contain many repeated instances of the same shape; only the first eligible
/// instance carries the explicit target, while the others use the ordinary
/// request-supported opcode cycle.
fn requested_focused_alu_opcode<'a>(context: &'a FragmentBuildContext<'_>) -> Option<&'a str> {
    let mnemonic = context.spec.focused_alu_opcode.as_deref()?;
    (context.request.focus_alu_opcode.as_deref() == Some(mnemonic)
        && context.request.supports_instruction(mnemonic)
        && context
            .request
            .alu_ops
            .iter()
            .any(|candidate| candidate == mnemonic)
        && focused_integer_alu_shape(mnemonic, context.request.xlen).is_some()
        && context
            .spec
            .opcode_weights
            .get(mnemonic)
            .copied()
            .unwrap_or(1.0)
            > 0.0)
        .then_some(mnemonic)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WidthStateTransitionTailRoute {
    OrdinaryAluTail,
    RelationTarget,
    MissingMandatoryTarget,
}

/// The composer places the mandatory width-state descriptor first and only
/// attaches the exact focused ALU target to that descriptor. Other fragments
/// see the request-wide relation goal too, but must keep their ordinary ALU
/// tail rather than trying to build a second width-state capsule.
fn width_state_transition_tail_route(
    relation: Option<DataflowRelationGoal>,
    kind: FragmentKind,
    variant: &str,
    instance_id: u64,
    has_exact_focused_target: bool,
) -> WidthStateTransitionTailRoute {
    if relation != Some(DataflowRelationGoal::WidthStateTransition) {
        return WidthStateTransitionTailRoute::OrdinaryAluTail;
    }
    let (target_kind, target_variant) = DataflowRelationGoal::WidthStateTransition.required_shape();
    if (kind, variant) != (target_kind, target_variant) {
        return WidthStateTransitionTailRoute::OrdinaryAluTail;
    }
    if has_exact_focused_target {
        WidthStateTransitionTailRoute::RelationTarget
    } else if instance_id == 0 {
        WidthStateTransitionTailRoute::MissingMandatoryTarget
    } else {
        WidthStateTransitionTailRoute::OrdinaryAluTail
    }
}

/// Keep source-free constructors in the target-only producer position
/// followed by a consumer when this particular descriptor owns the exact
/// request target.
fn apply_requested_alu_focus(
    plan: &mut SceneIntegerDataflowSlotPlan,
    context: &FragmentBuildContext<'_>,
) {
    let Some(mnemonic) = requested_focused_alu_opcode(context) else {
        return;
    };
    plan.focused_first_opcode = Some(mnemonic.to_string());
    plan.producer_target_consumer_complete = !matches!(
        focused_integer_alu_shape(mnemonic, context.request.xlen).map(|shape| shape.dataflow),
        Some(IntegerAluShape::ImmediateOnly { .. })
    );
    let minimum = if plan.producer_target_consumer_complete && !plan.opcode_domain.is_empty() {
        3
    } else {
        2
    };
    plan.operation_budget = plan.operation_budget.max(minimum);
}

/// Emit the universally safe per-scene integer dataflow slot immediately
/// before DONE. At this point every shape has completed its protected shared
/// memory and system-state work; a deterministic GPR-only chain cannot change
/// those relationships, and its ordinary writes remain part of the trace.
pub(super) fn emit_scene_alu_tail(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
) -> Result<(), FragmentValidationError> {
    // The forward diamond's core is itself the executable ALU slot and emits
    // the planned focus target. A second post-DONE-protected tail would exceed
    // its explicit static-site budget and duplicate its target accounting.
    if context.spec.variant == "forward-diamond" {
        return Ok(());
    }
    if context.spec.variant == "bounded-loop" {
        return Ok(());
    }
    let plan = plan_integer_dataflow_slot(context.request, context.spec)
        .map_err(FragmentValidationError::Request)?;
    let Some(plan) = plan else {
        return Ok(());
    };
    let hart = emitter.hart;
    let mut rng = context.rng_for_slot_compatible(
        hart,
        RNG_SLOT_SCENE_ALU_TAIL,
        0,
        RNG_SLOT_SCENE_ALU_TAIL ^ u64::from(hart),
    );
    emit_scene_alu_tail_plan(context, plan, emitter, &mut rng).map(|_| ())
}

/// Emit the planned tail inside the build-context slot transaction. The
/// caller owns RNG creation and span/manifest rollback so rejected candidates
/// do not leave a random-stream record or partial slot behind.
pub(super) fn emit_scene_alu_tail_in_slot(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
) -> Result<u8, FragmentValidationError> {
    if matches!(context.spec.variant.as_str(), "forward-diamond" | "bounded-loop") {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "terminal integer-dataflow consumer requested for a locked CFG slot".into(),
        ));
    }
    let plan = plan_integer_dataflow_slot(context.request, context.spec)
        .map_err(FragmentValidationError::Request)?;
    let Some(plan) = plan else {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "integer-dataflow slot disappeared before its transactional emission".into(),
        ));
    };
    emit_scene_alu_tail_plan(context, plan, emitter, rng)
}

/// Emit the fixed successor for the current integer-dataflow export while
/// the pair is still being built and before DONE closes the BODY.
pub(super) fn emit_integer_dataflow_successor_consumer(
    emitter: &mut HartEmitter,
    exported_register: u8,
) -> Result<(), FragmentValidationError> {
    // An in-place add by x0 consumes the exact exported version and preserves
    // its value, so it cannot introduce a clobber of another live-out or use a
    // reserved protocol register as its destination.
    emitter
        .alu("add", exported_register, exported_register, 0)
        .map_err(emit_error)
}

fn emit_scene_alu_tail_plan(
    context: &FragmentBuildContext<'_>,
    mut plan: SceneIntegerDataflowSlotPlan,
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
) -> Result<u8, FragmentValidationError> {
    apply_requested_alu_focus(&mut plan, context);
    match width_state_transition_tail_route(
        context.request.focus_dataflow_relation,
        context.spec.kind,
        &context.spec.variant,
        context.spec.instance_id,
        requested_focused_alu_opcode(context).is_some(),
    ) {
        WidthStateTransitionTailRoute::RelationTarget => {
            return emit_width_state_transition_tail(context, &plan, emitter, rng);
        }
        WidthStateTransitionTailRoute::MissingMandatoryTarget => {
            return Err(FragmentValidationError::CapabilityUnavailable(
                "mandatory width-state relation descriptor is missing its exact focused ALU target"
                    .into(),
            ));
        }
        WidthStateTransitionTailRoute::OrdinaryAluTail => {}
    }
    // The first generator-backed BODY path uses the existing typed sequence
    // library for every operation in a straight-line producer/target/consumer
    // slot. A singleton ordinary-register domain is intentionally conservative:
    // if the library cannot satisfy the complete slot contract without helpers,
    // the enclosing candidate is rejected instead of decoding hand-built text.
    if context.randomization_enabled()
        && plan.operation_budget >= 3
        && !plan.opcode_domain.is_empty()
        && !plan.focused_first_opcode.as_deref().is_some_and(|operation| {
            matches!(
                focused_integer_alu_shape(operation, context.request.xlen)
                    .map(|shape| shape.dataflow),
                Some(IntegerAluShape::ImmediateOnly { .. })
            )
        })
    {
        return emit_instruction_library_dataflow(context, &plan, emitter, rng);
    }
    if plan.opcode_domain.is_empty() {
        let operation = plan.focused_first_opcode.as_deref().ok_or_else(|| {
            FragmentValidationError::CapabilityUnavailable(
                "focused-only ALU slot is missing its exact target".into(),
            )
        })?;
        let deterministic_inputs = deterministic_ordinary_registers(emitter);
        let previous = deterministic_inputs.first().copied().ok_or_else(|| {
            FragmentValidationError::CapabilityUnavailable(
                "focused-only ALU slot has no deterministic ordinary GPR input".into(),
            )
        })?;
        let registers = dataflow_integer_registers(emitter);
        if registers.is_empty() {
            return Err(FragmentValidationError::CapabilityUnavailable(
                "focused-only ALU slot has no ordinary writable GPR".into(),
            ));
        }
        let target_shape =
            focused_integer_alu_shape(operation, context.request.xlen).ok_or_else(|| {
                FragmentValidationError::CapabilityUnavailable(format!(
                    "focused ALU target `{operation}` has no supported operand binding"
                ))
            })?;
        let first_destination = if target_shape.reads_destination {
            previous
        } else {
            registers[rng.index(registers.len())]
        };
        let right = deterministic_inputs[rng.index(deterministic_inputs.len())];
        let first_destination = emit_focused_target_in_slot(
            emitter,
            rng,
            operation,
            first_destination,
            previous,
            right,
            AluSlotContract::LeftInput,
            FragmentInstructionRole::RandomBody,
        )?;
        let target_shape = focused_integer_alu_shape(operation, context.request.xlen)
            .expect("focused target was resolved before its first emission");
        let second_destination = if target_shape.reads_destination {
            first_destination
        } else {
            registers[rng.index(registers.len())]
        };
        let deterministic_inputs = deterministic_ordinary_registers(emitter);
        if !deterministic_inputs.contains(&first_destination) {
            return Err(FragmentValidationError::CapabilityUnavailable(
                "focused-only ALU producer did not retain deterministic value provenance".into(),
            ));
        }
        let right = deterministic_inputs[rng.index(deterministic_inputs.len())];
        let second_destination = emit_focused_target_in_slot(
            emitter,
            rng,
            operation,
            second_destination,
            first_destination,
            right,
            AluSlotContract::LeftInput,
            FragmentInstructionRole::RandomBody,
        )?;
        return Ok(second_destination);
    }
    let registers = dataflow_integer_registers(emitter);
    if registers.is_empty() {
        return Err(FragmentValidationError::ResourceViolation(
            "scene ALU tail needs one ordinary writable GPR".into(),
        ));
    }
    let deterministic_inputs = deterministic_ordinary_registers(emitter);
    if deterministic_inputs.is_empty() {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "scene ALU tail has no deterministic ordinary GPR input".into(),
        ));
    }
    let mut previous = deterministic_inputs[rng.index(deterministic_inputs.len())];
    if !plan.producer_target_consumer_complete {
        let operation = plan.focused_first_opcode.as_deref().ok_or_else(|| {
            FragmentValidationError::CapabilityUnavailable(
                "source-free dataflow slot is missing its exact focused opcode".into(),
            )
        })?;
        let requested_destination = registers[rng.index(registers.len())];
        let right = deterministic_inputs[rng.index(deterministic_inputs.len())];
        let destination = if integer_alu_shape(operation, context.request.xlen).is_some() {
            emit_operation_in_slot(
                emitter,
                rng,
                operation,
                requested_destination,
                previous,
                right,
                AluSlotContract::FirstResult,
            )?;
            requested_destination
        } else {
            emit_focused_target_in_slot(
                emitter,
                rng,
                operation,
                requested_destination,
                previous,
                right,
                AluSlotContract::FirstResult,
                FragmentInstructionRole::RandomBody,
            )?
        };
        // The focused constructor (for example LUI) has no architectural
        // source to receive a producer dependency, but its normal compared
        // result must still flow into a later ordinary operation.
        let mut operations = operation_cycle_around_focus(
            &plan,
            context.request,
            rng,
            context.spec.rng_scheme.uses_isolated_v3_behavior(),
        )?;
        operations.note_emitted(operation, rng);
        previous = destination;
        for _ in 1..plan.operation_budget {
            let consumer = operations.next(rng);
            let consumer_destination = registers[rng.index(registers.len())];
            let deterministic_inputs = deterministic_ordinary_registers(emitter);
            if !deterministic_inputs.contains(&previous) {
                return Err(FragmentValidationError::CapabilityUnavailable(
                    "source-free ALU target did not retain deterministic value provenance for its consumer".into(),
                ));
            }
            let consumer_right = deterministic_inputs[rng.index(deterministic_inputs.len())];
            emit_operation_in_slot(
                emitter,
                rng,
                &consumer,
                consumer_destination,
                previous,
                consumer_right,
                AluSlotContract::LeftInput,
            )?;
            previous = consumer_destination;
        }
        return Ok(previous);
    }

    let mut operations = operation_cycle_around_focus(
        &plan,
        context.request,
        rng,
        context.spec.rng_scheme.uses_isolated_v3_behavior(),
    )?;
    for step in 0..plan.operation_budget {
        let focused_target = plan.focused_first_opcode.as_deref();
        let is_focused_target = focused_target.is_some() && step == 1;
        let operation = if is_focused_target {
            focused_target.unwrap().to_string()
        } else {
            operations.next(rng)
        };
        let deterministic_inputs = deterministic_ordinary_registers(emitter);
        if !deterministic_inputs.contains(&previous) {
            return Err(FragmentValidationError::CapabilityUnavailable(
                "scene ALU producer did not retain deterministic value provenance".into(),
            ));
        }
        let destination = registers[rng.index(registers.len())];
        let right = deterministic_inputs[rng.index(deterministic_inputs.len())];
        let written_destination = if is_focused_target
            && integer_alu_shape(&operation, context.request.xlen).is_none()
        {
            let target_destination = if focused_integer_alu_shape(&operation, context.request.xlen)
                .is_some_and(|shape| shape.reads_destination)
            {
                previous
            } else {
                destination
            };
            emit_focused_target_in_slot(
                emitter,
                rng,
                &operation,
                target_destination,
                previous,
                right,
                AluSlotContract::LeftInput,
                FragmentInstructionRole::RandomBody,
            )?
        } else {
            emit_operation_in_slot(
                emitter,
                rng,
                &operation,
                destination,
                previous,
                right,
                AluSlotContract::LeftInput,
            )?;
            destination
        };
        if is_focused_target {
            operations.note_emitted(&operation, rng);
        }
        previous = written_destination;
    }
    Ok(previous)
}

fn deterministic_ordinary_registers(emitter: &HartEmitter) -> Vec<u8> {
    dataflow_integer_registers(emitter)
        .into_iter()
        .filter(|register| {
            emitter.register_knowledge(*register)
                == super::super::symbolic::RegisterKnowledge::DeterministicUnknown
        })
        .collect()
}

/// General ALU chains use only the value, result, and accumulator roles.
/// `address` contains provider-relocated pointers, so using it as ordinary
/// data would make otherwise identical paired programs produce different
/// register values when providers map memory at different addresses.
fn dataflow_integer_registers(emitter: &HartEmitter) -> [u8; 3] {
    [
        emitter.registers.value,
        emitter.registers.result,
        emitter.registers.accumulator,
    ]
}

/// Emit a planned ordinary GPR dataflow slot through the existing typed
/// instruction generator. Every generated instruction is constrained to one
/// already-initialized GPR so the generated producer, focused target, and
/// later consumer form a concrete RAW chain without post-generation operand
/// rewriting.
fn emit_instruction_library_dataflow(
    context: &FragmentBuildContext<'_>,
    plan: &SceneIntegerDataflowSlotPlan,
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
) -> Result<u8, FragmentValidationError> {
    let initialized = dataflow_integer_registers(emitter)
        .into_iter()
        .filter(|register| {
            emitter.register_knowledge(*register)
                == super::super::symbolic::RegisterKnowledge::DeterministicUnknown
        })
        .collect::<Vec<_>>();
    // A terminal slot may follow a scene whose ordinary roles have all been
    // clobbered by effects that are deterministic only in the current
    // execution. Re-establish one local input with a compared immediate
    // write, then keep using the same typed instruction generator for the
    // actual producer/target/consumer chain. `dataflow_integer_registers`
    // deliberately excludes the relocated `address` role.
    let seed_required = initialized.is_empty();
    let candidates = if seed_required {
        dataflow_integer_registers(emitter)
            .into_iter()
            .filter(|register| *register != 0)
            .collect::<Vec<_>>()
    } else {
        initialized
    };
    if candidates.is_empty() {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "instruction-library dataflow slot has no ordinary writable GPR to seed".into(),
        ));
    }

    let mut failures = Vec::new();
    for register in candidates {
        let mut trial_rng = rng.clone();
        let result = emitter.with_candidate(&mut trial_rng, |emitter, trial_rng| {
            if seed_required {
                emitter
                    .li(register, trial_rng.constant(), None)
                    .map_err(emit_error)?;
                if emitter.register_knowledge(register)
                    != super::super::symbolic::RegisterKnowledge::DeterministicUnknown
                {
                    return Err(FragmentValidationError::ResourceViolation(format!(
                        "instruction-library dataflow slot failed to establish deterministic provenance for x{register}"
                    )));
                }
            }
            emit_instruction_library_dataflow_for_register(
                context, plan, emitter, trial_rng, register,
            )
        });
        match result {
            Ok(exported) => {
                *rng = trial_rng;
                return Ok(exported);
            }
            Err(error) => failures.push(format!("x{register}: {error}")),
        }
    }
    Err(FragmentValidationError::CapabilityUnavailable(format!(
        "instruction-library dataflow target could not satisfy the exact slot contract: {}",
        failures.join("; ")
    )))
}

fn emit_instruction_library_dataflow_for_register(
    context: &FragmentBuildContext<'_>,
    plan: &SceneIntegerDataflowSlotPlan,
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
    register: u8,
) -> Result<u8, FragmentValidationError> {
    let mut operations = operation_cycle_around_focus(
        plan,
        context.request,
        rng,
        context.spec.rng_scheme.uses_isolated_v3_behavior(),
    )?;
    for step in 0..plan.operation_budget {
        let focused_target = plan.focused_first_opcode.as_deref();
        let is_focused_target = focused_target.is_some() && step == 1;
        let operation = if is_focused_target {
            focused_target.expect("focused target was checked").to_string()
        } else {
            operations.next(rng)
        };
        emit_generated_integer_slot_instruction(
            context,
            emitter,
            rng,
            &operation,
            register,
        )?;
        if is_focused_target {
            operations.note_emitted(&operation, rng);
        }
    }
    Ok(register)
}

fn emit_generated_integer_slot_instruction(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
    operation: &str,
    register: u8,
) -> Result<(), FragmentValidationError> {
    let sequence = super::instruction_adapter::generate_for_integer_register(
        context, rng, operation, register,
    )?;
    if !sequence.pre_instructions.is_empty() || !sequence.post_instructions.is_empty() {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "instruction library returned helper effects outside the DATAFLOW slot for `{operation}` ({})",
            super::instruction_adapter::sequence_description(&sequence)
        )));
    }

    let instruction = sequence.instruction;
    let metadata = instruction.instruction_metadata().ok_or_else(|| {
        FragmentValidationError::CapabilityUnavailable(format!(
            "instruction library target `{operation}` has no checked catalog effect row"
        ))
    })?;
    let operands = instruction.register_operands();
    let mut sources = 0usize;
    let mut destinations = 0usize;
    if metadata.mnemonic() != operation
        || !context.request.supports_instruction(operation)
        || metadata.has_control_flow()
        || metadata.reads_csr()
        || metadata.writes_csr()
        || metadata.touches_floating_point()
        || metadata.touches_vector_registers()
        || metadata.concurrency_semantics().is_some()
        || !instruction.memory_operands().is_empty()
    {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "generated target `{instruction}` does not match the admitted ordinary-ALU instruction family"
        )));
    }
    for operand in &operands {
        if operand.register.bank != RegisterBank::Integer
            || operand.register.physical_number != register
        {
            return Err(FragmentValidationError::ResourceViolation(format!(
                "generated target `{instruction}` escaped its singleton x{register} slot operand domain"
            )));
        }
        match operand.usage {
            RuntimeOperandUsage::Source => sources += 1,
            RuntimeOperandUsage::Destination => destinations += 1,
            _ => {
                return Err(FragmentValidationError::CapabilityUnavailable(format!(
                    "generated target `{instruction}` has an unmodeled register operand role {:?}",
                    operand.usage
                )));
            }
        }
    }
    if sources == 0 || destinations != 1 || register == 0 {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "generated target `{instruction}` does not expose one ordinary destination and at least one ordinary source"
        )));
    }
    if emitter.register_knowledge(register)
        != super::super::symbolic::RegisterKnowledge::DeterministicUnknown
    {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "generated target `{instruction}` reads x{register} without deterministic value provenance"
        )));
    }
    if super::super::validate::random_body_may_raise_skippable_exception(&instruction) {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "generated target `{instruction}` can be skipped by the current random-body trap contract"
        )));
    }

    let before = emitter.register_version(register);
    emitter.push_with_role(
        instruction,
        Some(register),
        Some(MultihartComparisonEffect::ComparableRegister),
        FragmentInstructionRole::RandomBody,
    );
    let after = emitter.register_version(register);
    if after.version != before.version.wrapping_add(1) {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "generated target `{operation}` did not produce the expected ordinary x{register} version"
        )));
    }
    Ok(())
}

/// Emit one instruction-library-generated ALU operation with an explicit
/// destination and ordered source versions. This is used only by sealed
/// DATAFLOW/PRODUCER/CONSUMER slots whose contract already identifies those
/// live values. The generated sequence is kept whole until helper effects are
/// inspected; unsupported helpers or effects reject the candidate.
pub(super) fn emit_library_generated_integer_operation_in_slot(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
    operation: &str,
    destination: u8,
    sources: &[u8],
    contract: AluSlotContract,
) -> Result<(), FragmentValidationError> {
    let shape = integer_alu_shape(operation, emitter.xlen).ok_or_else(|| {
        FragmentValidationError::CapabilityUnavailable(format!(
            "instruction-library slot adapter does not admit special or non-scalar ALU form `{operation}`"
        ))
    })?;
    if !contract.permits(shape, false) {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "instruction-library ALU operation `{operation}` cannot satisfy slot contract {contract:?}"
        )));
    }
    let expected_source_count = match shape {
        IntegerAluShape::Binary => 2,
        IntegerAluShape::Unary | IntegerAluShape::Immediate { .. } => 1,
        IntegerAluShape::ImmediateOnly { .. } => 0,
    };
    if sources.len() != expected_source_count {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "instruction-library ALU operation `{operation}` needs {expected_source_count} slot sources, got {}",
            sources.len()
        )));
    }
    for source in sources {
        if emitter.register_knowledge(*source)
            == super::super::symbolic::RegisterKnowledge::Uninitialized
        {
            return Err(FragmentValidationError::ResourceViolation(format!(
                "instruction-library target `{operation}` reads uninitialized x{source}"
            )));
        }
    }
    let sequence = super::instruction_adapter::generate_for_integer_operands(
        context,
        rng,
        operation,
        destination,
        sources,
    )?;
    if !sequence.pre_instructions.is_empty() || !sequence.post_instructions.is_empty() {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "instruction library returned helper effects outside the sealed dataflow slot for `{operation}` ({})",
            super::instruction_adapter::sequence_description(&sequence)
        )));
    }

    let instruction = sequence.instruction;
    let metadata = instruction.instruction_metadata().ok_or_else(|| {
        FragmentValidationError::CapabilityUnavailable(format!(
            "instruction-library target `{operation}` has no checked catalog effect row"
        ))
    })?;
    let operands = instruction.register_operands();
    let destinations: Vec<_> = operands
        .iter()
        .filter(|operand| operand.usage == RuntimeOperandUsage::Destination)
        .collect();
    let actual_sources: Vec<_> = operands
        .iter()
        .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
        .collect();
    if !metadata.mnemonic().eq_ignore_ascii_case(operation)
        || !context.request.supports_instruction(operation)
        || metadata.has_control_flow()
        || metadata.reads_csr()
        || metadata.writes_csr()
        || metadata.touches_floating_point()
        || metadata.touches_vector_registers()
        || metadata.concurrency_semantics().is_some()
        || !instruction.memory_operands().is_empty()
        || destinations.len() != 1
        || actual_sources.len() != sources.len()
        || destinations[0].register.bank != RegisterBank::Integer
        || destinations[0].register.physical_number != destination
        || actual_sources
            .iter()
            .zip(sources)
            .any(|(operand, expected)| {
                operand.register.bank != RegisterBank::Integer
                    || operand.register.physical_number != *expected
            })
        || operands.iter().any(|operand| {
            operand.register.bank != RegisterBank::Integer
                || !matches!(
                    operand.usage,
                    RuntimeOperandUsage::Source | RuntimeOperandUsage::Destination
                )
        })
    {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "generated target `{instruction}` violates the bound ordinary integer dataflow slot"
        )));
    }
    if destination == 0 {
        return Err(FragmentValidationError::ResourceViolation(
            "instruction-library DATAFLOW slot cannot use x0 as a destination".into(),
        ));
    }
    if super::super::validate::random_body_may_raise_skippable_exception(&instruction) {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "generated target `{instruction}` can be skipped by the current random-body trap contract"
        )));
    }

    let before = emitter.register_version(destination);
    emitter.push_with_role(
        instruction,
        Some(destination),
        Some(MultihartComparisonEffect::ComparableRegister),
        emitter.default_alu_role(),
    );
    let after = emitter.register_version(destination);
    if after.version != before.version.wrapping_add(1) {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "generated target `{operation}` did not produce the requested x{destination} version"
        )));
    }
    Ok(())
}

/// Materialize the fixed-width producer/consumer relation selected by the
/// coverage scheduler. The catalog-derived witness makes an RV64 word
/// operation produce a sign-extended result with bit 31 set; a request-bound
/// full-width ALU cycle must consume that exact result before DONE.
fn emit_width_state_transition_tail(
    context: &FragmentBuildContext<'_>,
    plan: &SceneIntegerDataflowSlotPlan,
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
) -> Result<u8, FragmentValidationError> {
    let operation = plan.focused_first_opcode.as_deref().ok_or_else(|| {
        FragmentValidationError::CapabilityUnavailable(
            "width-state transition is missing its exact word-result opcode".into(),
        )
    })?;
    let witness = width_state_transition_input_witness(operation, context.request.xlen)
        .ok_or_else(|| {
            FragmentValidationError::CapabilityUnavailable(format!(
                "width-state transition opcode `{operation}` has no catalog-derived input witness"
            ))
        })?;
    let target_shape =
        focused_integer_alu_shape(operation, context.request.xlen).ok_or_else(|| {
            FragmentValidationError::CapabilityUnavailable(format!(
                "width-state transition opcode `{operation}` has no focused operand binding"
            ))
        })?;
    if target_shape.immediate.is_some() != witness.immediate.is_some() {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "width-state transition opcode `{operation}` does not match its catalog-derived immediate witness"
        )));
    }
    // The target witness and its producer chain must use the same ordinary
    // value/result/accumulator roles as the focused-target binder. The
    // ordinary pool also contains `address`, whose provider-relocated value
    // is not a valid deterministic dataflow input and is intentionally
    // rejected by that binder.
    let registers = dataflow_integer_registers(emitter);
    if registers.iter().copied().collect::<std::collections::BTreeSet<_>>().len() < 3 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "width-state transition needs distinct producer inputs and a compared destination"
                .into(),
        ));
    }
    let left_index = rng.index(registers.len());
    let left = registers[left_index];
    // OP-IMM-32 witnesses have only one GPR source. Do not initialize an
    // unrelated register between the left input and the target: Scene IR
    // verifies the exact source provenance at that boundary. The lower-level
    // binder still takes a `right` role for its common API, so alias it to the
    // real source for immediate forms (it is never bound as xs2 there).
    let right = if witness.immediate.is_some() {
        left
    } else {
        let mut right_index = rng.index(registers.len() - 1);
        if right_index >= left_index {
            right_index += 1;
        }
        registers[right_index]
    };
    let destination_candidates = registers
        .iter()
        .copied()
        .filter(|register| *register != left && (witness.immediate.is_some() || *register != right))
        .collect::<Vec<_>>();
    let destination = destination_candidates[rng.index(destination_candidates.len())];

    emitter.li(left, witness.left, None).map_err(emit_error)?;
    if witness.immediate.is_none() {
        emitter.li(right, witness.right, None).map_err(emit_error)?;
    }
    let result = emit_focused_target_in_slot_with_immediate(
        emitter,
        rng,
        operation,
        destination,
        left,
        right,
        AluSlotContract::LeftInput,
        FragmentInstructionRole::RandomBody,
        witness.immediate,
    )?;

    let full_width_consumers = context
        .request
        .supported_full_width_alu_consumer_opcodes()
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
    let mut consumer_plan = plan.clone();
    consumer_plan
        .opcode_domain
        .retain(|opcode| full_width_consumers.contains(&opcode.mnemonic));
    let mut consumers = AluOperationCycle::from_scene_plan(
        &consumer_plan,
        context.request,
        rng,
        context.spec.rng_scheme.uses_isolated_v3_behavior(),
    )?;
    if consumers.operations.is_empty() {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "width-state transition has no request-supported full-width consumer".into(),
        ));
    }
    // The relation manifest requires the word-result target to be followed
    // immediately by a full-width consumer. Some otherwise valid focused
    // consumer opcodes need a hidden input copy (or another binder step), so
    // using the random operation cycle for this first site can break that
    // adjacency on only one hart. Reserve a one-instruction `add` on the
    // normal RV64I path (or another plain catalog Binary op for a narrowed
    // request); the remaining chain still samples the full request-supported
    // consumer domain.
    let mut direct_consumer_plan = consumer_plan.clone();
    let has_add = direct_consumer_plan
        .opcode_domain
        .iter()
        .any(|opcode| opcode.mnemonic == "add");
    direct_consumer_plan.opcode_domain.retain(|opcode| {
        if has_add {
            opcode.mnemonic == "add"
        } else {
            matches!(
                integer_alu_shape(&opcode.mnemonic, context.request.xlen),
                Some(IntegerAluShape::Binary)
            )
        }
    });
    let direct_consumer = if direct_consumer_plan.opcode_domain.is_empty() {
        // Keep manually narrowed request domains usable when they expose a
        // full-width consumer but no generic one-instruction ALU form. The
        // exact site/provenance checks below still decide whether its first
        // emitted instruction establishes the required relation.
        consumers.next(rng)
    } else {
        let mut direct_consumers = AluOperationCycle::from_scene_plan(
            &direct_consumer_plan,
            context.request,
            rng,
            context.spec.rng_scheme.uses_isolated_v3_behavior(),
        )?;
        direct_consumers.next(rng)
    };
    let mut previous = result;
    for step in 0..plan.operation_budget.max(1) {
        let consumer = if step == 0 {
            direct_consumer.clone()
        } else {
            consumers.next(rng)
        };
        let destination = registers[rng.index(registers.len())];
        let right = registers[rng.index(registers.len())];
        emit_operation_in_slot_with_role(
            emitter,
            rng,
            &consumer,
            destination,
            previous,
            right,
            AluSlotContract::LeftInput,
            FragmentInstructionRole::RandomBody,
        )?;
        previous = destination;
    }
    Ok(previous)
}

/// Build a surrounding operation cycle that avoids consuming the focused
/// target's only occurrence in a weighted pass. When at least one alternative
/// is supported, this makes the emitted producer and consumer different
/// opcode work from the exact target. A one-opcode request remains usable as a
/// repeated producer/consumer chain of that opcode.
fn operation_cycle_around_focus(
    plan: &SceneIntegerDataflowSlotPlan,
    request: &FragmentProgramRequest,
    rng: &mut SplitMix64,
    diversify_rounds: bool,
) -> Result<AluOperationCycle, FragmentValidationError> {
    operation_cycle_around_target(
        plan,
        plan.focused_first_opcode.as_deref(),
        request,
        rng,
        diversify_rounds,
    )
}

fn operation_cycle_around_target(
    plan: &SceneIntegerDataflowSlotPlan,
    target: Option<&str>,
    request: &FragmentProgramRequest,
    rng: &mut SplitMix64,
    diversify_rounds: bool,
) -> Result<AluOperationCycle, FragmentValidationError> {
    let mut surrounding_plan = plan.clone();
    if let Some(target) = target {
        surrounding_plan
            .opcode_domain
            .retain(|opcode| opcode.mnemonic != target);
        if surrounding_plan.opcode_domain.is_empty() {
            surrounding_plan
                .opcode_domain
                .clone_from(&plan.opcode_domain);
        }
    }
    AluOperationCycle::from_scene_plan(&surrounding_plan, request, rng, diversify_rounds)
}

/// Resolve the descriptor's variant. An empty name selects the kind default;
/// any other name that matches no shape is an error rather than a silent
/// fallback, so a stale plan is rejected instead of rebuilt into a different
/// shape than it recorded.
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
        "dependent-branch" => dependent_branch(context, variant.name),
        "forward-diamond" => forward_diamond(context, variant.name),
        "bounded-loop" => bounded_loop(context, variant.name),
        "independent-chains" => independent_chains(context, variant.name),
        "waw-chain" => write_after_write_chain(context, variant.name),
        "dataflow-mesh" => dataflow_mesh(context, variant.name),
        _ => register_chain(context, variant.name),
    }
}

/// Emit a fixed-trip-count loop whose only backedge is controlled by a
/// protected counter initialized and decremented inside the sealed BODY. The
/// randomized dataflow instructions never write the counter, so an exception
/// skipped in the body cannot change the loop bound.
fn bounded_loop(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    const LOOP_TRIPS: i64 = B0_BOUNDED_LOOP_TRIP_COUNT as i64;
    let mut emitters = Vec::with_capacity(context.hart_count() as usize);
    for hart in 0..context.hart_count() {
        let mut emitter = emitter_for(hart, context);
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x424f_554e_4445_4400,
            0,
            0x424f_554e_4445_4400 ^ u64::from(hart),
        );
        seed_ordinary(context, &mut emitter, &mut rng)?;
        let ordinary = emitter.registers.ordinary();
        let counter = ordinary[0];
        let data_registers = &ordinary[1..];
        super::ready(&mut emitter, context)?;

        let (
            operation_budget,
            mut operations,
            focused_first_opcode,
            producer_target_consumer_complete,
        ) = if context.randomization_enabled() {
            let mut plan = plan_integer_dataflow_slot(context.request, context.spec)
                .map_err(FragmentValidationError::Request)?
                .ok_or_else(|| {
                    FragmentValidationError::CapabilityUnavailable(
                        "bounded-loop has no executable integer slot plan".into(),
                    )
                })?;
            apply_requested_alu_focus(&mut plan, context);
            let producer_target_consumer_complete = plan.producer_target_consumer_complete;
            let has_value_carrying_domain = !plan.opcode_domain.is_empty();
            let operations = if producer_target_consumer_complete || has_value_carrying_domain {
                Some(operation_cycle_around_focus(
                    &plan,
                    context.request,
                    &mut rng,
                    context.spec.rng_scheme.uses_isolated_v3_behavior(),
                )?)
            } else {
                None
            };
            let operation_budget =
                if !producer_target_consumer_complete && has_value_carrying_domain {
                    plan.operation_budget.max(2)
                } else {
                    plan.operation_budget
                };
            (
                operation_budget,
                operations,
                plan.focused_first_opcode,
                producer_target_consumer_complete,
            )
        } else {
            (
                1,
                Some(AluOperationCycle {
                    operations: vec!["add".into()],
                    forms: vec![AluOperationForm::Binary],
                    weights: vec![1.0],
                    order: vec!["add".into()],
                    next: 0,
                    diversify_forms: false,
                    last_emitted: None,
                    diversify_rounds: false,
                    has_refilled: false,
                }),
                None,
                false,
            )
        };

        emitter
            .li(counter, LOOP_TRIPS as u64, None)
            .map_err(emit_error)?;
        let loop_label = format!("{}_h{hart}_loop", context.label_stem);
        emitter.label(loop_label.clone());
        let mut previous = data_registers[0];
        // On every one of the three fixed trips, site 0 produces the input
        // consumed by focused site 1, and later sites consume that result. A
        // source-free exact target instead starts the per-trip chain and is
        // followed by request-supported value-carrying work when available.
        // The separately reserved loop counter alone controls the backedge.
        for step in 0..operation_budget {
            let target_only =
                !producer_target_consumer_complete && focused_first_opcode.is_some() && step == 0;
            let is_focused_target =
                producer_target_consumer_complete && focused_first_opcode.is_some() && step == 1;
            let operation = if target_only {
                focused_first_opcode.as_ref().unwrap().clone()
            } else if is_focused_target {
                focused_first_opcode.as_ref().unwrap().clone()
            } else {
                operations
                    .as_mut()
                    .ok_or_else(|| {
                        FragmentValidationError::CapabilityUnavailable(
                            "bounded-loop is missing a value-carrying operation cycle".into(),
                        )
                    })?
                    .next(&mut rng)
            };
            let destination = data_registers[rng.index(data_registers.len())];
            let right = data_registers[rng.index(data_registers.len())];
            emit_operation_in_slot(
                &mut emitter,
                &mut rng,
                &operation,
                destination,
                previous,
                right,
                if target_only {
                    AluSlotContract::FirstResult
                } else {
                    AluSlotContract::LeftInput
                },
            )?;
            if target_only || is_focused_target {
                if let Some(operations) = operations.as_mut() {
                    operations.note_emitted(&operation, &mut rng);
                }
            }
            previous = destination;
        }
        emitter
            .alu_imm("addi", counter, counter, -1)
            .map_err(emit_error)?;
        emitter.branch_not_zero(counter, loop_label);
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), ByteSet::new())
}

/// Emit a finite forward diamond whose two arms produce the same versioned GPR
/// frame before joining. The branch is deterministic per hart; hart zero
/// takes the first arm and hart one takes the second for the default split, so
/// both CFG paths are exercised by every generated pair. Each arm retains the
/// planned target opcode and may append one different pure-ALU consumer. The
/// selected final value stays deterministic across CPUs even when arm values
/// differ, because each hart executes a fixed program and predicate.
fn forward_diamond(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let mut emitters = Vec::with_capacity(context.hart_count() as usize);
    for hart in 0..context.hart_count() {
        let mut emitter = emitter_for(hart, context);
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x4449_414d_4f4e_4400,
            0,
            0x4449_414d_4f4e_4400 ^ u64::from(hart),
        );
        let mut plan = plan_integer_dataflow_slot(context.request, context.spec)
            .map_err(FragmentValidationError::Request)?
            .ok_or_else(|| {
                FragmentValidationError::CapabilityUnavailable(
                    "forward-diamond requires an enabled randomized ALU slot".into(),
                )
            })?;
        apply_requested_alu_focus(&mut plan, context);
        let mut target_cycle = if plan.producer_target_consumer_complete {
            Some(AluOperationCycle::from_scene_plan(
                &plan,
                context.request,
                &mut rng,
                context.spec.rng_scheme.uses_isolated_v3_behavior(),
            )?)
        } else {
            None
        };
        let target_operation = if let Some(focused) = &plan.focused_first_opcode {
            focused.clone()
        } else {
            target_cycle
                .as_mut()
                .ok_or_else(|| {
                    FragmentValidationError::CapabilityUnavailable(
                        "forward-diamond target-only slot is missing its exact target".into(),
                    )
                })?
                .next(&mut rng)
        };
        // CFG-1 can carry a short value chain down each arm. Keep the first
        // instruction in both arms equal to the planned target (so a
        // mandatory target retires regardless of the selected edge), then
        // optionally add one independently selected ordinary ALU consumer to
        // each arm. Requiring the same destination and a source-consuming
        // second operation makes the two path frames directly comparable at
        // the join. The typed-stream verifier re-derives every property.
        let mut continuation_domain = plan
            .opcode_domain
            .iter()
            .filter_map(|opcode| {
                integer_alu_shape(&opcode.mnemonic, context.request.xlen)
                    .filter(|shape| AluSlotContract::LeftInput.permits(*shape, false))
                    .map(|_| opcode.mnemonic.clone())
            })
            .collect::<Vec<_>>();
        continuation_domain.sort();
        continuation_domain.dedup();
        if continuation_domain.len() > 1 {
            continuation_domain.retain(|operation| operation != &target_operation);
        }
        let arm_continuations = if continuation_domain.is_empty()
            || plan.operation_budget
                < (if plan.producer_target_consumer_complete { 4 } else { 3 })
        {
            None
        } else {
            let first = continuation_domain[rng.index(continuation_domain.len())].clone();
            let second = if continuation_domain.len() > 1 {
                let alternatives = continuation_domain
                    .iter()
                    .filter(|operation| operation.as_str() != first.as_str())
                    .collect::<Vec<_>>();
                alternatives[rng.index(alternatives.len())].to_string()
            } else {
                first.clone()
            };
            Some((first, second))
        };
        let mut operations = Some(operation_cycle_around_target(
            &plan,
            Some(&target_operation),
            context.request,
            &mut rng,
            context.spec.rng_scheme.uses_isolated_v3_behavior(),
        )?);
        let [mut condition, mut target, mut left, mut right] = emitter.registers.ordinary();
        let target_reads_destination =
            focused_integer_alu_shape(&target_operation, context.request.xlen)
                .is_some_and(|shape| shape.reads_destination);
        seed_ordinary(context, &mut emitter, &mut rng)?;
        if let Some(mnemonic) = context.spec.focused_branch_opcode.as_deref() {
            if context
                .request
                .conditional_branch_uses_compressed_registers(mnemonic)
            {
                let roles = emitter.registers.ordinary();
                condition = *roles
                    .iter()
                    .find(|register| (8..=15).contains(*register))
                    .ok_or_else(|| {
                        FragmentValidationError::CapabilityUnavailable(
                            "compressed conditional branch requires an x8..x15 ordinary source"
                                .into(),
                        )
                    })?;
                let mut remaining = roles.into_iter().filter(|register| *register != condition);
                target = remaining.next().expect("four distinct ordinary roles");
                left = remaining.next().expect("four distinct ordinary roles");
                right = remaining.next().expect("four distinct ordinary roles");
            }
            // Branch inputs come from this hart's deterministic INIT state.
            // The path may differ by opcode, but both forward arms merge to
            // the same value and cannot affect termination.
            emitter.li(condition, 0, None).map_err(emit_error)?;
            if context.request.conditional_branch_source_count(mnemonic) == Some(2) {
                emitter.li(right, 1, None).map_err(emit_error)?;
            }
        } else {
            emitter
                .li(condition, u64::from(hart != 0), None)
                .map_err(emit_error)?;
        }
        super::ready(&mut emitter, context)?;

        let stream_checkpoint = context.random_stream_checkpoint();
        let mut body_operations = operations;
        let arm_depth = if arm_continuations.is_some() { 2 } else { 1 };
        let pre_join_operations = if plan.producer_target_consumer_complete {
            1 + arm_depth
        } else {
            arm_depth
        };
        let post_join_operations = plan
            .operation_budget
            .saturating_sub(pre_join_operations)
            .max(1);
        let mut resource_allocator = FragmentResourceAllocator::new(&context.spec.resources)
            .map_err(|error| {
                FragmentValidationError::ResourceViolation(error.to_string())
            })?;
        // The fixed split/jump/labels are emitted by this same atomic body
        // builder so a failed randomized candidate cannot leave only one arm
        // behind. They remain exact CFG scaffold; producer, arm and post-join
        // GPR operations are selected from the resolved randomized ALU plan.
        context.with_candidate_using_resource_state(
            &mut emitter,
            &mut rng,
            stream_checkpoint,
            &mut body_operations,
            &mut resource_allocator,
            |emitter, rng, operations, resources| {
                resources
                    .reserve_register_list(
                        hart,
                        FragmentRegisterRole::Writable,
                        format!("reg-forward-diamond-h{hart}-roles"),
                        &[condition, target, left, right],
                    )
                    .map_err(|error| {
                        FragmentValidationError::ResourceViolation(error.to_string())
                    })?;
                // A value-carrying target is surrounded by a producer and
                // consumer. A source-free exact target is consumed after join.
                if plan.producer_target_consumer_complete {
                    let producer_operation = operations
                        .as_mut()
                        .expect("a complete diamond has a surrounding opcode cycle")
                        .next(rng);
                    let producer_start = emitter.instructions().len();
                    emit_operation_in_slot(
                        emitter,
                        rng,
                        &producer_operation,
                        left,
                        left,
                        right,
                        AluSlotContract::LeftInput,
                    )?;
                    if emitter.instructions().len() != producer_start + 1 {
                        return Err(FragmentValidationError::CapabilityUnavailable(
                            "forward-diamond producer needs operand adaptation and cannot remain one ALU site"
                                .into(),
                        ));
                    }
                }

                let stem = format!("{}_h{hart}_diamond", context.label_stem);
                let alternate = format!("{stem}_alternate");
                let join = format!("{stem}_join");
                if let Some(mnemonic) = context.spec.focused_branch_opcode.as_deref() {
                    let second = (context
                        .request
                        .conditional_branch_source_count(mnemonic)
                        == Some(2))
                    .then_some(right);
                    emitter
                        .conditional_branch(mnemonic, condition, second, alternate.clone())
                        .map_err(emit_error)?;
                } else {
                    emitter.branch_not_zero(condition, alternate.clone());
                }
                // For a tied-destination target, use the branch-entry
                // producer register directly so both paths start the target
                // from the same certified version.
                let target = if target_reads_destination { left } else { target };
                let first_arm_start = emitter.instructions().len();
                emit_operation_in_slot(
                    emitter,
                    rng,
                    &target_operation,
                    target,
                    left,
                    right,
                    if matches!(
                        integer_alu_shape(&target_operation, context.request.xlen),
                        Some(IntegerAluShape::ImmediateOnly { .. })
                    ) {
                        AluSlotContract::FirstResult
                    } else {
                        AluSlotContract::LeftInput
                    },
                )?;
                if emitter.instructions().len() != first_arm_start + 1 {
                    return Err(FragmentValidationError::CapabilityUnavailable(
                        "forward-diamond target needs operand adaptation and cannot remain one instruction per arm"
                            .into(),
                    ));
                }
                operations
                    .as_mut()
                    .expect("every diamond target has a surrounding opcode cycle")
                    .note_emitted(&target_operation, rng);
                if let Some((first_continuation, _)) = &arm_continuations {
                    let continuation_start = emitter.instructions().len();
                    emit_operation_in_slot(
                        emitter,
                        rng,
                        first_continuation,
                        target,
                        target,
                        right,
                        AluSlotContract::LeftInput,
                    )?;
                    if emitter.instructions().len() != continuation_start + 1 {
                        return Err(FragmentValidationError::CapabilityUnavailable(
                            "forward-diamond arm continuation needs operand adaptation and cannot remain one GPR ALU site"
                                .into(),
                        ));
                    }
                }
                emitter.jump(join.clone());
                emitter.label(alternate);
                let second_arm_start = emitter.instructions().len();
                emit_operation_in_slot(
                    emitter,
                    rng,
                    &target_operation,
                    target,
                    left,
                    right,
                    if matches!(
                        integer_alu_shape(&target_operation, context.request.xlen),
                        Some(IntegerAluShape::ImmediateOnly { .. })
                    ) {
                        AluSlotContract::FirstResult
                    } else {
                        AluSlotContract::LeftInput
                    },
                )?;
                if emitter.instructions().len() != second_arm_start + 1 {
                    return Err(FragmentValidationError::CapabilityUnavailable(
                        "forward-diamond alternate target needs operand adaptation and cannot remain one GPR ALU site"
                            .into(),
                    ));
                }
                if let Some((_, second_continuation)) = &arm_continuations {
                    let continuation_start = emitter.instructions().len();
                    emit_operation_in_slot(
                        emitter,
                        rng,
                        second_continuation,
                        target,
                        target,
                        right,
                        AluSlotContract::LeftInput,
                    )?;
                    if emitter.instructions().len() != continuation_start + 1 {
                        return Err(FragmentValidationError::CapabilityUnavailable(
                            "forward-diamond alternate continuation needs operand adaptation and cannot remain one GPR ALU site"
                                .into(),
                        ));
                    }
                }
                emitter.label(join);

                // Both arms now have complete, independently generated
                // source-ordered dataflow sequences. Returning from the
                // transaction only follows complete emission of both arms
                // and the post-join export chain; finish_fragment then seals
                // and revalidates the CFG before exposing the PairFragment.
                let mut previous = target;
                for _ in 0..post_join_operations {
                    let operation = operations
                        .as_mut()
                        .expect("every diamond target has a value-carrying consumer domain")
                        .next(rng);
                    let destination = emitter.registers.ordinary()[rng.index(4)];
                    let right = emitter.registers.ordinary()[rng.index(4)];
                    emit_operation_in_slot(
                        emitter,
                        rng,
                        &operation,
                        destination,
                        previous,
                        right,
                        AluSlotContract::LeftInput,
                    )?;
                    previous = destination;
                }
                Ok(())
            },
        )?;
        emit_forward_diamond_must_not_retire_capsule(context, &mut emitter)?;
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), ByteSet::new())
}

/// Add one negative-path site after the randomized diamond export chain for
/// the V35 isolated RNG scheme. The register-zero branch is statically always
/// taken, so the EBREAK is a source-level BODY instruction that cannot retire
/// on any legal path. Keeping this capsule outside the random ALU span leaves
/// the target/value-flow plan unchanged; older schemes, budget-zero and
/// randomization-off instances retain their original fixed stream.
fn emit_forward_diamond_must_not_retire_capsule(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
) -> Result<(), FragmentValidationError> {
    if !context.randomization_enabled()
        || !context.spec.rng_scheme.uses_isolated_v35_behavior()
    {
        return Ok(());
    }
    let skip_label = format!("{}_h{}_mnr_skip", context.label_stem, emitter.hart);
    let ebreak = RiscvInstruction::decode_asm_with_context("ebreak", emitter.decode_context())
        .map_err(|error| FragmentValidationError::Request(error.to_string()))?;
    emitter
        .push_must_not_retire_path(ebreak, skip_label)
        .map_err(emit_error)?;
    Ok(())
}

/// Seed every ordinary role the body reads from an immediate, then run the
/// chain. A register fragment must not depend on a symbol address, so the only
/// inputs are generator constants.
fn seed_ordinary(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
) -> Result<(), FragmentValidationError> {
    let randomized_v3 =
        context.randomization_enabled() && context.spec.rng_scheme.uses_isolated_v3_behavior();
    if randomized_v3 {
        // Keep INIT operand selection independent from the target/consumer
        // slot stream. The boundary mixture deliberately reaches zero, all
        // ones, signed limits and sparse bits far more often than uniform
        // random 64-bit constants while preserving a random-bit lane.
        let mut init_rng = context.rng_for_slot(emitter.hart, 0x494e_4954_5f47_5052, 0);
        for register in emitter.registers.ordinary() {
            let value = random_boundary_input(&mut init_rng, emitter.xlen.bits());
            emitter.li(register, value, None).map_err(emit_error)?;
        }
    } else {
        // Preserve legacy replay and budget-zero fixed-scene output exactly.
        for register in emitter.registers.ordinary() {
            emitter
                .li(register, rng.constant(), None)
                .map_err(emit_error)?;
        }
    }
    Ok(())
}

fn random_boundary_input(rng: &mut SplitMix64, bits: u8) -> u64 {
    let width_mask = if bits >= 64 {
        u64::MAX
    } else {
        (1u64 << bits) - 1
    };
    let sign_bit = 1u64 << (bits - 1);
    match rng.below(8) {
        0 => 0,
        1 => width_mask,
        2 => 1,
        3 => width_mask - 1,
        4 => sign_bit,
        5 => sign_bit - 1,
        6 => 1u64 << rng.below(u64::from(bits)),
        _ => rng.next_u64() & width_mask,
    }
}

/// Vary the destination version relationship in a two-live-value ALU chain.
/// The previous result always remains a source, but the destination can update
/// that same register, overwrite the secondary source, or use another
/// ordinary GPR. This exercises legal in-place and WAW-style register renaming
/// while preserving a real producer-to-consumer edge at every site.
fn choose_chain_destination(
    registers: &[u8],
    previous: u8,
    secondary: u8,
    rng: &mut SplitMix64,
) -> u8 {
    match rng.index(4) {
        0 => previous,
        1 => secondary,
        2 => {
            let fresh_count = registers
                .iter()
                .filter(|register| **register != previous && **register != secondary)
                .count();
            if fresh_count == 0 {
                registers[rng.index(registers.len())]
            } else {
                let selected = rng.index(fresh_count);
                registers
                    .iter()
                    .copied()
                    .filter(|register| *register != previous && *register != secondary)
                    .nth(selected)
                    .expect("fresh destination index is within the filtered register set")
            }
        }
        _ => registers[rng.index(registers.len())],
    }
}

/// Select B0 operations in weighted permutations. Every admitted positive-
/// weight mnemonic appears once in a pass before any mnemonic repeats; an
/// explicit zero weight removes it from every pass. With randomization on,
/// operand forms are interleaved so a short slot can cover more than one
/// encoding form when the request supports them. Weights influence ordering,
/// never the number of occurrences. The request's ALU list is XLEN/ISA-bound.
#[derive(Clone)]
pub(super) struct AluOperationCycle {
    operations: Vec<String>,
    forms: Vec<AluOperationForm>,
    weights: Vec<f64>,
    order: Vec<String>,
    next: usize,
    diversify_forms: bool,
    /// The last emitted mnemonic, used to avoid an avoidable duplicate at a
    /// round boundary when more than one opcode is available.
    last_emitted: Option<String>,
    /// New round-order diversification is enabled only for the versioned
    /// isolated RNG scheme; legacy records retain their original stream.
    diversify_rounds: bool,
    /// V3 gives each supported operand form a fair chance at the beginning
    /// of a short body. This records whether the initial cycle has already
    /// been emitted so later full cycles can still avoid boundary repeats.
    has_refilled: bool,
}

/// Operand-form buckets let short random slots exercise more than one
/// encoding shape when the request supports them. The mnemonic domain still
/// comes solely from the request, and every positive-weight opcode appears
/// once per pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AluOperationForm {
    Binary,
    SignedImmediate,
    UnsignedImmediate,
    ShiftAmountImmediate,
    Unary,
    ImmediateOnly,
}

impl AluOperationForm {
    fn from_shape(shape: IntegerAluShape) -> Self {
        match shape {
            IntegerAluShape::Binary => Self::Binary,
            IntegerAluShape::Immediate { kind, .. } => match kind {
                ImmediateKind::Signed => Self::SignedImmediate,
                ImmediateKind::Unsigned => Self::UnsignedImmediate,
                ImmediateKind::ShiftAmount => Self::ShiftAmountImmediate,
                _ => unreachable!("integer ALU shapes admit only scalar integer immediates"),
            },
            IntegerAluShape::Unary => Self::Unary,
            IntegerAluShape::ImmediateOnly { .. } => Self::ImmediateOnly,
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Binary => 0,
            Self::SignedImmediate => 1,
            Self::UnsignedImmediate => 2,
            Self::ShiftAmountImmediate => 3,
            Self::Unary => 4,
            Self::ImmediateOnly => 5,
        }
    }
}

impl AluOperationCycle {
    pub(super) fn new(
        context: &FragmentBuildContext<'_>,
        rng: &mut SplitMix64,
    ) -> Result<Self, FragmentValidationError> {
        Self::for_slot(context, rng, AluSlotContract::LeftInput)
    }

    /// Construct the operation cycle from the scene's resolved executable
    /// plan. This keeps the emitted opcode set and weights tied to the same
    /// contract recorded for the scene slot; focused targets are emitted by
    /// the caller between a producer and a consumer.
    fn from_scene_plan(
        plan: &SceneIntegerDataflowSlotPlan,
        request: &FragmentProgramRequest,
        rng: &mut SplitMix64,
        diversify_rounds: bool,
    ) -> Result<Self, FragmentValidationError> {
        let operations: Vec<String> = plan
            .opcode_domain
            .iter()
            .map(|opcode| opcode.mnemonic.clone())
            .collect();
        let forms: Vec<AluOperationForm> = operations
            .iter()
            .map(|operation| {
                request
                    .supports_instruction(operation)
                    .then(|| {
                        integer_alu_shape(operation, request.xlen).or_else(|| {
                            randomized_focused_integer_alu_shape(operation, request.xlen)
                                .map(|shape| shape.dataflow)
                        })
                    })
                    .flatten()
                    .map(AluOperationForm::from_shape)
                    .ok_or_else(|| {
                        FragmentValidationError::Request(format!(
                            "scene ALU opcode `{operation}` is unsupported by the bound ISA request or has no XLEN-specific operand form"
                        ))
                    })
            })
            .collect::<Result<_, _>>()?;
        let weights: Vec<f64> = plan
            .opcode_domain
            .iter()
            .map(|opcode| opcode.weight)
            .collect();
        if operations.is_empty() {
            return Err(FragmentValidationError::CapabilityUnavailable(
                "scene slot plan has no value-carrying operation cycle".into(),
            ));
        }
        let mut cycle = Self {
            operations,
            forms,
            weights,
            order: Vec::new(),
            next: 0,
            diversify_forms: true,
            last_emitted: None,
            diversify_rounds,
            has_refilled: false,
        };
        cycle.refill(rng);
        Ok(cycle)
    }

    /// Restrict the weighted cycle to operations that can keep the slot's
    /// required sources live. An infeasible caller-defined domain is rejected
    /// rather than silently dropping a load or substituting an unrequested op.
    pub(super) fn for_slot(
        context: &FragmentBuildContext<'_>,
        rng: &mut SplitMix64,
        contract: AluSlotContract,
    ) -> Result<Self, FragmentValidationError> {
        Self::for_slot_with_weights(context, rng, contract, true)
    }

    /// Construct a slot from every request-supported operation satisfying the
    /// operand contract, ignoring descriptor opcode weights. The mesh uses
    /// this for its structural binary nodes when an exact opcode target is
    /// reserved for its separate producer slot.
    fn for_slot_with_weights(
        context: &FragmentBuildContext<'_>,
        rng: &mut SplitMix64,
        contract: AluSlotContract,
        honor_descriptor_weights: bool,
    ) -> Result<Self, FragmentValidationError> {
        if !context.randomization_enabled() {
            // Builders may construct their slot helper even when a zero
            // budget means no slot iteration. A simple binary fallback keeps
            // fixed builders independent of random-slot feasibility.
            return Ok(Self {
                operations: vec!["xor".to_string()],
                forms: vec![AluOperationForm::Binary],
                weights: vec![1.0],
                order: vec!["xor".to_string()],
                next: 0,
                diversify_forms: false,
                last_emitted: None,
                diversify_rounds: false,
                has_refilled: false,
            });
        }
        let operations_and_forms: Vec<(String, AluOperationForm)> = context
            .request
            .alu_ops
            .iter()
            .filter_map(|operation| {
                if !context.request.supports_instruction(operation) {
                    return None;
                }
                let (shape, reads_destination) =
                    if let Some(shape) = integer_alu_shape(operation, context.request.xlen) {
                        (shape, false)
                    } else {
                        let shape =
                            randomized_focused_integer_alu_shape(operation, context.request.xlen)?;
                        (shape.dataflow, shape.reads_destination)
                    };
                if !contract.permits(shape, reads_destination) {
                    return None;
                }
                Some((operation.clone(), AluOperationForm::from_shape(shape)))
            })
            .collect();
        let operations: Vec<String> = operations_and_forms
            .iter()
            .map(|(operation, _)| operation.clone())
            .collect();
        let forms: Vec<AluOperationForm> =
            operations_and_forms.iter().map(|(_, form)| *form).collect();
        let weights: Vec<f64> = operations
            .iter()
            .map(|operation| {
                if honor_descriptor_weights {
                    context
                        .spec
                        .opcode_weights
                        .get(operation)
                        .copied()
                        .unwrap_or(1.0)
                } else {
                    1.0
                }
            })
            .collect();
        if !weights.iter().any(|weight| *weight > 0.0) {
            return Err(FragmentValidationError::CapabilityUnavailable(format!(
                "the descriptor has no positive-weight ALU operation for slot contract {contract:?}"
            )));
        }
        let mut cycle = Self {
            operations,
            forms,
            weights,
            order: Vec::new(),
            next: 0,
            diversify_forms: true,
            last_emitted: None,
            diversify_rounds: context.spec.rng_scheme.uses_isolated_v3_behavior(),
            has_refilled: false,
        };
        cycle.refill(rng);
        Ok(cycle)
    }

    fn refill(&mut self, rng: &mut SplitMix64) {
        if self.diversify_forms {
            // V3 balances the first pass across the operand forms that are
            // actually legal for this request. Older RNG schemes retain the
            // historical weighted form ordering for replay compatibility.
            self.refill_form_diverse_with_uniform_forms(rng, self.diversify_rounds);
        } else {
            self.refill_legacy(rng);
        }
        // A whole-cycle rotation improves long bodies at round boundaries,
        // but can start a short first pass halfway through a form run and
        // hide other supported forms. Preserve the form-balanced V3 prefix
        // on the initial pass, then diversify subsequent round boundaries.
        if self.diversify_rounds && self.has_refilled {
            self.diversify_round_boundary(rng);
        }
        self.has_refilled = true;
        self.next = 0;
    }

    /// Vary the starting point across seeds and avoid an avoidable repeated
    /// opcode at round boundaries. Each pass still contains every positive-
    /// weight request-supported mnemonic exactly once; weights affect order,
    /// never opcode frequency. A two-mnemonic domain keeps its independently
    /// randomized order because strict boundary de-duplication would force a
    /// fixed alternation. A single mnemonic consumes no additional randomness.
    fn diversify_round_boundary(&mut self, rng: &mut SplitMix64) {
        if self.order.len() < 2 || !self.order.iter().any(|op| op != &self.order[0]) {
            return;
        }

        // A uniform cyclic starting point gives short slots better coverage
        // across seeds even when descriptor weights heavily favor one opcode.
        let offset = rng.index(self.order.len());
        self.order.rotate_left(offset);

        let mut distinct_mnemonics = Vec::new();
        for operation in &self.order {
            if !distinct_mnemonics.contains(&operation.as_str()) {
                distinct_mnemonics.push(operation.as_str());
            }
        }
        if distinct_mnemonics.len() <= 2 {
            return;
        }

        if self.last_emitted.as_ref() == self.order.first() {
            let last_emitted = self
                .last_emitted
                .as_ref()
                .expect("a matching first opcode has a previous emission");
            let candidates: Vec<usize> = (1..self.order.len())
                .filter(|index| &self.order[*index] != last_emitted)
                .collect();
            if !candidates.is_empty() {
                let index = candidates[rng.index(candidates.len())];
                self.order.swap(0, index);
            }
        }
    }

    /// Preserve the pre-diversification stream exactly for fixed/off-mode
    /// slots. In particular, its fallback XOR and RNG consumption stay
    /// unchanged.
    fn refill_legacy(&mut self, rng: &mut SplitMix64) {
        let maximum = self.weights.iter().copied().fold(0.0f64, f64::max);
        let mut remaining: Vec<usize> = self
            .weights
            .iter()
            .enumerate()
            .filter_map(|(index, weight)| (*weight > 0.0).then_some(index))
            .collect();
        self.order.clear();
        self.order.reserve(remaining.len());

        // Weighted sampling without replacement produces one randomized pass.
        // Normalize by the largest weight to avoid overflow for finite weights.
        while !remaining.is_empty() {
            let total: f64 = remaining
                .iter()
                .map(|index| self.weights[*index] / maximum)
                .sum();
            let mut pick = (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64 * total;
            let selected = remaining
                .iter()
                .position(|index| {
                    let weight = self.weights[*index] / maximum;
                    if pick < weight {
                        true
                    } else {
                        pick -= weight;
                        false
                    }
                })
                // Guard against floating-point rounding at the upper endpoint.
                .unwrap_or(remaining.len() - 1);
            self.order
                .push(self.operations[remaining.remove(selected)].clone());
        }
    }

    /// V3 variant of the form-aware cycle. Every request-supported mnemonic
    /// still appears exactly once per weighted pass, and weights still order
    /// mnemonics within their architectural form. The form order itself is
    /// uniform, so a large binary-op domain cannot crowd immediate, shift or
    /// unary forms out of compact generated bodies.
    fn refill_form_diverse_with_uniform_forms(
        &mut self,
        rng: &mut SplitMix64,
        uniform_forms: bool,
    ) {
        self.order.clear();
        self.order.reserve(self.operations.len());
        let mut remaining_by_form: [Vec<usize>; 6] = std::array::from_fn(|_| Vec::new());
        for (index, weight) in self.weights.iter().enumerate() {
            if *weight > 0.0 {
                remaining_by_form[self.forms[index].index()].push(index);
            }
        }

        let mut order_by_form: [Vec<usize>; 6] = std::array::from_fn(|_| Vec::new());
        for form_index in 0..remaining_by_form.len() {
            let remaining = &mut remaining_by_form[form_index];
            while !remaining.is_empty() {
                let maximum = remaining
                    .iter()
                    .map(|index| self.weights[*index])
                    .fold(0.0f64, f64::max);
                let total: f64 = remaining
                    .iter()
                    .map(|index| self.weights[*index] / maximum)
                    .sum();
                let mut pick = (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64 * total;
                let selected = remaining
                    .iter()
                    .position(|index| {
                        let weight = self.weights[*index] / maximum;
                        if pick < weight {
                            true
                        } else {
                            pick -= weight;
                            false
                        }
                    })
                    .unwrap_or(remaining.len() - 1);
                order_by_form[form_index].push(remaining.remove(selected));
            }
        }

        let mut remaining_forms: Vec<usize> = (0..order_by_form.len())
            .filter(|form_index| !order_by_form[*form_index].is_empty())
            .collect();
        let form_order = if uniform_forms {
            // Fisher-Yates over only the forms represented in this request's
            // executable slot. No architecture allowlist or unsupported form
            // can enter the cycle.
            for index in (1..remaining_forms.len()).rev() {
                let selected = rng.index(index + 1);
                remaining_forms.swap(index, selected);
            }
            remaining_forms
        } else {
            // Preserve the older weighted form ordering byte-for-byte for
            // LegacyV1 and IsolatedV2 descriptors.
            let mut order = Vec::with_capacity(remaining_forms.len());
            while !remaining_forms.is_empty() {
                let maximum = remaining_forms
                    .iter()
                    .flat_map(|form_index| order_by_form[*form_index].iter())
                    .map(|index| self.weights[*index])
                    .fold(0.0f64, f64::max);
                let form_weights: Vec<f64> = remaining_forms
                    .iter()
                    .map(|form_index| {
                        order_by_form[*form_index]
                            .iter()
                            .map(|index| self.weights[*index] / maximum)
                            .sum()
                    })
                    .collect();
                let total: f64 = form_weights.iter().sum();
                let mut pick = (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64 * total;
                let selected = form_weights
                    .iter()
                    .position(|weight| {
                        if pick < *weight {
                            true
                        } else {
                            pick -= *weight;
                            false
                        }
                    })
                    .unwrap_or(remaining_forms.len() - 1);
                order.push(remaining_forms.remove(selected));
            }
            order
        };
        let mut offset_by_form = [0usize; 6];
        loop {
            let mut emitted = false;
            for form_index in form_order.iter().copied() {
                let offset = offset_by_form[form_index];
                if let Some(operation_index) = order_by_form[form_index].get(offset).copied() {
                    self.order.push(self.operations[operation_index].clone());
                    offset_by_form[form_index] += 1;
                    emitted = true;
                }
            }
            if !emitted {
                break;
            }
        }
    }

    /// Record an ALU mnemonic inserted by the caller between cycle-selected
    /// operations, such as an explicitly focused target.
    pub(super) fn note_emitted(&mut self, operation: &str, rng: &mut SplitMix64) {
        self.last_emitted = Some(operation.to_string());
        if !self.diversify_rounds || self.next != 0 || self.order.first().is_none() {
            return;
        }
        if self.order.first().is_some_and(|first| first == operation) {
            let candidates: Vec<usize> = (1..self.order.len())
                .filter(|index| self.order[*index] != operation)
                .collect();
            if !candidates.is_empty() {
                let index = candidates[rng.index(candidates.len())];
                self.order.swap(0, index);
            }
        }
    }

    pub(super) fn next(&mut self, rng: &mut SplitMix64) -> String {
        if self.next == self.order.len() {
            self.refill(rng);
        }
        let operation = self.order[self.next].clone();
        self.next += 1;
        self.note_emitted(&operation, rng);
        operation
    }

    /// Whether this positive-weight slot can emit a plain catalogued GPR
    /// operation. A few users keep one other architectural value live while
    /// constructing an address; focused tied-destination instructions need
    /// operand adaptation and therefore are not safe in that narrow role.
    pub(super) fn has_positive_base_integer_operation(
        &self,
        xlen: riscv_instruction_types::XLen,
    ) -> bool {
        self.operations
            .iter()
            .zip(&self.weights)
            .any(|(operation, weight)| {
                *weight > 0.0 && integer_alu_shape(operation, xlen).is_some()
            })
    }

    /// Select the next positive-weight base integer operation from the same
    /// weighted cycle, skipping catalogued focused operations whose operand
    /// adapters may write auxiliary GPRs. The bounded scan crosses at most one
    /// cycle boundary because construction has already established a nonempty
    /// eligible operation set.
    pub(super) fn next_positive_base_integer_operation(
        &mut self,
        rng: &mut SplitMix64,
        xlen: riscv_instruction_types::XLen,
    ) -> Option<String> {
        if !self.has_positive_base_integer_operation(xlen) {
            return None;
        }
        let attempts = self.order.len().saturating_mul(2).max(1);
        (0..attempts).find_map(|_| {
            let operation = self.next(rng);
            integer_alu_shape(&operation, xlen)
                .is_some()
                .then_some(operation)
        })
    }
}

/// Emit the exact selected catalog mnemonic. In particular, an `add` goal must
/// not silently become `addi`: both forms may be supported by the request, and
/// the coverage manifest must describe the instruction that was selected.
/// Immediate mnemonics are independently derived as catalog candidates.
pub(super) fn emit_operation(
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
    operation: &str,
    destination: u8,
    left: u8,
    right: u8,
    _immediate_slot: bool,
) -> Result<(), FragmentValidationError> {
    emit_operation_in_slot(
        emitter,
        rng,
        operation,
        destination,
        left,
        right,
        AluSlotContract::LeftInput,
    )
}

/// Emit one real ALU instruction and check its decoded architectural operands
/// against the slot before committing it to the fragment. In particular,
/// neither an immediate substitution nor an intrinsically unary operation can
/// erase the required loaded input of a two-input consumer.
pub(super) fn emit_operation_in_slot(
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
    operation: &str,
    destination: u8,
    left: u8,
    right: u8,
    contract: AluSlotContract,
) -> Result<(), FragmentValidationError> {
    emit_operation_in_slot_with_role(
        emitter,
        rng,
        operation,
        destination,
        left,
        right,
        contract,
        emitter.default_alu_role(),
    )
}

/// Emit a validated ALU operation with an explicit lifecycle role. This is
/// used for request-randomized operations that build deterministic INIT data:
/// the opcode is selected from the requested ISA, while the emitted result is
/// still part of the required initialization protocol before READY.
pub(super) fn emit_operation_in_slot_with_role(
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
    operation: &str,
    destination: u8,
    left: u8,
    right: u8,
    contract: AluSlotContract,
    role: FragmentInstructionRole,
) -> Result<(), FragmentValidationError> {
    emitter.with_candidate(rng, |emitter, rng| {
        emit_operation_in_slot_candidate(
            emitter,
            rng,
            operation,
            destination,
            left,
            right,
            contract,
            role,
        )
    })
}

/// Candidate body for [`emit_operation_in_slot_with_role`]. The caller wraps
/// this in a HartEmitter/RNG transaction because focused operands may require
/// temporary copies before the final instruction's decoded effects and
/// post-write versions have both been checked.
fn emit_operation_in_slot_candidate(
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
    operation: &str,
    destination: u8,
    left: u8,
    right: u8,
    contract: AluSlotContract,
    role: FragmentInstructionRole,
) -> Result<(), FragmentValidationError> {
    let Some(shape) = integer_alu_shape(operation, emitter.xlen) else {
        let focused =
            randomized_focused_integer_alu_shape(operation, emitter.xlen).ok_or_else(|| {
                FragmentValidationError::Request(format!(
                    "`{operation}` is not a catalog-derived randomized integer dataflow operation"
                ))
            })?;
        if !contract.permits(focused.dataflow, focused.reads_destination) {
            return Err(FragmentValidationError::CapabilityUnavailable(format!(
                "ALU operation `{operation}` cannot satisfy slot contract {contract:?}"
            )));
        }
        let emitted_destination = emit_focused_target_in_slot(
            emitter,
            rng,
            operation,
            destination,
            left,
            right,
            contract,
            role,
        )?;
        // The focused binder may need a register accepted by a constrained
        // encoding. Copy its result back to the slot's requested destination
        // so existing recurrence builders keep consuming the intended value.
        if emitted_destination != destination {
            emit_focused_input_copy(emitter, destination, emitted_destination, role)?;
        }
        return Ok(());
    };
    if !contract.permits(shape, false) {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "ALU operation `{operation}` cannot satisfy slot contract {contract:?}"
        )));
    }
    let text = match shape {
        IntegerAluShape::Unary => format!("{operation} x{destination}, x{left}"),
        IntegerAluShape::Immediate { kind, bits } => {
            let immediate = if emitter.randomize_boundary_alu_immediates() {
                sample_boundary_biased_alu_immediate(kind, bits, rng)
            } else {
                sample_legacy_alu_immediate(kind, bits, rng)
            };
            format!("{operation} x{destination}, x{left}, {immediate}")
        }
        IntegerAluShape::ImmediateOnly { kind, bits } => {
            let immediate = if emitter.randomize_boundary_alu_immediates() {
                sample_boundary_biased_alu_immediate(kind, bits, rng)
            } else {
                sample_legacy_alu_immediate(kind, bits, rng)
            };
            format!("{operation} x{destination}, {immediate}")
        }
        IntegerAluShape::Binary => {
            // Keep the previous slot value in the dependency edge while
            // varying which architectural source field carries it. This is
            // observable for non-commutative operations (sub/div/shifts as
            // well as extension-provided GPR operations) and exercises both
            // rs1/rs2 operand bindings without changing the enabled opcode
            // domain. Legacy RNG schemes retain their exact historical form.
            let (source_one, source_two) =
                if emitter.randomize_binary_source_order() && rng.index(2) != 0 {
                    (right, left)
                } else {
                    (left, right)
                };
            format!("{operation} x{destination}, x{source_one}, x{source_two}")
        }
    };
    let instruction = RiscvInstruction::decode_asm_with_context(&text, emitter.decode_context())
        .map_err(|error| {
            FragmentValidationError::Request(format!("cannot decode ALU slot `{text}`: {error}"))
        })?;
    validate_slot_operands(
        &instruction,
        emitter,
        destination,
        left,
        right,
        contract,
        !matches!(shape, IntegerAluShape::ImmediateOnly { .. }),
    )?;
    let destination_before = emitter.register_version(destination);
    let left_before = emitter.register_version(left);
    emitter.push_with_role(
        instruction,
        Some(destination),
        Some(MultihartComparisonEffect::ComparableRegister),
        role,
    );
    let destination_after = emitter.register_version(destination);
    if destination_after.version != destination_before.version.wrapping_add(1)
        || (destination != left && emitter.register_version(left) != left_before)
    {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "ALU slot `{text}` did not preserve the expected GPR input/output versions"
        )));
    }
    Ok(())
}

/// Keep historical immediate values byte-for-byte stable for LegacyV1 through
/// IsolatedV3 descriptors; only the newer V4 scheme opts into boundary bias. The catalog supplies the architectural bit width;
/// this helper only samples inside that already-supported encoding domain.
fn sample_legacy_alu_immediate(kind: ImmediateKind, bits: u8, rng: &mut SplitMix64) -> i64 {
    match kind {
        ImmediateKind::Signed => {
            let limit = 1i64 << (bits - 1);
            (rng.constant() % (limit as u64 * 2)) as i64 - limit
        }
        ImmediateKind::Unsigned | ImmediateKind::ShiftAmount => {
            (rng.constant() % (1u64 << bits)) as i64
        }
        _ => unreachable!("the catalog shape admits only scalar integer immediates"),
    }
}

/// Bias new randomized slots toward useful immediate edge cases while still
/// drawing ordinary interior values half of the time. Widths come directly
/// from the request-supported instruction's catalog shape, so RV32/RV64 and
/// extension-specific immediate encodings stay within their legal domains.
/// A single random word determines each result, preserving independent slot
/// stream behavior and avoiding changes to neighboring instruction choices.
fn sample_boundary_biased_alu_immediate(
    kind: ImmediateKind,
    bits: u8,
    rng: &mut SplitMix64,
) -> i64 {
    let draw = rng.next_u64();
    let span = 1u128 << bits;
    let random = (u128::from(draw >> 3) % span) as i128;
    let bounds = match kind {
        ImmediateKind::Signed => {
            let limit = 1i128 << (bits - 1);
            [-limit, -1, 0, limit - 1]
        }
        ImmediateKind::Unsigned | ImmediateKind::ShiftAmount => {
            let maximum = (span - 1) as i128;
            [0, 1.min(maximum), maximum / 2, maximum]
        }
        _ => unreachable!("the catalog shape admits only scalar integer immediates"),
    };
    let value = if (draw & 0b111) < 4 {
        bounds[(draw as usize >> 3) & 0b11]
    } else {
        match kind {
            ImmediateKind::Signed => random - (1i128 << (bits - 1)),
            ImmediateKind::Unsigned | ImmediateKind::ShiftAmount => random,
            _ => unreachable!("the catalog shape admits only scalar integer immediates"),
        }
    };
    value as i64
}

/// Emit a focused ALU target with catalog-derived tied-register and scalar
/// operand constraints. This path is intentionally not used by the generic
/// random operation cycle.
fn emit_focused_target_in_slot(
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
    operation: &str,
    requested_destination: u8,
    left: u8,
    right: u8,
    contract: AluSlotContract,
    role: FragmentInstructionRole,
) -> Result<u8, FragmentValidationError> {
    emit_focused_target_in_slot_with_immediate(
        emitter,
        rng,
        operation,
        requested_destination,
        left,
        right,
        contract,
        role,
        None,
    )
}

/// Emit a focused ALU target, optionally fixing its immediate to a
/// catalog-derived witness. The override is used only for relation targets
/// whose claimed output bit pattern depends on that exact immediate.
fn emit_focused_target_in_slot_with_immediate(
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
    operation: &str,
    requested_destination: u8,
    left: u8,
    right: u8,
    contract: AluSlotContract,
    role: FragmentInstructionRole,
    forced_immediate: Option<i64>,
) -> Result<u8, FragmentValidationError> {
    emitter.with_candidate(rng, |emitter, rng| {
        emit_focused_target_candidate(
            emitter,
            rng,
            operation,
            requested_destination,
            left,
            right,
            contract,
            role,
            forced_immediate,
        )
    })
}

/// Candidate body for a focused opcode target. The binder may need one or
/// more input copies before the target and a result copy afterward, so the
/// complete adaptation/target/result chain commits or rolls back together.
fn emit_focused_target_candidate(
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
    operation: &str,
    requested_destination: u8,
    left: u8,
    right: u8,
    contract: AluSlotContract,
    role: FragmentInstructionRole,
    forced_immediate: Option<i64>,
) -> Result<u8, FragmentValidationError> {
    let shape = focused_integer_alu_shape(operation, emitter.xlen).ok_or_else(|| {
        FragmentValidationError::CapabilityUnavailable(format!(
            "focused ALU target `{operation}` has no supported explicit operand binding"
        ))
    })?;
    let ordinary = if role == FragmentInstructionRole::RandomBody {
        dataflow_integer_registers(emitter).to_vec()
    } else {
        emitter.registers.ordinary().to_vec()
    };
    let valid_register =
        |register: u8, restrictions: &Option<crate::fragments::spec::OperandValueRestrictions>| {
            ordinary.contains(&register)
                && restrictions
                    .as_ref()
                    .is_none_or(|restriction| restriction.allows(i64::from(register)))
        };
    let initialized = |emitter: &HartEmitter, register: u8| {
        let knowledge = emitter.register_knowledge(register);
        if role == FragmentInstructionRole::RandomBody {
            knowledge == super::super::symbolic::RegisterKnowledge::DeterministicUnknown
        } else {
            knowledge != super::super::symbolic::RegisterKnowledge::Uninitialized
        }
    };
    let pick_register =
        |emitter: &HartEmitter,
         preferred: u8,
         restrictions: &Option<crate::fragments::spec::OperandValueRestrictions>,
         require_initialized: bool| {
            let allows = |register: u8| {
                valid_register(register, restrictions)
                    && (!require_initialized || initialized(emitter, register))
            };
            allows(preferred)
                .then_some(preferred)
                .or_else(|| ordinary.iter().copied().find(|register| allows(*register)))
        };

    let tied_input = shape.reads_destination && !matches!(contract, AluSlotContract::FirstResult);
    let destination = if tied_input {
        // The old rd is the actual architectural input. Prefer the producer's
        // register when legal; otherwise copy its value into a legal tied
        // destination before executing the focused instruction.
        pick_register(emitter, left, &shape.destination.restrictions, false).ok_or_else(|| {
            FragmentValidationError::CapabilityUnavailable(format!(
                "focused ALU target `{operation}` has no writable register satisfying its tied-destination restriction"
            ))
        })?
    } else {
        // A tied destination used as the root of a graph is still a real
        // architectural input. Unlike a destination-only constructor, its
        // old value must already have been established before the focused
        // instruction executes.
        let require_initialized = shape.reads_destination;
        pick_register(
            emitter,
            requested_destination,
            &shape.destination.restrictions,
            require_initialized,
        )
        .ok_or_else(|| {
            FragmentValidationError::CapabilityUnavailable(format!(
                "focused ALU target `{operation}` has no available ordinary destination satisfying its catalog restriction"
            ))
        })?
    };

    if tied_input && destination != left {
        emit_focused_input_copy(emitter, destination, left, role)?;
    }

    let mut bindings = vec![(shape.destination.name.as_str(), format!("x{destination}"))];
    let mut input_registers = Vec::new();
    let mut producer_input = None;
    for source in &shape.sources {
        let register = if shape.reads_destination {
            if source.name != "xs2" {
                return Err(FragmentValidationError::CapabilityUnavailable(format!(
                    "focused tied ALU target `{operation}` cannot bind source `{}`",
                    source.name
                )));
            }
            pick_register(emitter, right, &source.restrictions, true).ok_or_else(|| {
                FragmentValidationError::CapabilityUnavailable(format!(
                    "focused tied ALU target `{operation}` has no initialized GPR satisfying source `{}`",
                    source.name
                ))
            })?
        } else if shape.sources.len() == 2 && source.name == "xs2" {
            pick_register(emitter, right, &source.restrictions, true).ok_or_else(|| {
                FragmentValidationError::CapabilityUnavailable(format!(
                    "focused ALU target `{operation}` has no initialized GPR satisfying source `{}`",
                    source.name
                ))
            })?
        } else {
            let register = pick_register(emitter, left, &source.restrictions, false).ok_or_else(|| {
                FragmentValidationError::CapabilityUnavailable(format!(
                    "focused ALU target `{operation}` has no writable GPR satisfying producer source `{}`",
                    source.name
                ))
            })?;
            if register != left {
                emit_focused_input_copy(emitter, register, left, role)?;
            }
            producer_input = Some(register);
            register
        };
        input_registers.push(register);
        bindings.push((source.name.as_str(), format!("x{register}")));
    }

    if matches!(
        contract,
        AluSlotContract::LeftInput | AluSlotContract::BothInputs
    ) {
        let consumes_left = (shape.reads_destination && (destination == left || tied_input))
            || producer_input.is_some()
            || input_registers.contains(&left);
        if !consumes_left {
            return Err(FragmentValidationError::CapabilityUnavailable(format!(
                "focused ALU target `{operation}` cannot preserve the slot's producer dependency"
            )));
        }
    }
    if matches!(contract, AluSlotContract::BothInputs)
        && (shape.reads_destination || shape.sources.len() != 2)
    {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "focused ALU target `{operation}` does not expose two independent explicit inputs"
        )));
    }
    // A first result may be a source-free constructor, but it may also be a
    // tied-destination operation (for example C.ADD) whose old rd is already
    // established by INIT. Only source-free constructors are forbidden from
    // recurrence slots; an initialized tied rd is a valid root for a mesh.
    if matches!(shape.dataflow, IntegerAluShape::ImmediateOnly { .. })
        && !matches!(contract, AluSlotContract::FirstResult)
    {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "focused ALU target `{operation}` cannot satisfy slot contract {contract:?}"
        )));
    }

    if let Some(immediate) = &shape.immediate {
        let value = forced_immediate
            .filter(|value| focused_immediate_allows(immediate, *value))
            .or_else(|| {
                forced_immediate
                    .is_none()
                    .then(|| sample_focused_immediate(immediate, rng))
                    .flatten()
            })
            .ok_or_else(|| {
            FragmentValidationError::CapabilityUnavailable(format!(
                "focused ALU target `{operation}` has no legal immediate in its catalog encoding domain"
            ))
        })?;
        bindings.push((immediate.name.as_str(), value.to_string()));
    } else if forced_immediate.is_some() {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "focused ALU target `{operation}` does not accept the required immediate witness"
        )));
    }
    let operands = shape
        .assembly_operand_order
        .iter()
        .map(|name| {
            bindings
                .iter()
                .find(|(bound_name, _)| *bound_name == name)
                .map(|(_, value)| value.as_str())
                .ok_or_else(|| {
                    FragmentValidationError::CapabilityUnavailable(format!(
                        "focused ALU target `{operation}` has an unbound operand `{name}`"
                    ))
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let text = format!("{operation} {}", operands.join(", "));
    let instruction = RiscvInstruction::decode_asm_with_context(&text, emitter.decode_context())
        .map_err(|error| {
            FragmentValidationError::Request(format!(
                "cannot decode focused ALU target `{text}`: {error}"
            ))
        })?;
    let metadata = instruction.instruction_metadata().ok_or_else(|| {
        FragmentValidationError::CapabilityUnavailable(format!(
            "focused ALU target `{operation}` has no decoded catalog effects"
        ))
    })?;
    let register_operands = instruction.register_operands();
    if !instruction.memory_operands().is_empty()
        || metadata.has_control_flow()
        || metadata.reads_csr()
        || metadata.writes_csr()
        || metadata.touches_floating_point()
        || metadata.touches_vector_registers()
        || metadata.concurrency_semantics().is_some()
        || register_operands.len() != shape.sources.len() + 1
        || register_operands
            .iter()
            .any(|operand| operand.register.bank != RegisterBank::Integer)
    {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "focused ALU target `{operation}` decoded with an unsupported memory or register effect"
        )));
    }
    for operand in &register_operands {
        let expected = if operand.name == shape.destination.name {
            &shape.destination
        } else if let Some(source) = shape
            .sources
            .iter()
            .find(|source| source.name == operand.name)
        {
            source
        } else {
            return Err(FragmentValidationError::ResourceViolation(format!(
                "focused ALU target `{text}` decoded an unexpected register operand `{}`",
                operand.name
            )));
        };
        if !valid_register(operand.register.physical_number, &expected.restrictions) {
            return Err(FragmentValidationError::ResourceViolation(format!(
                "focused ALU target `{text}` violates the catalog restriction on `{}`",
                operand.name
            )));
        }
        if expected.name == shape.destination.name {
            if operand.usage != RuntimeOperandUsage::Destination {
                return Err(FragmentValidationError::ResourceViolation(format!(
                    "focused ALU target `{text}` did not decode its destination as a write"
                )));
            }
        } else if operand.usage != RuntimeOperandUsage::Source {
            return Err(FragmentValidationError::ResourceViolation(format!(
                "focused ALU target `{text}` did not decode `{}` as a source",
                expected.name
            )));
        }
    }
    let mut read_versions = Vec::new();
    if shape.reads_destination {
        read_versions.push(destination);
    }
    read_versions.extend(input_registers.iter().copied());
    read_versions.sort_unstable();
    read_versions.dedup();
    for register in &read_versions {
        if emitter.register_knowledge(*register)
            == super::super::symbolic::RegisterKnowledge::Uninitialized
        {
            return Err(FragmentValidationError::ResourceViolation(format!(
                "focused ALU target `{text}` reads uninitialized x{register}"
            )));
        }
    }

    let destination_before = emitter.register_version(destination);
    let source_versions = read_versions
        .iter()
        .copied()
        .filter(|register| *register != destination)
        .map(|register| (register, emitter.register_version(register)))
        .collect::<Vec<_>>();
    emitter.push_with_role(
        instruction,
        Some(destination),
        Some(MultihartComparisonEffect::ComparableRegister),
        role,
    );
    if emitter.register_version(destination).version != destination_before.version.wrapping_add(1)
        || source_versions
            .iter()
            .any(|(register, version)| emitter.register_version(*register) != *version)
    {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "focused ALU target `{text}` did not preserve its catalog-bound register versions"
        )));
    }
    Ok(destination)
}

/// Preserve a focused producer dependency when its catalog operand uses a
/// restricted GPR class that does not include the generic chain register.
/// This is an ordinary, fully compared integer write, not hidden emitter
/// plumbing: the focused target consumes the copied value on its next step.
fn emit_focused_input_copy(
    emitter: &mut HartEmitter,
    destination: u8,
    source: u8,
    role: FragmentInstructionRole,
) -> Result<(), FragmentValidationError> {
    if destination == source {
        return Ok(());
    }
    let ordinary = emitter.registers.ordinary();
    if !ordinary.contains(&destination) || !ordinary.contains(&source) {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "focused ALU input adaptation requires ordinary writable GPRs".into(),
        ));
    }
    if emitter.register_knowledge(source)
        == super::super::symbolic::RegisterKnowledge::Uninitialized
    {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "focused ALU input adaptation reads uninitialized x{source}"
        )));
    }
    let text = format!("addi x{destination}, x{source}, 0");
    let instruction = RiscvInstruction::decode_asm_with_context(&text, emitter.decode_context())
        .map_err(|error| {
            FragmentValidationError::CapabilityUnavailable(format!(
                "cannot adapt a focused ALU input with `{text}`: {error}"
            ))
        })?;
    let operands = instruction.register_operands();
    if !instruction.memory_operands().is_empty()
        || operands.len() != 2
        || operands.iter().any(|operand| {
            operand.register.bank != RegisterBank::Integer
                || (operand.name == "xd"
                    && (operand.register.physical_number != destination
                        || operand.usage != RuntimeOperandUsage::Destination))
                || (operand.name == "xs1"
                    && (operand.register.physical_number != source
                        || operand.usage != RuntimeOperandUsage::Source))
                || !matches!(operand.name, "xd" | "xs1")
        })
    {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "focused ALU input adaptation `{text}` did not decode as the expected integer copy"
        )));
    }
    let destination_before = emitter.register_version(destination);
    let source_before = emitter.register_version(source);
    emitter.push_with_role(
        instruction,
        Some(destination),
        Some(MultihartComparisonEffect::ComparableRegister),
        role,
    );
    if emitter.register_version(destination).version != destination_before.version.wrapping_add(1)
        || emitter.register_version(source) != source_before
    {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "focused ALU input adaptation `{text}` did not preserve its expected versions"
        )));
    }
    Ok(())
}

fn sample_focused_immediate(
    immediate: &crate::fragments::spec::FocusedImmediateOperand,
    rng: &mut SplitMix64,
) -> Option<i64> {
    if !(1..=63).contains(&immediate.bits) {
        return None;
    }
    let (mut minimum, mut maximum) = match immediate.kind {
        ImmediateKind::Signed => {
            let limit = 1i128 << (immediate.bits - 1);
            (-(limit), limit - 1)
        }
        ImmediateKind::Unsigned | ImmediateKind::ShiftAmount => (0, (1i128 << immediate.bits) - 1),
        _ => return None,
    };
    let restrictions = immediate.restrictions.as_ref();
    if let Some((restricted_minimum, restricted_maximum)) =
        restrictions.and_then(|restriction| restriction.min_max)
    {
        minimum = minimum.max(i128::from(restricted_minimum));
        maximum = maximum.min(i128::from(restricted_maximum));
    }
    if minimum > maximum {
        return None;
    }
    let multiple = restrictions
        .and_then(|restriction| restriction.multiple_of)
        .unwrap_or(1);
    if multiple == 0
        || (restrictions.is_some_and(|restriction| restriction.odd_only) && multiple % 2 == 0)
    {
        return None;
    }
    let step = i128::from(multiple);
    let remainder = minimum.rem_euclid(step);
    let mut first = if remainder == 0 {
        minimum
    } else {
        minimum + (step - remainder)
    };
    let odd_only = restrictions.is_some_and(|restriction| restriction.odd_only);
    if odd_only && first.rem_euclid(2) == 0 {
        first += step;
    }
    if first > maximum {
        return None;
    }
    let candidate_step = if odd_only { step * 2 } else { step };
    let candidate_count = (maximum - first) / candidate_step + 1;
    let start = i128::from(rng.constant() as u64) % candidate_count;
    let forbidden = restrictions.map_or(&[][..], |restriction| {
        restriction.forbidden_values.as_slice()
    });
    let attempts = candidate_count.min(forbidden.len() as i128 + 1);
    for offset in 0..attempts {
        let index = (start + offset) % candidate_count;
        let candidate = first + index * candidate_step;
        let value = i64::try_from(candidate).ok()?;
        if restrictions.is_none_or(|restriction| restriction.allows(value)) {
            return Some(value);
        }
    }
    None
}

fn focused_immediate_allows(
    immediate: &crate::fragments::spec::FocusedImmediateOperand,
    value: i64,
) -> bool {
    if !(1..=63).contains(&immediate.bits) {
        return false;
    }
    let (minimum, maximum) = match immediate.kind {
        ImmediateKind::Signed => {
            let limit = 1i128 << (immediate.bits - 1);
            (-limit, limit - 1)
        }
        ImmediateKind::Unsigned | ImmediateKind::ShiftAmount => (0, (1i128 << immediate.bits) - 1),
        _ => return false,
    };
    let value_wide = i128::from(value);
    value_wide >= minimum
        && value_wide <= maximum
        && immediate
            .restrictions
            .as_ref()
            .is_none_or(|restriction| restriction.allows(value))
}

fn validate_slot_operands(
    instruction: &RiscvInstruction,
    emitter: &HartEmitter,
    destination: u8,
    left: u8,
    right: u8,
    contract: AluSlotContract,
    requires_left_input: bool,
) -> Result<(), FragmentValidationError> {
    let invalid = || {
        FragmentValidationError::ResourceViolation(format!(
            "decoded ALU `{instruction}` violates slot contract {contract:?}"
        ))
    };
    let metadata = instruction.instruction_metadata().ok_or_else(&invalid)?;
    let ordinary = emitter.registers.ordinary();
    if !ordinary.contains(&destination)
        || !ordinary.contains(&left)
        || !ordinary.contains(&right)
        || metadata.has_control_flow()
        || metadata.reads_csr()
        || metadata.writes_csr()
        || metadata.touches_floating_point()
        || metadata.touches_vector_registers()
        || metadata.concurrency_semantics().is_some()
        || !instruction.memory_operands().is_empty()
    {
        return Err(invalid());
    }
    let mut reads = Vec::new();
    let mut writes = Vec::new();
    for operand in instruction.register_operands() {
        if operand.register.bank != RegisterBank::Integer {
            return Err(invalid());
        }
        let number = operand.register.physical_number;
        match operand.usage {
            RuntimeOperandUsage::Source if number == left || number == right => {
                if emitter.register_knowledge(number)
                    == super::super::symbolic::RegisterKnowledge::Uninitialized
                {
                    return Err(FragmentValidationError::ResourceViolation(format!(
                        "ALU slot `{instruction}` reads uninitialized x{number}"
                    )));
                }
                reads.push(number);
            }
            RuntimeOperandUsage::Destination if number == destination => writes.push(number),
            _ => return Err(invalid()),
        }
    }
    if writes != [destination]
        || (requires_left_input && !reads.contains(&left))
        || (matches!(contract, AluSlotContract::BothInputs) && !reads.contains(&right))
    {
        return Err(invalid());
    }
    Ok(())
}

/// A single long dependency chain per hart.
///
/// Every operation reads a value the fragment itself produced, so the chain
/// has one value at every step regardless of how the two harts interleave.
fn register_chain(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    let body_length = context.core_body_iterations();
    let mut emitters = Vec::with_capacity(hart_count as usize);
    let mut resource_allocator = FragmentResourceAllocator::new(&context.spec.resources)
        .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
    for hart in 0..hart_count {
        let mut emitter = emitter_for(hart, context);
        let mut rng = context.rng_for_slot_compatible(
            hart,
            RNG_SLOT_REGISTER_CHAIN,
            0,
            0x5245_4700 ^ u64::from(hart),
        );
        let plan = plan_integer_dataflow_slot(context.request, context.spec)
            .map_err(FragmentValidationError::Request)?
            .map(|mut plan| {
                apply_requested_alu_focus(&mut plan, context);
                plan
            });
        let target_only_without_chain = plan.as_ref().is_some_and(|plan| {
            plan.opcode_domain.is_empty()
                || (!plan.producer_target_consumer_complete && plan.opcode_domain.is_empty())
        });
        let mut operations = if target_only_without_chain {
            None
        } else if let Some(plan) = plan.as_ref() {
            Some(operation_cycle_around_focus(
                plan,
                context.request,
                &mut rng,
                context.spec.rng_scheme.uses_isolated_v3_behavior(),
            )?)
        } else {
            Some(AluOperationCycle::new(context, &mut rng)?)
        };
        let registers = emitter.registers.ordinary();
        seed_ordinary(context, &mut emitter, &mut rng)?;
        super::ready(&mut emitter, context)?;
        let mut previous = registers[rng.index(registers.len())];
        let diversify_register_aliases = context
            .spec
            .rng_scheme
            .uses_register_alias_diversification();
        // Isolated-V3 and later random chains retain the last two live values.
        // Binary operations then consume both, so the generated graph has
        // real producer-to-consumer fan-in instead of choosing an arbitrary
        // (possibly INIT-only) second source. V5 alone diversifies the rd
        // alias relation below; earlier versions keep their replayable stream.
        let mut previous_secondary = if context.spec.rng_scheme.uses_isolated_v3_behavior()
            && context.randomization_enabled()
            && registers.len() >= 3
        {
            let candidates = registers
                .iter()
                .copied()
                .filter(|register| *register != previous)
                .collect::<Vec<_>>();
            Some(candidates[rng.index(candidates.len())])
        } else {
            None
        };
        let mut chain_state = (operations, previous, previous_secondary);
        let emit_chain = |emitter: &mut HartEmitter,
                          rng: &mut SplitMix64,
                          state: &mut (Option<AluOperationCycle>, u8, Option<u8>)|
         -> Result<(), FragmentValidationError> {
            for _ in 0..body_length {
                let Some(operations) = state.0.as_mut() else {
                    // A source-free focused target has no producer opcode
                    // that can feed it. Keep the exact target in the
                    // separate scene slot emitted by `finish_fragment`;
                    // that slot follows it with a real consumer.
                    break;
                };
                let operation = operations.next(rng);
                let ordinary_catalog_operation =
                    integer_alu_shape(&operation, context.request.xlen).is_some();
                let destination = match (state.2, ordinary_catalog_operation) {
                    (Some(secondary), true) if diversify_register_aliases => {
                        choose_chain_destination(&registers, state.1, secondary, rng)
                    }
                    (Some(secondary), _) => {
                        let candidates = registers
                            .iter()
                            .copied()
                            .filter(|register| *register != state.1 && *register != secondary)
                            .collect::<Vec<_>>();
                        candidates[rng.index(candidates.len())]
                    }
                    (None, _) => registers[rng.index(registers.len())],
                };
                let right = state
                    .2
                    .unwrap_or_else(|| registers[rng.index(registers.len())]);
                let carries_two_live_inputs =
                    matches!(
                        integer_alu_shape(&operation, context.request.xlen),
                        Some(IntegerAluShape::Binary)
                    ) || randomized_focused_integer_alu_shape(&operation, context.request.xlen)
                        .is_some_and(|shape| {
                            matches!(shape.dataflow, IntegerAluShape::Binary)
                                && !shape.reads_destination
                        });
                // Divide-by-zero and signed-overflow are architecturally
                // defined results, so this slot remains normally executable.
                emit_operation_in_slot(
                    emitter,
                    rng,
                    &operation,
                    destination,
                    state.1,
                    right,
                    if carries_two_live_inputs && state.2.is_some() {
                        AluSlotContract::BothInputs
                    } else {
                        AluSlotContract::LeftInput
                    },
                )?;
                if state.2.is_some() {
                    let tied_destination =
                        randomized_focused_integer_alu_shape(&operation, context.request.xlen)
                            .is_some_and(|shape| shape.reads_destination);
                    if !tied_destination
                        && (!diversify_register_aliases || destination != state.1)
                    {
                        state.2 = Some(state.1);
                    }
                }
                state.1 = destination;
            }
            Ok(())
        };
        if context.randomization_enabled() {
            let stream_checkpoint = context.random_stream_checkpoint();
            context.with_randomized_slot_using_resource_state(
                &mut emitter,
                REGISTER_CHAIN_BODY_SPAN_ID,
                &mut rng,
                stream_checkpoint,
                &mut chain_state,
                &mut resource_allocator,
                |emitter, rng, state, resources| {
                    resources
                        .reserve_register_list(
                            hart,
                            FragmentRegisterRole::Writable,
                            format!("b0-register-chain-registers-h{hart}"),
                            &registers,
                        )
                        .map_err(|error| {
                            FragmentValidationError::ResourceViolation(error.to_string())
                        })?;
                    emit_chain(emitter, rng, state)
                },
            )?;
        } else {
            // Keep the historic fixed/off manifest and instruction stream
            // free of a randomized-slot span.
            emit_chain(&mut emitter, &mut rng, &mut chain_state)?;
        }
        previous = chain_state.1;
        if variant == "register-chain"
            && context.request.rng_scheme.uses_isolated_v23_behavior()
            && context.spec.rng_scheme.uses_isolated_v23_behavior()
            && context.randomization_enabled()
        {
            let mut call_rng = context.rng_for_slot(
                hart,
                RNG_SLOT_REGISTER_LOCAL_CALL_V23,
                0,
            );
            emit_register_local_call_capsule_v23(
                context,
                &mut emitter,
                previous,
                &mut call_rng,
            )?;
        }
        if variant == "register-chain"
            && context.request.rng_scheme.uses_isolated_v31_behavior()
            && context.spec.rng_scheme.uses_isolated_v31_behavior()
            && context.request.capabilities.local_indirect_call
            && context.randomization_enabled()
        {
            let mut indirect_rng = context.rng_for_slot(
                hart,
                RNG_SLOT_REGISTER_LOCAL_INDIRECT_CALL_V31,
                0,
            );
            emit_register_local_indirect_call_capsule_v31(
                context,
                &mut emitter,
                previous,
                &mut indirect_rng,
            )?;
        }
        // `previous` is itself an ordinary architectural destination, so the
        // final chain result is already observable. V23 adds a separately
        // spanned, request-supported producer/callee/consumer capsule only
        // when its TEMP link and one-instruction ALU domain are available.
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), ByteSet::new())
}

/// Append a bounded one-callee B0 CFG capsule. All code addresses are local
/// fixed-width offsets under the enclosing `.option norvc` / `.option norelax`
/// scope, and the only link register is an extra configured record-only TEMP.
/// The callee's ordinary result is consumed by one caller ALU operation before
/// the link TEMP is cleared and execution rejoins the surrounding body.
fn emit_register_local_call_capsule_v23(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    producer_source: u8,
    rng: &mut SplitMix64,
) -> Result<(), FragmentValidationError> {
    let operations = context
        .request
        .alu_ops
        .iter()
        .filter(|operation| context.request.supports_instruction(operation))
        .filter(|operation| {
            integer_alu_shape(operation, context.request.xlen)
                .is_some_and(|shape| AluSlotContract::LeftInput.permits(shape, false))
        })
        .filter(|operation| {
            lookup_instruction_metadata(operation)
                .is_some_and(|metadata| !metadata.is_compressed_encoding())
        })
        .filter(|operation| {
            context
                .spec
                .opcode_weights
                .get(*operation)
                .copied()
                .unwrap_or(1.0)
                > 0.0
        })
        .cloned()
        .collect::<Vec<_>>();
    if operations.is_empty() {
        return Ok(());
    }

    let role_temporaries = context.registers.temporaries();
    let ordinary = emitter.registers.ordinary();
    let link_candidates = context
        .request
        .temp_registers
        .iter()
        .filter(|register| {
            context.request.record_only_registers.contains(*register)
                && !role_temporaries.contains(register)
                && !matches!(*register, 1 | 2 | 5)
                && !ordinary.contains(register)
                && !context.request.writable_registers.contains(*register)
                && !context.request.common_registers.contains(*register)
        })
        .collect::<Vec<_>>();
    let producer_destinations = ordinary
        .iter()
        .copied()
        .filter(|register| *register != producer_source)
        .collect::<Vec<_>>();
    if link_candidates.is_empty() || producer_destinations.is_empty() {
        return Ok(());
    }

    let producer_opcode = &operations[rng.index(operations.len())];
    let consumer_opcode = &operations[rng.index(operations.len())];
    let link = link_candidates[rng.index(link_candidates.len())];
    let producer_destination = producer_destinations[rng.index(producer_destinations.len())];
    let consumer_destinations = ordinary
        .iter()
        .copied()
        .filter(|register| *register != producer_destination)
        .collect::<Vec<_>>();
    if consumer_destinations.is_empty() {
        return Ok(());
    }
    let consumer_destination = consumer_destinations[rng.index(consumer_destinations.len())];
    let producer_rights = ordinary
        .iter()
        .copied()
        .filter(|register| *register != producer_source)
        .collect::<Vec<_>>();
    let consumer_rights = ordinary
        .iter()
        .copied()
        .filter(|register| *register != producer_destination)
        .collect::<Vec<_>>();
    let producer_right = producer_rights[rng.index(producer_rights.len())];
    let consumer_right = consumer_rights[rng.index(consumer_rights.len())];

    emitter.with_scene_span_rng(REG_LOCAL_CALL_V23_SPAN_ID, rng, |emitter, rng| {
        emitter
            .architectural_instruction("jal x0, . + 12")
            .map_err(emit_error)?;
        emit_operation_in_slot(
            emitter,
            rng,
            producer_opcode,
            producer_destination,
            producer_source,
            producer_right,
            AluSlotContract::LeftInput,
        )?;
        emitter
            .architectural_instruction(&format!("jalr x0, 0(x{link})"))
            .map_err(emit_error)?;
        emitter
            .architectural_instruction(&format!("jal x{link}, . + -8"))
            .map_err(emit_error)?;
        emit_operation_in_slot(
            emitter,
            rng,
            consumer_opcode,
            consumer_destination,
            producer_destination,
            consumer_right,
            AluSlotContract::LeftInput,
        )?;
        // The caller's result has already been consumed. Restore the extra
        // link TEMP to its pre-READY zero baseline before any following slot,
        // poll, or exit can observe it.
        emitter.alu_imm("addi", link, 0, 0).map_err(emit_error)?;
        Ok(())
    })?;
    Ok(())
}

/// Append a bounded B0 local indirect-call capsule. AUIPC/ADDI construct one
/// statically audited local callee address; JALR has only that target and the
/// callee returns through its configured record-only link TEMP. The capsule
/// leaves `ra` untouched and restores both scratch TEMPs to their pre-READY
/// zero baseline before falling through to the sealed BODY exit.
fn emit_register_local_indirect_call_capsule_v31(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    producer_source: u8,
    rng: &mut SplitMix64,
) -> Result<(), FragmentValidationError> {
    if !context.request.supports_instruction("jalr")
        || !context.request.supports_instruction("auipc")
        || !context.request.supports_instruction("addi")
        || !context.request.execution_profile.admits_poll()
        || context.spec.body_length == 0
        || !context.request.capabilities.local_indirect_call
    {
        return Ok(());
    }
    let operations = context
        .request
        .alu_ops
        .iter()
        .filter(|operation| context.request.supports_instruction(operation))
        .filter(|operation| {
            integer_alu_shape(operation, context.request.xlen)
                .is_some_and(|shape| AluSlotContract::LeftInput.permits(shape, false))
        })
        .filter(|operation| {
            lookup_instruction_metadata(operation)
                .is_some_and(|metadata| !metadata.is_compressed_encoding())
        })
        .filter(|operation| {
            context
                .spec
                .opcode_weights
                .get(*operation)
                .copied()
                .unwrap_or(1.0)
                > 0.0
        })
        .cloned()
        .collect::<Vec<_>>();
    if operations.is_empty() {
        return Ok(());
    }

    let role_temporaries = context.registers.temporaries();
    let ordinary = emitter.registers.ordinary();
    let used_by_v23 = emitter
        .instructions()
        .iter()
        .filter_map(|instruction| {
            if !super::super::is_traceable(instruction) {
                return None;
            }
            instruction
                .instruction_metadata()
                .filter(|metadata| metadata.mnemonic() == "jal")
                .and_then(|_| {
                    instruction
                        .register_operands()
                        .into_iter()
                        .find(|operand| operand.usage == RuntimeOperandUsage::Destination)
                        .map(|operand| operand.register.physical_number)
                })
        })
        .collect::<std::collections::BTreeSet<_>>();
    let scratch_temporaries = context
        .request
        .temp_registers
        .iter()
        .filter(|register| {
            context.request.record_only_registers.contains(*register)
                && !role_temporaries.contains(register)
                && !matches!(*register, 1 | 2 | 5)
                && !ordinary.contains(register)
                && !context.request.writable_registers.contains(*register)
                && !context.request.common_registers.contains(*register)
                && !used_by_v23.contains(register)
        })
        .collect::<Vec<_>>();
    if scratch_temporaries.len() < 2 {
        return Ok(());
    }

    let producer_destinations = ordinary
        .iter()
        .copied()
        .filter(|register| *register != producer_source)
        .collect::<Vec<_>>();
    if producer_destinations.is_empty() {
        return Ok(());
    }
    let producer_destination = producer_destinations[rng.index(producer_destinations.len())];
    let consumer_destinations = ordinary
        .iter()
        .copied()
        .filter(|register| *register != producer_destination)
        .collect::<Vec<_>>();
    if consumer_destinations.is_empty() {
        return Ok(());
    }
    let consumer_destination = consumer_destinations[rng.index(consumer_destinations.len())];
    let producer_rights = ordinary
        .iter()
        .copied()
        .filter(|register| *register != producer_source)
        .collect::<Vec<_>>();
    let consumer_rights = ordinary
        .iter()
        .copied()
        .filter(|register| *register != producer_destination)
        .collect::<Vec<_>>();
    let producer_right = producer_rights[rng.index(producer_rights.len())];
    let consumer_right = consumer_rights[rng.index(consumer_rights.len())];
    let callee_opcode = &operations[rng.index(operations.len())];
    let consumer_opcode = &operations[rng.index(operations.len())];
    let target = scratch_temporaries[rng.index(scratch_temporaries.len())];
    let link = scratch_temporaries
        .iter()
        .copied()
        .find(|register| *register != target)
        .expect("two distinct record-only scratch TEMPs were selected");

    // Relative to AUIPC at local site 3, the sole callee begins eight bytes
    // earlier. All capsule instructions are four bytes under norvc/norelax.
    emitter.with_scene_span_rng(REG_LOCAL_INDIRECT_CALL_V31_SPAN_ID, rng, |emitter, rng| {
        emitter
            .architectural_instruction("jal x0, . + 12")
            .map_err(emit_error)?;
        emit_operation_in_slot(
            emitter,
            rng,
            callee_opcode,
            producer_destination,
            producer_source,
            producer_right,
            AluSlotContract::LeftInput,
        )?;
        emitter
            .architectural_instruction(&format!("jalr x0, 0(x{link})"))
            .map_err(emit_error)?;
        emitter
            .architectural_instruction(&format!("auipc x{target}, 0"))
            .map_err(emit_error)?;
        emitter
            .architectural_instruction(&format!("addi x{target}, x{target}, -8"))
            .map_err(emit_error)?;
        emitter
            .architectural_instruction(&format!("jalr x{link}, 0(x{target})"))
            .map_err(emit_error)?;
        emit_operation_in_slot(
            emitter,
            rng,
            consumer_opcode,
            consumer_destination,
            producer_destination,
            consumer_right,
            AluSlotContract::LeftInput,
        )?;
        emitter.alu_imm("addi", target, 0, 0).map_err(emit_error)?;
        emitter.alu_imm("addi", link, 0, 0).map_err(emit_error)?;
        Ok(())
    })?;
    Ok(())
}

/// Build a real producer → fan-in → fan-out graph from catalog-derived binary
/// ALU operations. Every destination remains an ordinary compared write. The
/// five-operation prefix is topology, rather than optional filler, so the
/// shape is only request-available when the caller's minimum operation budget
/// can contain it. At six or more operations, the fan-in becomes a true
/// three-source reduction: the merged producer value is combined with a
/// separately seeded accumulator before either fan-out consumer runs.
fn dataflow_mesh(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let body_length = context.spec.body_length;
    if body_length < 5 {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "dataflow-mesh needs a five-operation producer/fan-in/fan-out budget".into(),
        ));
    }
    let mut emitters = Vec::with_capacity(context.hart_count() as usize);
    for hart in 0..context.hart_count() {
        let mut emitter = emitter_for(hart, context);
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x4441_5441_464C_4F57,
            0,
            0x4441_5441_0000 ^ u64::from(hart),
        );
        // A focused immediate/unary opcode cannot satisfy the mesh's binary
        // fan-in/fan-out nodes. Keep it as a real, separately observable
        // producer in the graph, while selecting structural binary nodes
        // from the complete request-supported domain. This preserves both
        // requested goals without rewriting the target opcode or weakening
        // the relationship being generated.
        let positive_opcodes = context
            .spec
            .opcode_weights
            .iter()
            .filter(|(_, weight)| **weight > 0.0)
            .map(|(mnemonic, _)| mnemonic.as_str())
            .collect::<Vec<_>>();
        let focused_producer = requested_focused_alu_opcode(context).or_else(|| {
            if positive_opcodes.len() == 1
                && context
                    .spec
                    .opcode_weights
                    .values()
                    .filter(|weight| **weight != 0.0)
                    .count()
                    == 1
            {
                Some(positive_opcodes[0])
            } else {
                None
            }
        });
        let mut operations = AluOperationCycle::for_slot_with_weights(
            context,
            &mut rng,
            AluSlotContract::BothInputs,
            focused_producer.is_none(),
        )?;
        let [data, value, result, accumulator] = emitter.registers.ordinary();
        seed_ordinary(context, &mut emitter, &mut rng)?;
        super::ready(&mut emitter, context)?;

        // The first producer may also carry an explicitly focused opcode;
        // any opcode shape is valid here because this node creates one live
        // version that the later binary fan-in will consume.
        let operation = focused_producer
            .map(str::to_string)
            .unwrap_or_else(|| operations.next(&mut rng));
        emit_operation_in_slot(
            &mut emitter,
            &mut rng,
            &operation,
            value,
            data,
            accumulator,
            AluSlotContract::FirstResult,
        )?;
        if focused_producer.is_some() {
            operations.note_emitted(&operation, &mut rng);
        }
        let operation = operations.next(&mut rng);
        emit_operation_in_slot(
            &mut emitter,
            &mut rng,
            &operation,
            data,
            result,
            accumulator,
            AluSlotContract::BothInputs,
        )?;

        // The first fan-in consumes both producer versions.
        let operation = operations.next(&mut rng);
        emit_operation_in_slot(
            &mut emitter,
            &mut rng,
            &operation,
            result,
            value,
            data,
            AluSlotContract::BothInputs,
        )?;

        // With one additional budgeted operation, include a third independent
        // input in the fan-in. `accumulator` is still its INIT-seeded version:
        // neither producer wrote it, and no earlier BODY node consumed it.
        // Keep the five-operation minimum available for callers with a smaller
        // budget rather than silently exceeding their requested body length.
        let mut prefix_len = 5;
        if body_length >= 6 {
            let operation = operations.next(&mut rng);
            emit_operation_in_slot(
                &mut emitter,
                &mut rng,
                &operation,
                result,
                result,
                accumulator,
                AluSlotContract::BothInputs,
            )?;
            prefix_len = 6;
        }

        // Fan-out consumes the final merged version twice through distinct
        // ordinary destinations, after all three fan-in inputs are dead.
        let operation = operations.next(&mut rng);
        emit_operation_in_slot(
            &mut emitter,
            &mut rng,
            &operation,
            accumulator,
            result,
            value,
            AluSlotContract::BothInputs,
        )?;
        let operation = operations.next(&mut rng);
        emit_operation_in_slot(
            &mut emitter,
            &mut rng,
            &operation,
            value,
            result,
            data,
            AluSlotContract::BothInputs,
        )?;

        let mut previous = value;
        for _ in prefix_len..body_length {
            let operation = operations.next(&mut rng);
            let destination = emitter.registers.ordinary()[rng.index(4)];
            let right = emitter.registers.ordinary()[rng.index(4)];
            emit_operation_in_slot(
                &mut emitter,
                &mut rng,
                &operation,
                destination,
                previous,
                right,
                AluSlotContract::BothInputs,
            )?;
            previous = destination;
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), ByteSet::new())
}

/// A chain whose value selects between two closed, equal-length paths.
///
/// The branch target is the next instruction, so both paths continue at the
/// same instruction and the retired sequence is identical whichever way the
/// branch resolves. The condition is a real dependency on the chain's own
/// value, which the fragment produced, so every conforming CPU retires the same
/// instruction sequence rather than a schedule-dependent one.
fn dependent_branch(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    let body_length = context.core_body_iterations();
    let mut emitters = Vec::with_capacity(hart_count as usize);
    for hart in 0..hart_count {
        let mut emitter = emitter_for(hart, context);
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x4252_414e_4348,
            0,
            0x4252_414e_4348 ^ u64::from(hart),
        );
        let mut operations = AluOperationCycle::new(context, &mut rng)?;
        let registers = emitter.registers.ordinary();
        let stem = format!("{}_h{hart}", context.label_stem);
        seed_ordinary(context, &mut emitter, &mut rng)?;
        super::ready(&mut emitter, context)?;
        let mut previous = registers[0];
        let mut emitted_focused_branch = false;
        for step in 0..body_length {
            let operation = operations.next(&mut rng);
            let focused_branch = context.spec.focused_branch_opcode.as_deref();
            let compressed_branch_source = focused_branch.is_some_and(|mnemonic| {
                context
                    .request
                    .conditional_branch_uses_compressed_registers(mnemonic)
            });
            let compressed_destinations = registers
                .iter()
                .copied()
                .filter(|register| (8..=15).contains(register))
                .collect::<Vec<_>>();
            if !emitted_focused_branch
                && step + 1 == body_length
                && compressed_branch_source
                && compressed_destinations.is_empty()
            {
                return Err(FragmentValidationError::CapabilityUnavailable(
                    "compressed conditional branch requires an x8..x15 ordinary source".into(),
                ));
            }
            let destination =
                if !emitted_focused_branch && step + 1 == body_length && compressed_branch_source {
                    compressed_destinations[rng.index(compressed_destinations.len())]
                } else {
                    registers[rng.index(registers.len())]
                };
            let right = registers[rng.index(registers.len())];
            emit_operation(
                &mut emitter,
                &mut rng,
                &operation,
                destination,
                previous,
                right,
                step % 3 == 2,
            )?;
            previous = destination;
            if step % 4 == 3 || step + 1 == body_length {
                // A branch whose taken and not-taken paths both continue at
                // the same instruction: the condition is a real dependency on
                // the chain, but the retired instruction sequence is identical
                // either way.
                let after = format!("{stem}_b{step}_after");
                if !emitted_focused_branch {
                    if let Some(mnemonic) = context.spec.focused_branch_opcode.as_deref() {
                        let second = (context.request.conditional_branch_source_count(mnemonic)
                            == Some(2))
                        .then_some(0);
                        emitter
                            .conditional_branch(mnemonic, destination, second, after.clone())
                            .map_err(emit_error)?;
                        emitted_focused_branch = true;
                    } else {
                        emitter.branch_not_zero(destination, after.clone());
                    }
                } else {
                    emitter.branch_not_zero(destination, after.clone());
                }
                emitter.label(after);
            }
        }
        // `previous` remains in an ordinary destination and is already
        // observable; do not append an operation outside the weighted cycle.
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), ByteSet::new())
}

/// Several short independent chains per hart.
///
/// Independent chains give the out-of-order engine more freedom than one long
/// chain while keeping every value single-valued: each chain reads only values
/// this fragment wrote.
fn independent_chains(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let hart_count = context.hart_count();
    let body_length = context.core_body_iterations();
    let mut emitters = Vec::with_capacity(hart_count as usize);
    for hart in 0..hart_count {
        let mut emitter = emitter_for(hart, context);
        let mut rng = context.rng_for_slot_compatible(
            hart,
            0x494e_4445_5000,
            0,
            0x494e_4445_5000 ^ u64::from(hart),
        );
        let mut operations = AluOperationCycle::new(context, &mut rng)?;
        let registers = emitter.registers.ordinary();
        // Give every register its own seed so the chains start independent.
        seed_ordinary(context, &mut emitter, &mut rng)?;
        super::ready(&mut emitter, context)?;
        // Two disjoint register pairs form independent recurrence chains when
        // the requested body has at least two operations. The second register
        // in each pair is a seeded, read-only operand; neither chain consumes
        // the other's evolving value. Keep the emitted operation count exactly
        // equal to the descriptor's body budget.
        for step in 0..body_length {
            let operation = operations.next(&mut rng);
            let chain = step % 2;
            let destination = registers[chain * 2];
            let right = registers[chain * 2 + 1];
            emit_operation(
                &mut emitter,
                &mut rng,
                &operation,
                destination,
                destination,
                right,
                step % 3 == 2,
            )?;
        }
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), ByteSet::new())
}

/// Deliberately create two writes to one architectural register before using
/// its younger version. Every write remains an ordinary compared event; the
/// final consumer makes the selected post-WAW value live in the dataflow.
fn write_after_write_chain(
    context: &mut FragmentBuildContext<'_>,
    variant: &str,
) -> Result<PairFragment, FragmentValidationError> {
    let body_length = context.core_body_iterations();
    let mut emitters = Vec::with_capacity(context.hart_count() as usize);
    for hart in 0..context.hart_count() {
        let mut emitter = emitter_for(hart, context);
        let mut rng =
            context.rng_for_slot_compatible(hart, 0x5741_5700, 0, 0x5741_5700 ^ u64::from(hart));
        let mut operations = AluOperationCycle::new(context, &mut rng)?;
        let registers = emitter.registers.ordinary();
        seed_ordinary(context, &mut emitter, &mut rng)?;
        super::ready(&mut emitter, context)?;

        let target = registers[0];
        let source = registers[1];
        let right = registers[2];
        let consumer = registers[3];
        let mut body_operations = operations;
        let stream_checkpoint = context.random_stream_checkpoint();
        context.with_candidate_using_rng_state(
            &mut emitter,
            &mut rng,
            stream_checkpoint,
            &mut body_operations,
            |emitter, rng, operations| {
                for step in 0..body_length {
                    let older = operations.next(rng);
                    let younger = operations.next(rng);
                    let consume = operations.next(rng);
                    emit_waw_triplet(
                        emitter, rng, &older, &younger, &consume, target, source, right, consumer,
                        step,
                    )?;
                }
                Ok(())
            },
        )?;
        emitters.push(emitter);
    }
    finish_fragment(context, variant, emitters, Vec::new(), ByteSet::new())
}

/// Emit one WAW producer pair followed by a consumer of the younger GPR
/// version. Keep the version checks beside the actual emission path so a
/// future operand adaptation cannot silently turn the relation into two
/// unrelated writes or make the consumer read the older value.
fn emit_waw_triplet(
    emitter: &mut HartEmitter,
    rng: &mut SplitMix64,
    older: &str,
    younger: &str,
    consume: &str,
    target: u8,
    source: u8,
    right: u8,
    consumer: u8,
    step: usize,
) -> Result<(), FragmentValidationError> {
    let target_before = emitter.register_version(target);
    let source_before = emitter.register_version(source);
    let right_before = emitter.register_version(right);

    emit_operation(
        emitter,
        rng,
        older,
        target,
        source,
        right,
        step % 3 == 2,
    )?;
    let older_version = emitter.register_version(target);
    if older_version.version != target_before.version.wrapping_add(1)
        || emitter.register_version(source) != source_before
        || emitter.register_version(right) != right_before
    {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "WAW step {step} did not preserve the older target write and its independent source versions"
        )));
    }

    emit_operation(
        emitter,
        rng,
        younger,
        target,
        target,
        source,
        step % 3 == 1,
    )?;
    let younger_version = emitter.register_version(target);
    if younger_version.version != older_version.version.wrapping_add(1)
        || emitter.register_version(source) != source_before
    {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "WAW step {step} did not create a consecutive younger write to the same target register"
        )));
    }

    // `emit_operation`'s LeftInput contract requires the consumer to carry
    // `target` as an architectural source. Snapshot the exact younger version
    // at the read boundary, then ensure the consumer itself leaves that live
    // value intact while producing its ordinary destination write.
    let consumer_input = emitter.register_version(target);
    let consumer_before = emitter.register_version(consumer);
    if consumer_input != younger_version {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "WAW step {step} consumer was not bound to the younger target version"
        )));
    }
    emit_operation(
        emitter,
        rng,
        consume,
        consumer,
        target,
        right,
        step % 3 == 0,
    )?;
    let consumer_after = emitter.register_version(consumer);
    if emitter.register_version(target) != younger_version
        // A focused tied-destination operation may need an explicit, fully
        // compared copy into `consumer` before its target instruction. The
        // LeftInput contract proves that copy consumes the younger WAW value;
        // therefore allow the consumer version to advance more than once.
        || consumer_after.version <= consumer_before.version
        || emitter.register_version(source) != source_before
        || emitter.register_version(right) != right_before
    {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "WAW step {step} consumer did not consume and preserve the younger target version"
        )));
    }
    Ok(())
}
