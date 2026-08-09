//! Typed cross-sequence register dependency planning.
//!
//! This module owns scalar and vector RAW/WAR/WAW/result-feedback rewriting
//! for complete generated streams. Execution harnesses must not reproduce or
//! partially reapply these operand relationships after multi-hart coupling.

use std::collections::{BTreeSet, HashSet};

use log::info;
use rand::{prelude::IndexedRandom as _, seq::SliceRandom as _};
use riscv_instruction_types::{
    GeneratedRegisterDependencyChain, GeneratedRegisterDependencyEdge, HartRegisterDependencyPlan,
    InstructionSequence, InstructionSequenceHints, MultihartInstructionProgram,
    MultihartSequencePlan, RandomConfig, RegisterBank, RegisterDependencyPattern,
    RegisterNumbering, RuntimeOperandAccess, RuntimeOperandUsage, RuntimeRegister,
    RuntimeRegisterAssignment, RuntimeRegisterOperand, RuntimeRegisterRole,
    VectorRegisterGroupOperand, VectorTypeImmediate, vector_register_group_layout_is_legal,
    vector_register_group_operands,
};

use crate::RiscvInstruction;

#[derive(Debug, Clone, PartialEq, Eq)]
/// Failure to materialize a requested register dependency without violating a
/// target's typed operand or multi-hart ownership constraints.
pub enum DependencyGenerationError {
    RegisterDependencyCoverageUnavailable {
        hart_id: u32,
        eligible_slots: usize,
        target_slots: usize,
        maximum_chainable_slots: usize,
        excluded_multicore_slots: usize,
    },
    RegisterDependencyRegisterUnavailable {
        hart_id: u32,
        register_min: u8,
        register_max: u8,
    },
    RegisterDependencyRewriteFailed {
        hart_id: u32,
        slot: usize,
        operand: &'static str,
        message: String,
    },
    RegisterDependencyVerificationFailed {
        hart_id: u32,
        pattern: RegisterDependencyPattern,
        earlier_slot: usize,
        later_slot: usize,
        register: u8,
        message: String,
    },
    VectorRegisterDependencyCoverageUnavailable {
        hart_id: u32,
        eligible_slots: usize,
        target_slots: usize,
        covered_slots: usize,
        excluded_slots: usize,
    },
    VectorRegisterDependencyMetadataMissing {
        hart_id: u32,
        slot: usize,
        message: String,
    },
    VectorRegisterDependencyVerificationFailed {
        hart_id: u32,
        pattern: RegisterDependencyPattern,
        earlier_slot: usize,
        later_slot: usize,
        start_register: u8,
        end_register: u8,
        message: String,
    },
}

impl std::fmt::Display for DependencyGenerationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "typed register dependency generation failed: {self:?}"
        )
    }
}

impl std::error::Error for DependencyGenerationError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PhysicalRegisterKey {
    bank: RegisterBank,
    physical_number: u8,
}

impl PhysicalRegisterKey {
    fn assignment(self) -> RuntimeRegisterAssignment {
        RuntimeRegisterAssignment {
            bank: self.bank,
            number: self.physical_number,
            numbering: RegisterNumbering::Physical,
        }
    }
}

impl From<RuntimeRegister> for PhysicalRegisterKey {
    fn from(register: RuntimeRegister) -> Self {
        Self {
            bank: register.bank,
            physical_number: register.physical_number,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RegisterDependencyEdge {
    pattern: RegisterDependencyPattern,
    earlier_slot: usize,
    later_slot: usize,
    register: PhysicalRegisterKey,
    earlier_operands: Vec<&'static str>,
    later_operands: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RegisterDependencyChain {
    pattern: RegisterDependencyPattern,
    slots: Vec<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct RegisterDependencyPlan {
    eligible_slot_count: usize,
    target_slot_count: usize,
    covered_slot_count: usize,
    chains: Vec<RegisterDependencyChain>,
    edges: Vec<RegisterDependencyEdge>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct VectorRegisterDependencyEdge {
    pattern: RegisterDependencyPattern,
    earlier_slot: usize,
    later_slot: usize,
    start_register: u8,
    register_count: u8,
    earlier_operands: Vec<&'static str>,
    later_operands: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct VectorRegisterDependencyChain {
    pattern: RegisterDependencyPattern,
    slots: Vec<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct VectorRegisterDependencyPlan {
    eligible_slot_count: usize,
    target_slot_count: usize,
    covered_slot_count: usize,
    chains: Vec<VectorRegisterDependencyChain>,
    edges: Vec<VectorRegisterDependencyEdge>,
}
fn scalar_dependency_operands(
    sequence: &InstructionSequence<RiscvInstruction>,
) -> Option<(RuntimeRegisterOperand, Vec<RuntimeRegisterOperand>)> {
    if !sequence.pre_instructions.is_empty()
        || !sequence.post_instructions.is_empty()
        || !sequence.instruction.memory_operands().is_empty()
        || sequence
            .instruction
            .sequence_scalar_integer_dependency_class()
            .is_none()
    {
        return None;
    }

    let operands = sequence.instruction.register_operands();
    if operands.iter().any(|operand| {
        operand.register.bank != RegisterBank::Integer
            || operand.role != RuntimeRegisterRole::Plain
            || !matches!(
                operand.usage,
                RuntimeOperandUsage::Source | RuntimeOperandUsage::Destination
            )
    }) {
        return None;
    }

    let mut destinations = operands
        .iter()
        .filter(|operand| operand.usage == RuntimeOperandUsage::Destination)
        .cloned();
    let destination = destinations.next()?;
    if destinations.next().is_some() {
        return None;
    }
    let sources = operands
        .into_iter()
        .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
        .collect::<Vec<_>>();
    (!sources.is_empty()).then_some((destination, sources))
}

fn dependency_eligible_runs(
    sequences: &[InstructionSequence<RiscvInstruction>],
    excluded_slots: &HashSet<usize>,
) -> (usize, Vec<Vec<usize>>) {
    let mut eligible_count = 0usize;
    let mut runs = Vec::<Vec<usize>>::new();
    let mut current_run = Vec::new();

    for (slot, sequence) in sequences.iter().enumerate() {
        let eligible =
            !excluded_slots.contains(&slot) && scalar_dependency_operands(sequence).is_some();
        if eligible {
            eligible_count += 1;
            current_run.push(slot);
        } else if !current_run.is_empty() {
            runs.push(std::mem::take(&mut current_run));
        }
    }
    if !current_run.is_empty() {
        runs.push(current_run);
    }

    (eligible_count, runs)
}

fn compact_dependency_eligible_sequences<R: rand::Rng>(
    sequences: &mut [InstructionSequence<RiscvInstruction>],
    excluded_slots: &HashSet<usize>,
    rng: &mut R,
) {
    let mut segment_start = 0usize;
    while segment_start < sequences.len() {
        if excluded_slots.contains(&segment_start) {
            segment_start += 1;
            continue;
        }
        let mut segment_end = segment_start;
        while segment_end < sequences.len() && !excluded_slots.contains(&segment_end) {
            segment_end += 1;
        }

        let segment = sequences[segment_start..segment_end].to_vec();
        let (mut eligible, other): (Vec<_>, Vec<_>) = segment
            .into_iter()
            .partition(|sequence| scalar_dependency_operands(sequence).is_some());
        if eligible.len() >= 2 && !other.is_empty() {
            eligible.shuffle(rng);
            // Keep the completed dependency block at a segment edge. A later planner for a
            // different register bank may then compact its own targets in the remaining
            // contiguous region without moving or splitting this chain.
            let insertion = if rng.random::<bool>() { 0 } else { other.len() };
            let reordered = other[..insertion]
                .iter()
                .cloned()
                .chain(eligible)
                .chain(other[insertion..].iter().cloned())
                .collect::<Vec<_>>();
            sequences[segment_start..segment_end].clone_from_slice(&reordered);
        }
        segment_start = segment_end;
    }
}

fn maximum_partitionable_coverage(run_len: usize, chain_min: usize, chain_max: usize) -> usize {
    (chain_min..=run_len)
        .rev()
        .find(|&covered| {
            let minimum_chain_count = covered.div_ceil(chain_max);
            let maximum_chain_count = covered / chain_min;
            minimum_chain_count <= maximum_chain_count
        })
        .unwrap_or(0)
}

fn partition_dependency_run<R: rand::Rng>(
    run: &[usize],
    chain_min: usize,
    chain_max: usize,
    rng: &mut R,
) -> Vec<Vec<usize>> {
    let covered = maximum_partitionable_coverage(run.len(), chain_min, chain_max);
    if covered == 0 {
        return Vec::new();
    }

    let minimum_chain_count = covered.div_ceil(chain_max);
    let maximum_chain_count = covered / chain_min;
    let chain_count = rng.random_range(minimum_chain_count..=maximum_chain_count);
    let mut lengths = vec![chain_min; chain_count];
    let mut remaining = covered - chain_count * chain_min;
    let mut order = (0..chain_count).collect::<Vec<_>>();
    order.shuffle(rng);
    while remaining > 0 {
        let mut made_progress = false;
        for &index in &order {
            if lengths[index] == chain_max {
                continue;
            }
            lengths[index] += 1;
            remaining -= 1;
            made_progress = true;
            if remaining == 0 {
                break;
            }
        }
        debug_assert!(made_progress);
        order.shuffle(rng);
    }
    lengths.shuffle(rng);

    let unused = run.len() - covered;
    let start = if unused == 0 {
        0
    } else {
        rng.random_range(0..=unused)
    };
    let mut cursor = start;
    let mut chains = Vec::with_capacity(lengths.len());
    for length in lengths {
        chains.push(run[cursor..cursor + length].to_vec());
        cursor += length;
    }
    chains
}

fn dependency_register_candidates(
    config: &RandomConfig,
) -> impl Iterator<Item = PhysicalRegisterKey> {
    let (start, end) = config.register_operand_config.integer_register_number_range;
    (start.max(1)..=end)
        .filter(|number| config.integer_register_is_comparable(*number))
        .map(|physical_number| PhysicalRegisterKey {
            bank: RegisterBank::Integer,
            physical_number,
        })
}

fn choose_dependency_register<R: rand::Rng>(
    config: &RandomConfig,
    hart_id: u32,
    rng: &mut R,
) -> Result<PhysicalRegisterKey, DependencyGenerationError> {
    let candidates = dependency_register_candidates(config).collect::<Vec<_>>();
    candidates.choose(rng).copied().ok_or_else(|| {
        let (register_min, register_max) =
            config.register_operand_config.integer_register_number_range;
        DependencyGenerationError::RegisterDependencyRegisterUnavailable {
            hart_id,
            register_min,
            register_max,
        }
    })
}

fn rewrite_dependency_operand(
    sequences: &mut [InstructionSequence<RiscvInstruction>],
    hart_id: u32,
    slot: usize,
    operand: &'static str,
    register: PhysicalRegisterKey,
) -> Result<(), DependencyGenerationError> {
    sequences[slot]
        .instruction
        .set_register_operand(operand, register.assignment())
        .map(|_| ())
        .map_err(
            |error| DependencyGenerationError::RegisterDependencyRewriteFailed {
                hart_id,
                slot,
                operand,
                message: error.to_string(),
            },
        )
}

fn dependency_operand_register(
    sequence: &InstructionSequence<RiscvInstruction>,
    operand_name: &'static str,
) -> Option<PhysicalRegisterKey> {
    sequence
        .instruction
        .register_operands()
        .into_iter()
        .find(|operand| operand.name == operand_name)
        .map(|operand| PhysicalRegisterKey::from(operand.register))
}

fn verify_register_dependency_plan(
    sequences: &[InstructionSequence<RiscvInstruction>],
    hart_id: u32,
    plan: &RegisterDependencyPlan,
) -> Result<(), DependencyGenerationError> {
    for edge in &plan.edges {
        let verify_operands =
            |slot: usize, names: &[&'static str]| -> Result<(), DependencyGenerationError> {
                for &name in names {
                    let actual = dependency_operand_register(&sequences[slot], name);
                    if actual != Some(edge.register) {
                        return Err(
                            DependencyGenerationError::RegisterDependencyVerificationFailed {
                                hart_id,
                                pattern: edge.pattern,
                                earlier_slot: edge.earlier_slot,
                                later_slot: edge.later_slot,
                                register: edge.register.physical_number,
                                message: format!(
                                    "operand `{name}` at slot {slot} resolved to {actual:?}"
                                ),
                            },
                        );
                    }
                }
                Ok(())
            };

        if edge.register.bank != RegisterBank::Integer || edge.register.physical_number == 0 {
            return Err(
                DependencyGenerationError::RegisterDependencyVerificationFailed {
                    hart_id,
                    pattern: edge.pattern,
                    earlier_slot: edge.earlier_slot,
                    later_slot: edge.later_slot,
                    register: edge.register.physical_number,
                    message: "dependency register is not a writable integer register".to_string(),
                },
            );
        }
        if edge.later_slot != edge.earlier_slot + 1 {
            return Err(
                DependencyGenerationError::RegisterDependencyVerificationFailed {
                    hart_id,
                    pattern: edge.pattern,
                    earlier_slot: edge.earlier_slot,
                    later_slot: edge.later_slot,
                    register: edge.register.physical_number,
                    message: "dependency edge is not between adjacent instruction sequences"
                        .to_string(),
                },
            );
        }
        verify_operands(edge.earlier_slot, &edge.earlier_operands)?;
        verify_operands(edge.later_slot, &edge.later_operands)?;
    }
    Ok(())
}

fn apply_register_dependency_chain<R: rand::Rng>(
    sequences: &mut [InstructionSequence<RiscvInstruction>],
    config: &RandomConfig,
    hart_id: u32,
    slots: &[usize],
    pattern: RegisterDependencyPattern,
    rng: &mut R,
) -> Result<Vec<RegisterDependencyEdge>, DependencyGenerationError> {
    let operands = slots
        .iter()
        .map(|&slot| {
            scalar_dependency_operands(&sequences[slot])
                .expect("dependency slots were selected only from the structured safe allow-list")
        })
        .collect::<Vec<_>>();
    let mut edges = Vec::with_capacity(slots.len().saturating_sub(1));

    match pattern {
        RegisterDependencyPattern::Raw => {
            for index in 0..slots.len() - 1 {
                let register = choose_dependency_register(config, hart_id, rng)?;
                let source = operands[index + 1]
                    .1
                    .choose(rng)
                    .expect("dependency-safe instruction has a source operand");
                rewrite_dependency_operand(
                    sequences,
                    hart_id,
                    slots[index],
                    operands[index].0.name,
                    register,
                )?;
                rewrite_dependency_operand(
                    sequences,
                    hart_id,
                    slots[index + 1],
                    source.name,
                    register,
                )?;
                edges.push(RegisterDependencyEdge {
                    pattern,
                    earlier_slot: slots[index],
                    later_slot: slots[index + 1],
                    register,
                    earlier_operands: vec![operands[index].0.name],
                    later_operands: vec![source.name],
                });
            }
        }
        RegisterDependencyPattern::War => {
            for index in 0..slots.len() - 1 {
                let register = choose_dependency_register(config, hart_id, rng)?;
                let source = operands[index]
                    .1
                    .choose(rng)
                    .expect("dependency-safe instruction has a source operand");
                rewrite_dependency_operand(
                    sequences,
                    hart_id,
                    slots[index],
                    source.name,
                    register,
                )?;
                rewrite_dependency_operand(
                    sequences,
                    hart_id,
                    slots[index + 1],
                    operands[index + 1].0.name,
                    register,
                )?;
                edges.push(RegisterDependencyEdge {
                    pattern,
                    earlier_slot: slots[index],
                    later_slot: slots[index + 1],
                    register,
                    earlier_operands: vec![source.name],
                    later_operands: vec![operands[index + 1].0.name],
                });
            }
        }
        RegisterDependencyPattern::Waw => {
            let register = choose_dependency_register(config, hart_id, rng)?;
            for (index, &slot) in slots.iter().enumerate() {
                rewrite_dependency_operand(
                    sequences,
                    hart_id,
                    slot,
                    operands[index].0.name,
                    register,
                )?;
            }
            for index in 0..slots.len() - 1 {
                edges.push(RegisterDependencyEdge {
                    pattern,
                    earlier_slot: slots[index],
                    later_slot: slots[index + 1],
                    register,
                    earlier_operands: vec![operands[index].0.name],
                    later_operands: vec![operands[index + 1].0.name],
                });
            }
        }
        RegisterDependencyPattern::ResultFeedback => {
            let register = choose_dependency_register(config, hart_id, rng)?;
            rewrite_dependency_operand(sequences, hart_id, slots[0], operands[0].0.name, register)?;
            for index in 1..slots.len() {
                let source = operands[index]
                    .1
                    .choose(rng)
                    .expect("dependency-safe instruction has a source operand");
                rewrite_dependency_operand(
                    sequences,
                    hart_id,
                    slots[index],
                    source.name,
                    register,
                )?;
                rewrite_dependency_operand(
                    sequences,
                    hart_id,
                    slots[index],
                    operands[index].0.name,
                    register,
                )?;
                edges.push(RegisterDependencyEdge {
                    pattern,
                    earlier_slot: slots[index - 1],
                    later_slot: slots[index],
                    register,
                    earlier_operands: vec![operands[index - 1].0.name],
                    later_operands: vec![source.name, operands[index].0.name],
                });
            }
        }
    }

    Ok(edges)
}

fn apply_register_dependency_chains<R: rand::Rng>(
    sequences: &mut Vec<InstructionSequence<RiscvInstruction>>,
    config: &RandomConfig,
    hart_id: u32,
    excluded_slots: &HashSet<usize>,
    rng: &mut R,
) -> Result<RegisterDependencyPlan, DependencyGenerationError> {
    let dependency = &config.register_dependency_config;
    if !dependency.is_enabled() {
        return Ok(RegisterDependencyPlan::default());
    }

    let mut candidate = sequences.clone();
    compact_dependency_eligible_sequences(&mut candidate, excluded_slots, rng);
    let (eligible_slot_count, runs) = dependency_eligible_runs(&candidate, excluded_slots);
    let (chain_min, chain_max) = dependency.chain_length_range;
    let requested_by_ratio =
        ((eligible_slot_count as f64) * dependency.chain_ratio).round() as usize;
    let target_slot_count = requested_by_ratio.max(chain_min);
    let mut available_chains = runs
        .iter()
        .flat_map(|run| partition_dependency_run(run, chain_min, chain_max, rng))
        .collect::<Vec<_>>();
    let maximum_chainable_slots = available_chains.iter().map(Vec::len).sum::<usize>();
    if maximum_chainable_slots < target_slot_count {
        return Err(
            DependencyGenerationError::RegisterDependencyCoverageUnavailable {
                hart_id,
                eligible_slots: eligible_slot_count,
                target_slots: target_slot_count,
                maximum_chainable_slots,
                excluded_multicore_slots: excluded_slots.len(),
            },
        );
    }

    available_chains.shuffle(rng);
    let mut selected_chains = Vec::new();
    let mut covered_slot_count = 0usize;
    for slots in available_chains {
        covered_slot_count += slots.len();
        selected_chains.push(slots);
        if covered_slot_count >= target_slot_count {
            break;
        }
    }

    let mut plan = RegisterDependencyPlan {
        eligible_slot_count,
        target_slot_count,
        covered_slot_count,
        chains: Vec::with_capacity(selected_chains.len()),
        edges: Vec::new(),
    };
    for slots in selected_chains {
        let pattern = *dependency
            .patterns
            .choose(rng)
            .expect("enabled dependency config has a nonempty pattern domain");
        let edges =
            apply_register_dependency_chain(&mut candidate, config, hart_id, &slots, pattern, rng)?;
        plan.chains.push(RegisterDependencyChain { pattern, slots });
        plan.edges.extend(edges);
    }
    verify_register_dependency_plan(&candidate, hart_id, &plan)?;
    *sequences = candidate;

    let raw = plan
        .chains
        .iter()
        .filter(|chain| chain.pattern == RegisterDependencyPattern::Raw)
        .count();
    let war = plan
        .chains
        .iter()
        .filter(|chain| chain.pattern == RegisterDependencyPattern::War)
        .count();
    let waw = plan
        .chains
        .iter()
        .filter(|chain| chain.pattern == RegisterDependencyPattern::Waw)
        .count();
    let feedback = plan
        .chains
        .iter()
        .filter(|chain| chain.pattern == RegisterDependencyPattern::ResultFeedback)
        .count();
    info!(
        "hart {} scalar register dependencies: eligible_slots={}, target_slots={}, covered_slots={}, chains={}, edges={}, raw_chains={}, war_chains={}, waw_chains={}, feedback_chains={}",
        hart_id,
        plan.eligible_slot_count,
        plan.target_slot_count,
        plan.covered_slot_count,
        plan.chains.len(),
        plan.edges.len(),
        raw,
        war,
        waw,
        feedback,
    );

    Ok(plan)
}
#[derive(Debug, Clone)]
struct VectorDependencyOperands {
    destination: VectorRegisterGroupOperand,
    sources: Vec<VectorRegisterGroupOperand>,
}

fn sequence_vector_type_immediate(
    sequence: &InstructionSequence<RiscvInstruction>,
) -> Option<VectorTypeImmediate> {
    sequence
        .pre_instructions
        .iter()
        .rev()
        .find_map(InstructionSequenceHints::sequence_vector_type_immediate)
}

fn vector_dependency_operands(
    sequence: &InstructionSequence<RiscvInstruction>,
) -> Option<VectorDependencyOperands> {
    sequence.instruction.sequence_vector_instruction_name()?;
    if !sequence.instruction.memory_operands().is_empty() {
        return None;
    }
    let vtype = sequence_vector_type_immediate(sequence)?;
    let groups = vector_register_group_operands(&sequence.instruction, vtype).ok()?;
    let mut destinations = groups.iter().copied().filter(|group| group.is_destination);
    let destination = destinations.next()?;
    if destinations.next().is_some() || destination.start_register == 0 {
        return None;
    }
    let sources = groups
        .into_iter()
        .filter(|group| !group.is_destination && group.start_register != 0)
        .collect::<Vec<_>>();
    (!sources.is_empty()).then_some(VectorDependencyOperands {
        destination,
        sources,
    })
}

fn validate_vector_dependency_metadata(
    sequences: &[InstructionSequence<RiscvInstruction>],
    hart_id: u32,
) -> Result<(), DependencyGenerationError> {
    for (slot, sequence) in sequences.iter().enumerate() {
        if sequence
            .instruction
            .sequence_vector_instruction_name()
            .is_none()
            || !sequence.instruction.memory_operands().is_empty()
            || sequence
                .instruction
                .register_operands()
                .iter()
                .all(|operand| operand.register.bank != RegisterBank::Vector)
        {
            continue;
        }
        let Some(vtype) = sequence_vector_type_immediate(sequence) else {
            return Err(DependencyGenerationError::VectorRegisterDependencyMetadataMissing {
                hart_id,
                slot,
                message:
                    "vector target has encoded vector operands but no structured VSET vtypei helper"
                        .to_string(),
            });
        };
        vector_register_group_operands(&sequence.instruction, vtype).map_err(|error| {
            DependencyGenerationError::VectorRegisterDependencyMetadataMissing {
                hart_id,
                slot,
                message: format!("cannot reconstruct typed vector groups: {error}"),
            }
        })?;
    }
    Ok(())
}

fn compact_vector_dependency_eligible_sequences<R: rand::Rng>(
    sequences: &mut [InstructionSequence<RiscvInstruction>],
    excluded_slots: &HashSet<usize>,
    rng: &mut R,
) {
    let mut segment_start = 0usize;
    while segment_start < sequences.len() {
        if excluded_slots.contains(&segment_start) {
            segment_start += 1;
            continue;
        }
        let mut segment_end = segment_start;
        while segment_end < sequences.len() && !excluded_slots.contains(&segment_end) {
            segment_end += 1;
        }

        let segment = sequences[segment_start..segment_end].to_vec();
        let (mut eligible, other): (Vec<_>, Vec<_>) = segment
            .into_iter()
            .partition(|sequence| vector_dependency_operands(sequence).is_some());
        if eligible.len() >= 2 && !other.is_empty() {
            eligible.shuffle(rng);
            let insertion = if rng.random::<bool>() { 0 } else { other.len() };
            let reordered = other[..insertion]
                .iter()
                .cloned()
                .chain(eligible)
                .chain(other[insertion..].iter().cloned())
                .collect::<Vec<_>>();
            sequences[segment_start..segment_end].clone_from_slice(&reordered);
        }
        segment_start = segment_end;
    }
}

fn vector_dependency_eligible_runs(
    sequences: &[InstructionSequence<RiscvInstruction>],
    excluded_slots: &HashSet<usize>,
) -> (usize, Vec<Vec<usize>>) {
    let mut eligible_count = 0usize;
    let mut runs = Vec::new();
    let mut current = Vec::new();
    for (slot, sequence) in sequences.iter().enumerate() {
        let eligible =
            !excluded_slots.contains(&slot) && vector_dependency_operands(sequence).is_some();
        if eligible {
            eligible_count += 1;
            current.push(slot);
        } else if !current.is_empty() {
            runs.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        runs.push(current);
    }
    (eligible_count, runs)
}

fn set_vector_group_start(
    instruction: &mut RiscvInstruction,
    operand_name: &'static str,
    start_register: u8,
) -> Result<(), String> {
    instruction
        .set_register_operand(
            operand_name,
            RuntimeRegisterAssignment {
                bank: RegisterBank::Vector,
                number: start_register,
                numbering: RegisterNumbering::Physical,
            },
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn register_group_contains(start: u8, count: u8, register: u8) -> bool {
    register >= start && register < start + count
}

fn instruction_writes_vector_group(instruction: &RiscvInstruction, start: u8, count: u8) -> bool {
    instruction.register_operands().into_iter().any(|operand| {
        operand.register.bank == RegisterBank::Vector
            && operand.usage == RuntimeOperandUsage::Destination
            && register_group_contains(start, count, operand.register.physical_number)
    })
}

fn remove_vector_group_initialization(
    sequence: &mut InstructionSequence<RiscvInstruction>,
    start: u8,
    count: u8,
) {
    sequence.pre_instructions.retain(|instruction| {
        instruction.sequence_vector_instruction_name() != Some("vl1re8.v")
            || !instruction_writes_vector_group(instruction, start, count)
    });
}

fn inter_sequence_helpers_write_vector_group(
    earlier: &InstructionSequence<RiscvInstruction>,
    later: &InstructionSequence<RiscvInstruction>,
    start: u8,
    count: u8,
) -> bool {
    earlier
        .post_instructions
        .iter()
        .chain(&later.pre_instructions)
        .any(|instruction| instruction_writes_vector_group(instruction, start, count))
}

fn rewritten_vector_sequence(
    sequence: &InstructionSequence<RiscvInstruction>,
    assignments: &[(&'static str, u8)],
    shared_start: u8,
    shared_count: u8,
    config: &RandomConfig,
) -> Option<InstructionSequence<RiscvInstruction>> {
    let mut rewritten = sequence.clone();
    for &(operand, start) in assignments {
        set_vector_group_start(&mut rewritten.instruction, operand, start).ok()?;
    }
    let vtype = sequence_vector_type_immediate(&rewritten)?;
    if !vector_register_group_layout_is_legal(
        &rewritten.instruction,
        vtype,
        &config.vector_execution_config.register_group_relationships,
    )
    .ok()?
    {
        return None;
    }
    remove_vector_group_initialization(&mut rewritten, shared_start, shared_count);
    (!rewritten.pre_instructions.iter().any(|instruction| {
        instruction_writes_vector_group(instruction, shared_start, shared_count)
    }))
    .then_some(rewritten)
}

fn apply_vector_dependency_chain<R: rand::Rng>(
    sequences: &mut [InstructionSequence<RiscvInstruction>],
    slots: &[usize],
    pattern: RegisterDependencyPattern,
    config: &RandomConfig,
    rng: &mut R,
) -> Result<Vec<VectorRegisterDependencyEdge>, String> {
    if slots.len() < 2 || slots.windows(2).any(|pair| pair[1] != pair[0] + 1) {
        return Err(
            "vector dependency chain slots must be adjacent and contain at least two targets"
                .to_string(),
        );
    }
    let first = vector_dependency_operands(&sequences[slots[0]])
        .ok_or_else(|| format!("slot {} is not vector-dependency eligible", slots[0]))?;
    let mut edges = Vec::with_capacity(slots.len() - 1);

    match pattern {
        RegisterDependencyPattern::Raw => {
            for pair in slots.windows(2) {
                let earlier_slot = pair[0];
                let later_slot = pair[1];
                let earlier = vector_dependency_operands(&sequences[earlier_slot])
                    .ok_or_else(|| format!("slot {earlier_slot} lost vector metadata"))?;
                let later = vector_dependency_operands(&sequences[later_slot])
                    .ok_or_else(|| format!("slot {later_slot} lost vector metadata"))?;
                let mut candidates = later
                    .sources
                    .iter()
                    .copied()
                    .filter(|source| source.register_count == earlier.destination.register_count)
                    .filter_map(|source| {
                        rewritten_vector_sequence(
                            &sequences[later_slot],
                            &[(source.operand_name, earlier.destination.start_register)],
                            earlier.destination.start_register,
                            earlier.destination.register_count,
                            config,
                        )
                        .map(|rewritten| (source, rewritten))
                    })
                    .collect::<Vec<_>>();
                candidates.shuffle(rng);
                let (source, rewritten) = candidates.into_iter().next().ok_or_else(|| {
                    format!(
                        "no source at slot {later_slot} can read {} physical registers beginning at v{} from slot {earlier_slot}",
                        earlier.destination.register_count, earlier.destination.start_register
                    )
                })?;
                sequences[later_slot] = rewritten;
                edges.push(VectorRegisterDependencyEdge {
                    pattern,
                    earlier_slot,
                    later_slot,
                    start_register: earlier.destination.start_register,
                    register_count: earlier.destination.register_count,
                    earlier_operands: vec![earlier.destination.operand_name],
                    later_operands: vec![source.operand_name],
                });
            }
        }
        RegisterDependencyPattern::War => {
            for pair in slots.windows(2) {
                let earlier_slot = pair[0];
                let later_slot = pair[1];
                let earlier = vector_dependency_operands(&sequences[earlier_slot])
                    .ok_or_else(|| format!("slot {earlier_slot} lost vector metadata"))?;
                let later = vector_dependency_operands(&sequences[later_slot])
                    .ok_or_else(|| format!("slot {later_slot} lost vector metadata"))?;
                let mut candidates = earlier
                    .sources
                    .iter()
                    .copied()
                    .filter(|source| source.register_count == later.destination.register_count)
                    .filter_map(|source| {
                        rewritten_vector_sequence(
                            &sequences[later_slot],
                            &[(later.destination.operand_name, source.start_register)],
                            source.start_register,
                            source.register_count,
                            config,
                        )
                        .map(|rewritten| (source, rewritten))
                    })
                    .collect::<Vec<_>>();
                candidates.shuffle(rng);
                let (source, rewritten) = candidates.into_iter().next().ok_or_else(|| {
                    format!(
                        "no destination at slot {later_slot} can overwrite a source group from slot {earlier_slot}"
                    )
                })?;
                sequences[later_slot] = rewritten;
                edges.push(VectorRegisterDependencyEdge {
                    pattern,
                    earlier_slot,
                    later_slot,
                    start_register: source.start_register,
                    register_count: source.register_count,
                    earlier_operands: vec![source.operand_name],
                    later_operands: vec![later.destination.operand_name],
                });
            }
        }
        RegisterDependencyPattern::Waw => {
            let shared = first.destination;
            for pair in slots.windows(2) {
                let earlier_slot = pair[0];
                let later_slot = pair[1];
                let earlier = vector_dependency_operands(&sequences[earlier_slot])
                    .ok_or_else(|| format!("slot {earlier_slot} lost vector metadata"))?;
                let later = vector_dependency_operands(&sequences[later_slot])
                    .ok_or_else(|| format!("slot {later_slot} lost vector metadata"))?;
                if earlier.destination.start_register != shared.start_register
                    || earlier.destination.register_count != shared.register_count
                    || later.destination.register_count != shared.register_count
                {
                    return Err(format!(
                        "slot {later_slot} destination cannot share the first {}-register destination group",
                        shared.register_count
                    ));
                }
                let rewritten = rewritten_vector_sequence(
                    &sequences[later_slot],
                    &[(later.destination.operand_name, shared.start_register)],
                    shared.start_register,
                    shared.register_count,
                    config,
                )
                .ok_or_else(|| {
                    format!("slot {later_slot} destination rewrite violates its vector layout")
                })?;
                sequences[later_slot] = rewritten;
                edges.push(VectorRegisterDependencyEdge {
                    pattern,
                    earlier_slot,
                    later_slot,
                    start_register: shared.start_register,
                    register_count: shared.register_count,
                    earlier_operands: vec![earlier.destination.operand_name],
                    later_operands: vec![later.destination.operand_name],
                });
            }
        }
        RegisterDependencyPattern::ResultFeedback => {
            let shared = first.destination;
            for pair in slots.windows(2) {
                let earlier_slot = pair[0];
                let later_slot = pair[1];
                let earlier = vector_dependency_operands(&sequences[earlier_slot])
                    .ok_or_else(|| format!("slot {earlier_slot} lost vector metadata"))?;
                let later = vector_dependency_operands(&sequences[later_slot])
                    .ok_or_else(|| format!("slot {later_slot} lost vector metadata"))?;
                if earlier.destination.start_register != shared.start_register
                    || earlier.destination.register_count != shared.register_count
                    || later.destination.register_count != shared.register_count
                {
                    return Err(format!(
                        "slot {later_slot} cannot preserve the first feedback destination group"
                    ));
                }
                let mut candidates = later
                    .sources
                    .iter()
                    .copied()
                    .filter(|source| source.register_count == shared.register_count)
                    .filter_map(|source| {
                        rewritten_vector_sequence(
                            &sequences[later_slot],
                            &[
                                (later.destination.operand_name, shared.start_register),
                                (source.operand_name, shared.start_register),
                            ],
                            shared.start_register,
                            shared.register_count,
                            config,
                        )
                        .map(|rewritten| (source, rewritten))
                    })
                    .collect::<Vec<_>>();
                candidates.shuffle(rng);
                let (source, rewritten) = candidates.into_iter().next().ok_or_else(|| {
                    format!(
                        "slot {later_slot} has no legal source/destination feedback alias at v{}",
                        shared.start_register
                    )
                })?;
                sequences[later_slot] = rewritten;
                edges.push(VectorRegisterDependencyEdge {
                    pattern,
                    earlier_slot,
                    later_slot,
                    start_register: shared.start_register,
                    register_count: shared.register_count,
                    earlier_operands: vec![earlier.destination.operand_name],
                    later_operands: vec![source.operand_name, later.destination.operand_name],
                });
            }
        }
    }
    Ok(edges)
}

fn vector_group_for_operand(
    sequence: &InstructionSequence<RiscvInstruction>,
    operand_name: &'static str,
) -> Option<VectorRegisterGroupOperand> {
    let vtype = sequence_vector_type_immediate(sequence)?;
    vector_register_group_operands(&sequence.instruction, vtype)
        .ok()?
        .into_iter()
        .find(|group| group.operand_name == operand_name)
}

fn verify_vector_register_dependency_plan(
    sequences: &[InstructionSequence<RiscvInstruction>],
    hart_id: u32,
    plan: &VectorRegisterDependencyPlan,
    config: &RandomConfig,
) -> Result<(), DependencyGenerationError> {
    for edge in &plan.edges {
        let end_register = edge.start_register + edge.register_count - 1;
        let failure =
            |message| DependencyGenerationError::VectorRegisterDependencyVerificationFailed {
                hart_id,
                pattern: edge.pattern,
                earlier_slot: edge.earlier_slot,
                later_slot: edge.later_slot,
                start_register: edge.start_register,
                end_register,
                message,
            };
        if edge.start_register == 0 || end_register > 31 || edge.later_slot != edge.earlier_slot + 1
        {
            return Err(failure(
                "edge is not an adjacent non-v0 architectural group".to_string(),
            ));
        }
        for (slot, names) in [
            (edge.earlier_slot, &edge.earlier_operands),
            (edge.later_slot, &edge.later_operands),
        ] {
            for &name in names {
                let group = vector_group_for_operand(&sequences[slot], name)
                    .ok_or_else(|| failure(format!("slot {slot} is missing operand `{name}`")))?;
                if group.start_register != edge.start_register
                    || group.register_count != edge.register_count
                {
                    return Err(failure(format!(
                        "slot {slot} operand `{name}` resolved to v{} with {} registers",
                        group.start_register, group.register_count
                    )));
                }
            }
        }
        for slot in [edge.earlier_slot, edge.later_slot] {
            let vtype = sequence_vector_type_immediate(&sequences[slot])
                .ok_or_else(|| failure(format!("slot {slot} lost structured vtypei")))?;
            if !vector_register_group_layout_is_legal(
                &sequences[slot].instruction,
                vtype,
                &config.vector_execution_config.register_group_relationships,
            )
            .map_err(|error| failure(error.to_string()))?
            {
                return Err(failure(format!(
                    "slot {slot} no longer matches the configured within-instruction relationship domain"
                )));
            }
        }
        if inter_sequence_helpers_write_vector_group(
            &sequences[edge.earlier_slot],
            &sequences[edge.later_slot],
            edge.start_register,
            edge.register_count,
        ) {
            return Err(failure(
                "a staging/post helper overwrites the dependency group between targets".to_string(),
            ));
        }
    }
    Ok(())
}

fn search_vector_dependency_chain<R: rand::Rng>(
    available: &[InstructionSequence<RiscvInstruction>],
    desired_len: usize,
    pattern: RegisterDependencyPattern,
    config: &RandomConfig,
    rng: &mut R,
) -> Option<(
    Vec<usize>,
    Vec<InstructionSequence<RiscvInstruction>>,
    Vec<VectorRegisterDependencyEdge>,
)> {
    fn visit<R: rand::Rng>(
        available: &[InstructionSequence<RiscvInstruction>],
        desired_len: usize,
        pattern: RegisterDependencyPattern,
        config: &RandomConfig,
        selected: &mut Vec<usize>,
        rng: &mut R,
    ) -> Option<(
        Vec<usize>,
        Vec<InstructionSequence<RiscvInstruction>>,
        Vec<VectorRegisterDependencyEdge>,
    )> {
        if selected.len() == desired_len {
            let mut chain = selected
                .iter()
                .map(|&index| available[index].clone())
                .collect::<Vec<_>>();
            let slots = (0..chain.len()).collect::<Vec<_>>();
            let edges =
                apply_vector_dependency_chain(&mut chain, &slots, pattern, config, rng).ok()?;
            return Some((selected.clone(), chain, edges));
        }

        let mut candidates = (0..available.len())
            .filter(|index| !selected.contains(index))
            .collect::<Vec<_>>();
        candidates.shuffle(rng);
        for index in candidates {
            selected.push(index);
            let prefix_is_legal = if selected.len() < 2 {
                true
            } else {
                let mut prefix = selected
                    .iter()
                    .map(|&selected_index| available[selected_index].clone())
                    .collect::<Vec<_>>();
                let slots = (0..prefix.len()).collect::<Vec<_>>();
                apply_vector_dependency_chain(&mut prefix, &slots, pattern, config, rng).is_ok()
            };
            if prefix_is_legal
                && let Some(found) = visit(available, desired_len, pattern, config, selected, rng)
            {
                return Some(found);
            }
            selected.pop();
        }
        None
    }

    visit(
        available,
        desired_len,
        pattern,
        config,
        &mut Vec::new(),
        rng,
    )
}

fn apply_vector_register_dependency_chains<R: rand::Rng>(
    sequences: &mut Vec<InstructionSequence<RiscvInstruction>>,
    config: &RandomConfig,
    hart_id: u32,
    excluded_slots: &HashSet<usize>,
    rng: &mut R,
) -> Result<VectorRegisterDependencyPlan, DependencyGenerationError> {
    let dependency = &config.vector_register_dependency_config;
    if !dependency.is_enabled() {
        return Ok(VectorRegisterDependencyPlan::default());
    }
    validate_vector_dependency_metadata(sequences, hart_id)?;

    let mut candidate = sequences.clone();
    compact_vector_dependency_eligible_sequences(&mut candidate, excluded_slots, rng);
    let (eligible_slot_count, runs) = vector_dependency_eligible_runs(&candidate, excluded_slots);
    let (chain_min, chain_max) = dependency.chain_length_range;
    let requested_by_ratio =
        ((eligible_slot_count as f64) * dependency.chain_ratio).round() as usize;
    let target_slot_count = requested_by_ratio.max(chain_min);
    let mut plan = VectorRegisterDependencyPlan {
        eligible_slot_count,
        target_slot_count,
        ..VectorRegisterDependencyPlan::default()
    };

    for run in runs {
        if plan.covered_slot_count >= target_slot_count {
            break;
        }
        debug_assert!(run.windows(2).all(|pair| pair[1] == pair[0] + 1));
        let run_start = run[0];
        let mut available = run
            .iter()
            .map(|&slot| candidate[slot].clone())
            .collect::<Vec<_>>();
        let mut rewritten_run = Vec::with_capacity(available.len());

        while available.len() >= chain_min && plan.covered_slot_count < target_slot_count {
            let mut lengths = (chain_min..=chain_max.min(available.len())).collect::<Vec<_>>();
            lengths.shuffle(rng);
            let mut patterns = dependency.patterns.clone();
            patterns.shuffle(rng);
            let mut found = None;
            for length in lengths {
                for &pattern in &patterns {
                    if let Some(chain) =
                        search_vector_dependency_chain(&available, length, pattern, config, rng)
                    {
                        found = Some((pattern, chain));
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            let Some((pattern, (selected, chain, local_edges))) = found else {
                break;
            };

            let selected_set = selected.iter().copied().collect::<HashSet<_>>();
            available = available
                .into_iter()
                .enumerate()
                .filter_map(|(index, sequence)| {
                    (!selected_set.contains(&index)).then_some(sequence)
                })
                .collect();
            let chain_start = run_start + rewritten_run.len();
            let slots = (chain_start..chain_start + chain.len()).collect::<Vec<_>>();
            plan.edges.extend(local_edges.into_iter().map(|mut edge| {
                edge.earlier_slot += chain_start;
                edge.later_slot += chain_start;
                edge
            }));
            plan.covered_slot_count += chain.len();
            plan.chains
                .push(VectorRegisterDependencyChain { pattern, slots });
            rewritten_run.extend(chain);
        }
        rewritten_run.extend(available);
        candidate[run_start..run_start + rewritten_run.len()].clone_from_slice(&rewritten_run);
    }

    if plan.covered_slot_count < target_slot_count {
        return Err(
            DependencyGenerationError::VectorRegisterDependencyCoverageUnavailable {
                hart_id,
                eligible_slots: eligible_slot_count,
                target_slots: target_slot_count,
                covered_slots: plan.covered_slot_count,
                excluded_slots: excluded_slots.len(),
            },
        );
    }
    verify_vector_register_dependency_plan(&candidate, hart_id, &plan, config)?;
    *sequences = candidate;

    let raw = plan
        .chains
        .iter()
        .filter(|chain| chain.pattern == RegisterDependencyPattern::Raw)
        .count();
    let war = plan
        .chains
        .iter()
        .filter(|chain| chain.pattern == RegisterDependencyPattern::War)
        .count();
    let waw = plan
        .chains
        .iter()
        .filter(|chain| chain.pattern == RegisterDependencyPattern::Waw)
        .count();
    let feedback = plan
        .chains
        .iter()
        .filter(|chain| chain.pattern == RegisterDependencyPattern::ResultFeedback)
        .count();
    info!(
        "hart {} vector register dependencies: eligible_slots={}, target_slots={}, covered_slots={}, chains={}, edges={}, raw_chains={}, war_chains={}, waw_chains={}, feedback_chains={}",
        hart_id,
        plan.eligible_slot_count,
        plan.target_slot_count,
        plan.covered_slot_count,
        plan.chains.len(),
        plan.edges.len(),
        raw,
        war,
        waw,
        feedback,
    );
    Ok(plan)
}

/// Materialize the configured vector-register dependency strategy in an already generated
/// single-hart logical stream. This uses the same strict planner as normal testcase generation,
/// including typed EEW/EMUL validation and removal of staging writes that would destroy a carried
/// value before the next target. It returns the number of verified dependency edges.
pub fn apply_vector_register_dependencies_with_rng<R: rand::Rng>(
    sequences: &mut Vec<InstructionSequence<RiscvInstruction>>,
    config: &RandomConfig,
    rng: &mut R,
) -> Result<usize, DependencyGenerationError> {
    apply_vector_register_dependency_chains(sequences, config, 0, &HashSet::new(), rng)
        .map(|plan| plan.edges.len())
}

pub fn apply_scalar_register_dependencies_with_rng<R: rand::Rng>(
    sequences: &mut Vec<InstructionSequence<RiscvInstruction>>,
    config: &RandomConfig,
    rng: &mut R,
) -> Result<usize, DependencyGenerationError> {
    apply_register_dependency_chains(sequences, config, 0, &HashSet::new(), rng)
        .map(|plan| plan.edges.len())
}

fn dependency_record(edge: &RegisterDependencyEdge) -> GeneratedRegisterDependencyEdge {
    GeneratedRegisterDependencyEdge {
        pattern: edge.pattern,
        earlier_slot: edge.earlier_slot,
        later_slot: edge.later_slot,
        register_bank: edge.register.bank,
        start_register: edge.register.physical_number,
        register_count: 1,
        earlier_operands: edge
            .earlier_operands
            .iter()
            .map(|name| (*name).to_string())
            .collect(),
        later_operands: edge
            .later_operands
            .iter()
            .map(|name| (*name).to_string())
            .collect(),
    }
}

fn vector_dependency_record(
    edge: &VectorRegisterDependencyEdge,
) -> GeneratedRegisterDependencyEdge {
    GeneratedRegisterDependencyEdge {
        pattern: edge.pattern,
        earlier_slot: edge.earlier_slot,
        later_slot: edge.later_slot,
        register_bank: RegisterBank::Vector,
        start_register: edge.start_register,
        register_count: edge.register_count,
        earlier_operands: edge
            .earlier_operands
            .iter()
            .map(|name| (*name).to_string())
            .collect(),
        later_operands: edge
            .later_operands
            .iter()
            .map(|name| (*name).to_string())
            .collect(),
    }
}

/// Apply all configured scalar and vector dependency strategies to every hart
/// in a complete instruction-crate program. Cross-hart coupled/protocol slots
/// are protected, and all newly formed chains are added to the same protected
/// slot plan before the program is returned to an execution harness.
pub fn apply_multihart_register_dependencies_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    config: &RandomConfig,
    rng: &mut R,
) -> Result<Vec<HartRegisterDependencyPlan>, DependencyGenerationError> {
    let mut candidate = program.clone();
    let mut result = Vec::with_capacity(candidate.harts.len());
    for hart_id in 0..candidate.harts.len() {
        let mut excluded = candidate
            .plan
            .protected_sequence_indices(hart_id)
            .iter()
            .copied()
            .collect::<HashSet<_>>();
        let scalar = apply_register_dependency_chains(
            &mut candidate.harts[hart_id],
            config,
            hart_id as u32,
            &excluded,
            rng,
        )?;
        excluded.extend(
            scalar
                .chains
                .iter()
                .flat_map(|chain| chain.slots.iter().copied()),
        );
        let vector = apply_vector_register_dependency_chains(
            &mut candidate.harts[hart_id],
            config,
            hart_id as u32,
            &excluded,
            rng,
        )?;
        let protected = candidate
            .plan
            .protected_sequence_indices
            .get_mut(hart_id)
            .expect("multihart plan has one protected-slot set per hart");
        protected.extend(
            scalar
                .chains
                .iter()
                .flat_map(|chain| chain.slots.iter().copied()),
        );
        protected.extend(
            vector
                .chains
                .iter()
                .flat_map(|chain| chain.slots.iter().copied()),
        );
        let plan = HartRegisterDependencyPlan {
            hart_id: hart_id as u32,
            scalar_eligible_slot_count: scalar.eligible_slot_count,
            scalar_target_slot_count: scalar.target_slot_count,
            scalar_covered_slot_count: scalar.covered_slot_count,
            scalar_chains: scalar
                .chains
                .iter()
                .map(|chain| GeneratedRegisterDependencyChain {
                    pattern: chain.pattern,
                    slots: chain.slots.clone(),
                })
                .collect(),
            scalar_edges: scalar.edges.iter().map(dependency_record).collect(),
            vector_eligible_slot_count: vector.eligible_slot_count,
            vector_target_slot_count: vector.target_slot_count,
            vector_covered_slot_count: vector.covered_slot_count,
            vector_chains: vector
                .chains
                .iter()
                .map(|chain| GeneratedRegisterDependencyChain {
                    pattern: chain.pattern,
                    slots: chain.slots.clone(),
                })
                .collect(),
            vector_edges: vector.edges.iter().map(vector_dependency_record).collect(),
        };
        result.push(plan);
    }
    candidate.plan.register_dependency_plans = result.clone();
    *program = candidate;
    Ok(result)
}

/// Single-hart counterpart of the complete multi-hart dependency planner.
/// Scalar chains are protected before vector chains are compacted, so one
/// strategy cannot silently move or overwrite the other.
pub fn apply_instruction_stream_register_dependencies_with_rng<R: rand::Rng>(
    sequences: &mut Vec<InstructionSequence<RiscvInstruction>>,
    config: &RandomConfig,
    rng: &mut R,
) -> Result<HartRegisterDependencyPlan, DependencyGenerationError> {
    let original_slot_count = sequences.len();
    let mut program = MultihartInstructionProgram {
        harts: vec![std::mem::take(sequences)],
        plan: MultihartSequencePlan {
            hart_count: 1,
            original_slot_counts: vec![original_slot_count],
            final_slot_counts: vec![original_slot_count],
            shared_base_address_sequence_indices: vec![BTreeSet::new()],
            protected_sequence_indices: vec![BTreeSet::new()],
            generator_loops_are_bounded: true,
            ..MultihartSequencePlan::default()
        },
    };
    let outcome = apply_multihart_register_dependencies_with_rng(&mut program, config, rng);
    *sequences = program.harts.pop().unwrap_or_default();
    let mut plans = outcome?;
    Ok(plans.pop().unwrap_or_default())
}
#[cfg(test)]
fn normalized_instruction_mnemonic(instruction: &RiscvInstruction) -> String {
    instruction
        .to_string()
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
        .replace('.', "")
}

#[cfg(test)]
mod register_dependency_tests {
    use super::*;
    use rand::{SeedableRng as _, rngs::StdRng};
    use riscv_instruction_types::{
        AsmDecodeWithContext, IsaDecodeContext, RegisterDependencyConfig,
    };

    fn sequence(asm: &str) -> InstructionSequence<RiscvInstruction> {
        InstructionSequence::new(
            RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}")),
        )
    }

    fn dependency_config(pattern: RegisterDependencyPattern) -> RandomConfig {
        RandomConfig {
            register_dependency_config: RegisterDependencyConfig {
                patterns: vec![pattern],
                chain_ratio: 1.0,
                chain_length_range: (4, 4),
            },
            ..RandomConfig::default()
        }
    }

    fn mixed_plain_stream() -> Vec<InstructionSequence<RiscvInstruction>> {
        vec![
            sequence("add x1, x2, x3"),
            sequence("addi x4, x5, 7"),
            sequence("sub x6, x7, x8"),
            sequence("mul x9, x10, x11"),
            sequence("xor x12, x13, x14"),
        ]
    }

    #[test]
    fn every_configured_dependency_pattern_is_materialized_and_verified() {
        for (seed, pattern) in [
            (1, RegisterDependencyPattern::Raw),
            (2, RegisterDependencyPattern::War),
            (3, RegisterDependencyPattern::Waw),
            (4, RegisterDependencyPattern::ResultFeedback),
        ] {
            let mut sequences = mixed_plain_stream();
            let before_mnemonics = sequences
                .iter()
                .map(|sequence| normalized_instruction_mnemonic(&sequence.instruction))
                .collect::<Vec<_>>();
            let mut rng = StdRng::seed_from_u64(seed);
            let plan = apply_register_dependency_chains(
                &mut sequences,
                &dependency_config(pattern),
                0,
                &HashSet::new(),
                &mut rng,
            )
            .unwrap_or_else(|error| panic!("apply {pattern:?}: {error}"));

            assert_eq!(plan.eligible_slot_count, 4);
            assert_eq!(plan.target_slot_count, 4);
            assert_eq!(plan.covered_slot_count, 4);
            assert_eq!(plan.chains.len(), 1);
            assert_eq!(plan.chains[0].pattern, pattern);
            assert_eq!(plan.edges.len(), 3);
            assert!(plan.edges.iter().all(|edge| edge.pattern == pattern
                && edge.later_slot == edge.earlier_slot + 1
                && edge.register.physical_number != 0));
            if pattern == RegisterDependencyPattern::ResultFeedback {
                assert!(plan.edges.iter().all(|edge| edge.later_operands.len() == 2));
            }
            verify_register_dependency_plan(&sequences, 0, &plan)
                .expect("recorded dependency plan must describe actual rewritten operands");

            let mut after_mnemonics = sequences
                .iter()
                .map(|sequence| normalized_instruction_mnemonic(&sequence.instruction))
                .collect::<Vec<_>>();
            let mut expected_mnemonics = before_mnemonics;
            after_mnemonics.sort();
            expected_mnemonics.sort();
            assert_eq!(after_mnemonics, expected_mnemonics);
            assert!(sequences.iter().all(|sequence| {
                sequence.pre_instructions.is_empty() && sequence.post_instructions.is_empty()
            }));
        }
    }

    #[test]
    fn dependency_rewrite_is_seed_reproducible() {
        let generate = || {
            let mut sequences = mixed_plain_stream();
            let mut rng = StdRng::seed_from_u64(0x5241_575f_4348_4149);
            let plan = apply_register_dependency_chains(
                &mut sequences,
                &RandomConfig {
                    register_dependency_config: RegisterDependencyConfig {
                        patterns: vec![
                            RegisterDependencyPattern::Raw,
                            RegisterDependencyPattern::War,
                            RegisterDependencyPattern::Waw,
                            RegisterDependencyPattern::ResultFeedback,
                        ],
                        chain_ratio: 1.0,
                        chain_length_range: (2, 4),
                    },
                    ..RandomConfig::default()
                },
                0,
                &HashSet::new(),
                &mut rng,
            )
            .expect("dependency rewrite");
            (sequences, plan)
        };

        assert_eq!(generate(), generate());
    }

    #[test]
    fn dependency_request_errors_when_multicore_protection_leaves_no_chain() {
        let mut sequences = vec![
            sequence("add x1, x2, x3"),
            sequence("sub x4, x5, x6"),
            sequence("or x7, x8, x9"),
        ];
        let excluded = HashSet::from([1usize]);
        let mut rng = StdRng::seed_from_u64(9);
        let error = apply_register_dependency_chains(
            &mut sequences,
            &RandomConfig {
                register_dependency_config: RegisterDependencyConfig {
                    patterns: vec![RegisterDependencyPattern::Raw],
                    chain_ratio: 1.0,
                    chain_length_range: (2, 2),
                },
                ..RandomConfig::default()
            },
            1,
            &excluded,
            &mut rng,
        )
        .expect_err("protected middle slot must split the two remaining candidates");

        assert!(matches!(
            error,
            DependencyGenerationError::RegisterDependencyCoverageUnavailable {
                hart_id: 1,
                eligible_slots: 2,
                maximum_chainable_slots: 0,
                excluded_multicore_slots: 1,
                ..
            }
        ));
    }

    #[test]
    fn dependency_request_never_falls_back_to_unreviewed_instructions_or_x0() {
        let config = RandomConfig {
            register_operand_config: riscv_instruction_types::RegisterOperandConfig {
                integer_register_number_range: (0, 0),
                ..riscv_instruction_types::RegisterOperandConfig::default()
            },
            register_dependency_config: RegisterDependencyConfig {
                patterns: vec![RegisterDependencyPattern::ResultFeedback],
                chain_ratio: 1.0,
                chain_length_range: (2, 2),
            },
            ..RandomConfig::default()
        };
        let mut rng = StdRng::seed_from_u64(10);
        let mut eligible = vec![sequence("add x1, x2, x3"), sequence("sub x4, x5, x6")];
        let error =
            apply_register_dependency_chains(&mut eligible, &config, 0, &HashSet::new(), &mut rng)
                .expect_err("x0 is not a writable dependency register");
        assert!(matches!(
            error,
            DependencyGenerationError::RegisterDependencyRegisterUnavailable {
                register_min: 0,
                register_max: 0,
                ..
            }
        ));

        let mut unreviewed = vec![sequence("addi x1, x2, 1"), sequence("div x3, x4, x5")];
        let error = apply_register_dependency_chains(
            &mut unreviewed,
            &dependency_config(RegisterDependencyPattern::Raw),
            0,
            &HashSet::new(),
            &mut rng,
        )
        .expect_err("unreviewed operations must not be rewritten");
        assert!(matches!(
            error,
            DependencyGenerationError::RegisterDependencyCoverageUnavailable {
                eligible_slots: 0,
                maximum_chainable_slots: 0,
                ..
            }
        ));
    }
}

#[cfg(test)]
mod vector_register_dependency_tests {
    use super::*;
    use rand::{SeedableRng as _, rngs::StdRng};
    use riscv_instruction_types::{
        AsmDecodeWithContext, IsaDecodeContext, RegisterDependencyConfig, VectorExecutionConfig,
        VectorIndexPattern, VectorLmul, VectorMaskPattern, VectorOperandValuePattern,
        VectorRegisterGroupRelationship, VectorStartStrategy, VectorStridePattern,
        build_instruction_sequence,
    };

    fn vector_generation_config() -> RandomConfig {
        let mut config = RandomConfig {
            register_operand_config: riscv_instruction_types::RegisterOperandConfig {
                integer_register_number_range: (8, 31),
                record_only_integer_register_number_range: (7, 7),
                floating_point_register_number_range: (1, 31),
                vector_register_number_range: (1, 31),
            },
            vector_execution_config: VectorExecutionConfig {
                state_enabled: true,
                vlen_bits: 128,
                elen_bits: 64,
                sew_bits: vec![32],
                floating_sew_bits: Vec::new(),
                lmul_values: vec![VectorLmul::M2],
                active_element_count_range: (4, 4),
                vstart_strategies: vec![VectorStartStrategy::Zero],
                vxrm_values: vec![0],
                vxsat_values: vec![false],
                append_vxsat_readback: false,
                index_patterns: vec![VectorIndexPattern::SingleElementZero],
                stride_patterns: vec![VectorStridePattern::SingleElementZero],
                tail_agnostic_probability: 0.0,
                mask_agnostic_probability: 0.0,
                masked_operation_probability: 0.0,
                mask_patterns: vec![VectorMaskPattern::AllActive],
                register_group_relationships: vec![VectorRegisterGroupRelationship::Disjoint],
                operand_value_patterns: vec![VectorOperandValuePattern::LaneIndex],
                operand_scratch_memory_address_range: Some((0x3000, 0x300f)),
            },
            ..RandomConfig::default()
        };
        config.csr_execution_config.vector_state_enabled = true;
        config
    }

    fn vector_sequence(seed: u64) -> InstructionSequence<RiscvInstruction> {
        let instruction =
            RiscvInstruction::decode_asm_with_context("vadd.vv v1, v2, v3", IsaDecodeContext::RV64)
                .expect("decode vadd.vv");
        build_instruction_sequence(
            instruction,
            &mut StdRng::seed_from_u64(seed),
            &vector_generation_config(),
        )
        .expect("build vector dependency candidate")
    }

    fn vector_dependency_config(pattern: RegisterDependencyPattern) -> RandomConfig {
        let mut config = vector_generation_config();
        config.vector_execution_config.register_group_relationships = vec![
            VectorRegisterGroupRelationship::Disjoint,
            VectorRegisterGroupRelationship::SourcesAlias,
            VectorRegisterGroupRelationship::SourcesOverlap,
            VectorRegisterGroupRelationship::AllOperandsAlias,
            VectorRegisterGroupRelationship::DestinationAliasesSource,
            VectorRegisterGroupRelationship::DestinationOverlapsLowSource,
            VectorRegisterGroupRelationship::DestinationOverlapsHighSource,
            VectorRegisterGroupRelationship::DestinationIsV0,
        ];
        config.vector_register_dependency_config = RegisterDependencyConfig {
            patterns: vec![pattern],
            chain_ratio: 1.0,
            chain_length_range: (4, 4),
        };
        config
    }

    fn vector_stream() -> Vec<InstructionSequence<RiscvInstruction>> {
        (0..4)
            .map(|index| vector_sequence(0x5644_4550_0000_0000 + index))
            .collect()
    }

    #[test]
    fn every_vector_dependency_pattern_is_materialized_without_staging_overwrite() {
        for (seed, pattern) in [
            (11, RegisterDependencyPattern::Raw),
            (12, RegisterDependencyPattern::War),
            (13, RegisterDependencyPattern::Waw),
            (14, RegisterDependencyPattern::ResultFeedback),
        ] {
            let mut sequences = vector_stream();
            let config = vector_dependency_config(pattern);
            let plan = apply_vector_register_dependency_chains(
                &mut sequences,
                &config,
                0,
                &HashSet::new(),
                &mut StdRng::seed_from_u64(seed),
            )
            .unwrap_or_else(|error| panic!("apply vector {pattern:?}: {error}"));

            assert_eq!(plan.eligible_slot_count, 4);
            assert_eq!(plan.target_slot_count, 4);
            assert_eq!(plan.covered_slot_count, 4);
            assert_eq!(plan.chains.len(), 1);
            assert_eq!(plan.chains[0].pattern, pattern);
            assert_eq!(plan.edges.len(), 3);
            assert!(plan.edges.iter().all(|edge| {
                edge.pattern == pattern
                    && edge.later_slot == edge.earlier_slot + 1
                    && edge.start_register != 0
                    && edge.register_count == 2
                    && !inter_sequence_helpers_write_vector_group(
                        &sequences[edge.earlier_slot],
                        &sequences[edge.later_slot],
                        edge.start_register,
                        edge.register_count,
                    )
            }));
            if pattern == RegisterDependencyPattern::ResultFeedback {
                assert!(plan.edges.iter().all(|edge| edge.later_operands.len() == 2));
            }
            verify_vector_register_dependency_plan(&sequences, 0, &plan, &config)
                .expect("recorded vector dependency plan must match typed operands");
            assert!(sequences.iter().all(|sequence| {
                normalized_instruction_mnemonic(&sequence.instruction) == "vaddvv"
            }));
        }
    }

    #[test]
    fn vector_dependency_generation_is_seed_reproducible() {
        let generate = || {
            let mut sequences = vector_stream();
            let config = vector_dependency_config(RegisterDependencyPattern::Raw);
            let plan = apply_vector_register_dependency_chains(
                &mut sequences,
                &config,
                0,
                &HashSet::new(),
                &mut StdRng::seed_from_u64(0x5645_4352_4157_0001),
            )
            .expect("vector RAW chain");
            (sequences, plan)
        };
        assert_eq!(generate(), generate());
    }

    #[test]
    fn vector_feedback_never_substitutes_for_a_disjoint_only_relationship_domain() {
        let mut sequences = vector_stream();
        let original = sequences.clone();
        let mut config = vector_dependency_config(RegisterDependencyPattern::ResultFeedback);
        config.vector_execution_config.register_group_relationships =
            vec![VectorRegisterGroupRelationship::Disjoint];
        let error = apply_vector_register_dependency_chains(
            &mut sequences,
            &config,
            1,
            &HashSet::new(),
            &mut StdRng::seed_from_u64(15),
        )
        .expect_err("feedback requires a legal destination/source alias");
        assert!(matches!(
            error,
            DependencyGenerationError::VectorRegisterDependencyCoverageUnavailable {
                hart_id: 1,
                eligible_slots: 4,
                covered_slots: 0,
                ..
            }
        ));
        assert_eq!(
            sequences, original,
            "failed planning must commit no rewrite"
        );
    }

    #[test]
    fn vector_dependency_request_rejects_targets_without_structured_vtype_metadata() {
        let raw_target = InstructionSequence::new(
            RiscvInstruction::decode_asm_with_context("vadd.vv v2, v4, v6", IsaDecodeContext::RV64)
                .expect("decode raw vector target"),
        );
        let mut sequences = vec![raw_target.clone(), raw_target];
        let error = apply_vector_register_dependency_chains(
            &mut sequences,
            &vector_dependency_config(RegisterDependencyPattern::Raw),
            0,
            &HashSet::new(),
            &mut StdRng::seed_from_u64(16),
        )
        .expect_err("dependency generation cannot infer an absent vtype contract");
        assert!(matches!(
            error,
            DependencyGenerationError::VectorRegisterDependencyMetadataMissing {
                hart_id: 0,
                slot: 0,
                ..
            }
        ));
    }

    #[test]
    fn complete_dependency_planners_leave_streams_unchanged_on_failure() {
        let raw_target = || {
            InstructionSequence::new(
                RiscvInstruction::decode_asm_with_context(
                    "vadd.vv v2, v4, v6",
                    IsaDecodeContext::RV64,
                )
                .expect("decode raw vector target"),
            )
        };
        let config = vector_dependency_config(RegisterDependencyPattern::Raw);

        let mut single_hart = vec![raw_target(), raw_target()];
        let original_single_hart = single_hart.clone();
        apply_instruction_stream_register_dependencies_with_rng(
            &mut single_hart,
            &config,
            &mut StdRng::seed_from_u64(17),
        )
        .expect_err("missing vector metadata must reject the complete single-hart plan");
        assert_eq!(
            single_hart, original_single_hart,
            "a rejected single-hart plan must restore the caller's complete stream"
        );

        let mut multihart = MultihartInstructionProgram {
            harts: vec![vector_stream(), vec![raw_target(), raw_target()]],
            plan: MultihartSequencePlan {
                hart_count: 2,
                original_slot_counts: vec![4, 2],
                final_slot_counts: vec![4, 2],
                shared_base_address_sequence_indices: vec![BTreeSet::new(), BTreeSet::new()],
                protected_sequence_indices: vec![BTreeSet::new(), BTreeSet::new()],
                generator_loops_are_bounded: true,
                ..MultihartSequencePlan::default()
            },
        };
        let original_multihart = multihart.clone();
        apply_multihart_register_dependencies_with_rng(
            &mut multihart,
            &config,
            &mut StdRng::seed_from_u64(18),
        )
        .expect_err("hart 1 must reject the complete multi-hart plan");
        assert_eq!(
            multihart, original_multihart,
            "a later-hart failure must not commit earlier-hart rewrites or plan metadata"
        );
    }

    #[test]
    fn scalar_and_vector_dependency_planners_preserve_each_others_chains() {
        let scalar = |asm: &str| {
            InstructionSequence::new(
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}")),
            )
        };
        let mut hart0 = vec![
            vector_sequence(21),
            scalar("add x1, x2, x3"),
            vector_sequence(22),
            scalar("sub x4, x5, x6"),
            vector_sequence(23),
            scalar("xor x7, x8, x9"),
            vector_sequence(24),
            scalar("or x10, x11, x12"),
        ];
        let mut config = vector_dependency_config(RegisterDependencyPattern::Raw);
        config.register_dependency_config = RegisterDependencyConfig {
            patterns: vec![RegisterDependencyPattern::Raw],
            chain_ratio: 1.0,
            chain_length_range: (4, 4),
        };
        let mut rng = StdRng::seed_from_u64(25);
        let plan =
            apply_instruction_stream_register_dependencies_with_rng(&mut hart0, &config, &mut rng)
                .expect("complete scalar/vector dependency plan");

        assert_eq!(plan.scalar_covered_slot_count, 4);
        assert_eq!(plan.vector_covered_slot_count, 4);
        let scalar_slots = plan
            .scalar_chains
            .iter()
            .flat_map(|chain| chain.slots.iter().copied())
            .collect::<HashSet<_>>();
        let vector_slots = plan
            .vector_chains
            .iter()
            .flat_map(|chain| chain.slots.iter().copied())
            .collect::<HashSet<_>>();
        assert!(scalar_slots.is_disjoint(&vector_slots));
    }
}
