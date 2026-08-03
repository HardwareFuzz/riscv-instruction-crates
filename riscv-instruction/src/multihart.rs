//! Provider-neutral generation of related multi-hart instruction streams.
//!
//! This module owns architectural choices: typed target generation, shared
//! address topology, hart-local operand correlation, and block scheduling.
//! A fuzzing harness remains responsible for mapping the declared objects,
//! installing traps, assembling an ELF, running a simulator/DUT, and deciding
//! whether every hart reached its final marker.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use rand::seq::SliceRandom as _;
use riscv_instruction_types::{
    AsmDecodeWithContext, InstructionSequence, InstructionSequenceHints, InstructionSequenceItem,
    IntegerRegister, IsaDecodeContext, LoadImmediatePurpose, MultihartAddressTopology,
    MultihartCoupledSlot, MultihartInstructionProgram, MultihartInteractionKind,
    MultihartSequenceConfig, MultihartSequencePlan, PseudoInstruction, RandomConfig,
    RandomGenerationError, RegisterBank, RegisterNumbering, RuntimeMemoryAccess,
    RuntimeMemoryOperand, RuntimeOperandAccess, RuntimeOperandUsage, RuntimeRegister,
    RuntimeRegisterAssignment, RuntimeRegisterOperand, ValidatedValue, XLen, XLenImmediate,
};

use crate::RiscvInstruction;
use crate::sequence_generator::{
    ExtensionSequenceSource, GenerationPlan, generate_sequences_with_rng_filtered,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PhysicalRegisterKey {
    bank: RegisterBank,
    physical_number: u8,
}

impl PhysicalRegisterKey {
    const fn assignment(self) -> RuntimeRegisterAssignment {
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

#[derive(Debug, Clone)]
struct SelectedPair<T> {
    hart0_original_slot: usize,
    hart1_original_slot: usize,
    hart0_sequence: InstructionSequence<T>,
    hart1_sequence: InstructionSequence<T>,
    kind: MultihartInteractionKind,
    topology: Option<MultihartAddressTopology>,
    registers_correlated: bool,
    memory_related: bool,
}

/// Build the architecture-level two-hart rendezvous inserted between shared
/// initialization and random target execution.
///
/// Both polling loops are finite.  If one hart is absent or fails to publish,
/// the other hart falls through after `poll_budget` iterations; the outer
/// harness can then classify missing per-hart markers instead of the generated
/// program manufacturing an intentional infinite loop.
pub fn build_bounded_multihart_initialization_boundary(
    random_config: &RandomConfig,
    poll_budget: u32,
    label_nonce: u64,
) -> Result<Vec<Vec<InstructionSequence<RiscvInstruction>>>, RandomGenerationError> {
    random_config.validate()?;
    if poll_budget == 0 {
        return Err(RandomGenerationError::new(
            "multihart initialization boundary",
            "poll_budget must be nonzero",
        ));
    }
    let address_register = (random_config
        .memory_access_config
        .memory_base_register_number_range
        .0
        ..=random_config
            .memory_access_config
            .memory_base_register_number_range
            .1)
        .find(|register| *register != 0)
        .ok_or_else(|| {
            RandomGenerationError::new(
                "multihart initialization boundary",
                "no nonzero memory-base register is configured",
            )
        })?;
    let helper_registers = (random_config
        .register_operand_config
        .integer_register_number_range
        .0
        ..=random_config
            .register_operand_config
            .integer_register_number_range
            .1)
        .filter(|register| {
            *register >= 5
                && *register != address_register
                && random_config.integer_register_is_comparable(*register)
        })
        .take(3)
        .collect::<Vec<_>>();
    if helper_registers.len() < 3 {
        return Err(RandomGenerationError::new(
            "multihart initialization boundary",
            format!(
                "requires three comparable integer helpers distinct from x{address_register}, found {}",
                helper_registers.len()
            ),
        ));
    }
    let loaded = helper_registers[0];
    let published = helper_registers[1];
    let counter = helper_registers[2];
    let context = match random_config.isa_profile.xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let immediate = |value: i64| match random_config.isa_profile.xlen {
        XLen::X32 => XLenImmediate::X32(value as i32),
        XLen::X64 => XLenImmediate::X64(value),
    };
    let register = |number: u8| {
        IntegerRegister::new(number).map_err(|error| {
            RandomGenerationError::new(
                "multihart initialization boundary",
                format!("invalid helper x{number}: {error}"),
            )
        })
    };
    let decode = |assembly: &str| {
        RiscvInstruction::decode_asm_with_context(assembly, context).map_err(|error| {
            RandomGenerationError::new(
                "multihart initialization boundary",
                format!("cannot decode helper `{assembly}`: {error}"),
            )
        })
    };
    let pseudo = |instruction| RiscvInstruction::Pseudo(instruction);
    let labels = BoundaryLabels::new(label_nonce);

    let marker = |hart_id| -> Result<RiscvInstruction, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::LoadImmediate {
            rd: register(0)?,
            immediate: immediate(0),
            purpose: LoadImmediatePurpose::MultihartInitializationBoundary {
                hart_id,
                hart_count: 2,
            },
        }))
    };
    let li = |rd: u8, value: i64| -> Result<RiscvInstruction, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::LoadImmediate {
            rd: register(rd)?,
            immediate: immediate(value),
            purpose: LoadImmediatePurpose::Generic,
        }))
    };
    let lla = |rd: u8, label: &str| -> Result<RiscvInstruction, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::LoadLabelAddress {
            rd: register(rd)?,
            label: label.to_string(),
        }))
    };
    let label = |name: &str| {
        pseudo(PseudoInstruction::Label {
            name: name.to_string(),
        })
    };
    let bnez = |rs: u8, target: &str| -> Result<RiscvInstruction, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::BranchNotZero {
            rs: register(rs)?,
            label: target.to_string(),
        }))
    };

    let hart0 = vec![
        marker(0)?,
        li(counter, i64::from(poll_budget))?,
        label(&labels.wait_ready_h0),
        lla(address_register, &labels.ready_object)?,
        decode(&format!("lw x{loaded}, 0(x{address_register})"))?,
        bnez(loaded, &labels.publish_release_h0)?,
        decode(&format!("addi x{counter}, x{counter}, -1"))?,
        bnez(counter, &labels.wait_ready_h0)?,
        label(&labels.publish_release_h0),
        decode("fence rw, rw")?,
        lla(address_register, &labels.release_object)?,
        li(published, 1)?,
        decode(&format!("sw x{published}, 0(x{address_register})"))?,
        decode("fence rw, rw")?,
    ];
    let hart1 = vec![
        marker(1)?,
        li(published, 1)?,
        lla(address_register, &labels.ready_object)?,
        decode(&format!("sw x{published}, 0(x{address_register})"))?,
        decode("fence rw, rw")?,
        li(counter, i64::from(poll_budget))?,
        label(&labels.wait_release_h1),
        lla(address_register, &labels.release_object)?,
        decode(&format!("lw x{loaded}, 0(x{address_register})"))?,
        bnez(loaded, &labels.released_h1)?,
        decode(&format!("addi x{counter}, x{counter}, -1"))?,
        bnez(counter, &labels.wait_release_h1)?,
        label(&labels.released_h1),
        decode("fence rw, rw")?,
    ];
    Ok(vec![
        hart0.into_iter().map(InstructionSequence::new).collect(),
        hart1.into_iter().map(InstructionSequence::new).collect(),
    ])
}

struct BoundaryLabels {
    ready_object: String,
    release_object: String,
    wait_ready_h0: String,
    publish_release_h0: String,
    wait_release_h1: String,
    released_h1: String,
}

impl BoundaryLabels {
    fn new(nonce: u64) -> Self {
        let prefix = format!(".Lriscv_multihart_{nonce:016x}");
        Self {
            // These two provider-neutral ABI symbols are declared by the
            // testcase data template.  Only local code labels need a nonce.
            ready_object: ".Lriscv_fuzz_init_ready".to_string(),
            release_object: ".Lriscv_fuzz_init_release".to_string(),
            wait_ready_h0: format!("{prefix}_wait_ready_h0"),
            publish_release_h0: format!("{prefix}_publish_release_h0"),
            wait_release_h1: format!("{prefix}_wait_release_h1"),
            released_h1: format!("{prefix}_released_h1"),
        }
    }
}

/// Generate two complete streams from the same exact extension plan and then
/// apply the configured multi-hart relationships.  No extension is inserted,
/// no target is dropped, and a requested relationship that cannot be realized
/// is reported by the returned plan rather than replaced by a different
/// opcode.  Configuration-domain errors fail before instruction sampling.
pub fn generate_multihart_sequences_with_rng_filtered<E, R, F>(
    rng: &mut R,
    generation_plan: &GenerationPlan<E>,
    random_config: &RandomConfig,
    multihart_config: &MultihartSequenceConfig,
    candidate_filter: &F,
) -> Result<MultihartInstructionProgram<E::Instruction>, RandomGenerationError>
where
    E: ExtensionSequenceSource,
    E::Instruction:
        Clone + RuntimeOperandAccess + InstructionSequenceHints + InstructionSequenceItem,
    R: rand::Rng,
    F: Fn(&str) -> bool,
{
    multihart_config.validate()?;
    let hart0 = generate_sequences_with_rng_filtered(
        rng,
        generation_plan,
        random_config,
        candidate_filter,
    )?;
    let hart1 = generate_sequences_with_rng_filtered(
        rng,
        generation_plan,
        random_config,
        candidate_filter,
    )?;
    build_multihart_instruction_program_with_rng(hart0, hart1, random_config, multihart_config, rng)
}

/// Relate and schedule two already generated typed streams.  This entrypoint
/// is useful when a caller must perform implementation capability filtering
/// immediately after target generation, before any cross-hart rewrite.
pub fn build_multihart_instruction_program_with_rng<T, R>(
    hart0: Vec<InstructionSequence<T>>,
    hart1: Vec<InstructionSequence<T>>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    rng: &mut R,
) -> Result<MultihartInstructionProgram<T>, RandomGenerationError>
where
    T: Clone + RuntimeOperandAccess + InstructionSequenceHints + InstructionSequenceItem,
    R: rand::Rng,
{
    random_config.validate()?;
    config.validate()?;

    let original_slot_counts = vec![hart0.len(), hart1.len()];
    let eligible_memory_hart0 = hart0
        .iter()
        .filter(|sequence| !sequence.instruction.memory_operands().is_empty())
        .count();
    let eligible_memory_hart1 = hart1
        .iter()
        .filter(|sequence| !sequence.instruction.memory_operands().is_empty())
        .count();
    let target_interaction_count = ratio_count(
        eligible_memory_hart0.min(eligible_memory_hart1),
        config.interaction_slot_ratio,
    );
    let target_correlated_count = ratio_count(
        hart0.len().min(hart1.len()),
        config.correlated_register_slot_ratio,
    );

    let mut used_hart0 = HashSet::new();
    let mut used_hart1 = HashSet::new();
    let mut pairs = select_memory_pairs(
        &hart0,
        &hart1,
        target_interaction_count,
        random_config,
        config,
        &mut used_hart0,
        &mut used_hart1,
        rng,
    )?;
    pairs.extend(select_correlated_register_pairs(
        &hart0,
        &hart1,
        target_correlated_count,
        config,
        &mut used_hart0,
        &mut used_hart1,
        rng,
    ));

    let scheduled = schedule_blocks(
        hart0,
        hart1,
        pairs,
        config.independent_block_len_range,
        config.interaction_block_len_range,
        rng,
    );

    let mut plan = MultihartSequencePlan {
        hart_count: 2,
        original_slot_counts,
        final_slot_counts: vec![scheduled.hart0.len(), scheduled.hart1.len()],
        target_interaction_count,
        realized_shared_memory_count: 0,
        realized_false_sharing_count: 0,
        realized_disjoint_control_count: 0,
        realized_correlated_register_count: 0,
        coupled_slots: scheduled.coupled_slots,
        cross_hart_lr_sc_protocols: Vec::new(),
        shared_base_address_sequence_indices: vec![BTreeSet::new(), BTreeSet::new()],
        protected_sequence_indices: vec![BTreeSet::new(), BTreeSet::new()],
        generator_loops_are_bounded: true,
    };
    for coupled in &plan.coupled_slots {
        plan.protected_sequence_indices[0].insert(coupled.hart0_slot);
        plan.protected_sequence_indices[1].insert(coupled.hart1_slot);
        if coupled.interaction_kind == MultihartInteractionKind::CorrelatedHartLocalRegisters {
            plan.realized_correlated_register_count += 1;
        }
        match coupled.address_topology {
            Some(MultihartAddressTopology::SameAddress) => {
                plan.realized_shared_memory_count += 1;
                plan.shared_base_address_sequence_indices[0].insert(coupled.hart0_slot);
                plan.shared_base_address_sequence_indices[1].insert(coupled.hart1_slot);
            }
            Some(MultihartAddressTopology::SameCacheLine) => {
                plan.realized_false_sharing_count += 1;
            }
            Some(MultihartAddressTopology::DifferentCacheLine) => {
                plan.realized_disjoint_control_count += 1;
            }
            None => {}
        }
    }

    Ok(MultihartInstructionProgram {
        harts: vec![scheduled.hart0, scheduled.hart1],
        plan,
    })
}

struct ScheduledStreams<T> {
    hart0: Vec<InstructionSequence<T>>,
    hart1: Vec<InstructionSequence<T>>,
    coupled_slots: Vec<MultihartCoupledSlot>,
}

fn ratio_count(total: usize, ratio: f64) -> usize {
    ((total as f64) * ratio).round().clamp(0.0, total as f64) as usize
}

fn select_memory_pairs<T, R>(
    hart0: &[InstructionSequence<T>],
    hart1: &[InstructionSequence<T>],
    target: usize,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    used_hart0: &mut HashSet<usize>,
    used_hart1: &mut HashSet<usize>,
    rng: &mut R,
) -> Result<Vec<SelectedPair<T>>, RandomGenerationError>
where
    T: Clone + RuntimeOperandAccess + InstructionSequenceHints + InstructionSequenceItem,
    R: rand::Rng,
{
    if target == 0 {
        return Ok(Vec::new());
    }
    let mut candidates0 = candidate_slots(hart0, true, config.prefer_focused_sequences, rng);
    let mut candidates1 = candidate_slots(hart1, true, config.prefer_focused_sequences, rng);
    let shared_target = ratio_count(target, config.shared_address_ratio);
    let nonshared_target = target - shared_target;
    let has_shared = config
        .address_topologies
        .contains(&MultihartAddressTopology::SameAddress);
    let nonshared = config
        .address_topologies
        .iter()
        .copied()
        .filter(|topology| *topology != MultihartAddressTopology::SameAddress)
        .collect::<Vec<_>>();
    if shared_target > 0 && !has_shared {
        return Err(RandomGenerationError::new(
            "multihart address topology",
            format!(
                "shared_address_ratio requests {shared_target} same-address pair(s), but SameAddress is absent from address_topologies"
            ),
        ));
    }
    if nonshared_target > 0 && nonshared.is_empty() {
        return Err(RandomGenerationError::new(
            "multihart address topology",
            format!(
                "shared_address_ratio requests {nonshared_target} non-shared pair(s), but no SameCacheLine or DifferentCacheLine topology is configured"
            ),
        ));
    }
    let mut shared_requests = Vec::with_capacity(target);
    shared_requests.extend(std::iter::repeat_n(true, shared_target));
    shared_requests.extend(std::iter::repeat_n(false, nonshared_target));
    shared_requests.shuffle(rng);
    let mut selected = Vec::new();

    for request_shared in shared_requests {
        let mut topology_domain = if request_shared {
            vec![MultihartAddressTopology::SameAddress]
        } else {
            nonshared.clone()
        };
        topology_domain.shuffle(rng);
        let mut realized = None;
        'topology: for topology in topology_domain.iter().copied() {
            for &slot1 in &candidates1 {
                if used_hart1.contains(&slot1) {
                    continue;
                }
                for &slot0 in &candidates0 {
                    if used_hart0.contains(&slot0) {
                        continue;
                    }
                    if let Some((rewritten, registers_correlated)) = attempt_memory_topology(
                        &hart0[slot0],
                        &hart1[slot1],
                        topology,
                        random_config,
                    ) {
                        realized = Some((slot0, slot1, rewritten, registers_correlated, topology));
                        break 'topology;
                    }
                }
            }
        }
        let Some((slot0, slot1, rewritten, registers_correlated, topology)) = realized else {
            return Err(RandomGenerationError::new(
                "multihart address topology",
                format!(
                    "cannot realize any configured {} topology {:?} after selecting {} of {target}; no target was dropped and no unconfigured topology was substituted",
                    if request_shared {
                        "shared"
                    } else {
                        "non-shared"
                    },
                    topology_domain,
                    selected.len(),
                ),
            ));
        };
        used_hart0.insert(slot0);
        used_hart1.insert(slot1);
        candidates0.retain(|slot| *slot != slot0);
        candidates1.retain(|slot| *slot != slot1);
        selected.push(SelectedPair {
            hart0_original_slot: slot0,
            hart1_original_slot: slot1,
            hart0_sequence: hart0[slot0].clone(),
            kind: interaction_kind(&hart0[slot0], &rewritten),
            topology: Some(topology),
            hart1_sequence: rewritten,
            registers_correlated,
            memory_related: true,
        });
    }
    Ok(selected)
}

fn select_correlated_register_pairs<T, R>(
    hart0: &[InstructionSequence<T>],
    hart1: &[InstructionSequence<T>],
    target: usize,
    config: &MultihartSequenceConfig,
    used_hart0: &mut HashSet<usize>,
    used_hart1: &mut HashSet<usize>,
    rng: &mut R,
) -> Vec<SelectedPair<T>>
where
    T: Clone + RuntimeOperandAccess + InstructionSequenceHints + InstructionSequenceItem,
    R: rand::Rng,
{
    let mut selected = Vec::new();
    let candidates0 = candidate_slots(hart0, false, config.prefer_focused_sequences, rng);
    let candidates1 = candidate_slots(hart1, false, config.prefer_focused_sequences, rng);
    'hart1: for slot1 in candidates1 {
        if selected.len() >= target {
            break;
        }
        if used_hart1.contains(&slot1) || !hart1[slot1].instruction.memory_operands().is_empty() {
            continue;
        }
        for &slot0 in &candidates0 {
            if used_hart0.contains(&slot0) || !hart0[slot0].instruction.memory_operands().is_empty()
            {
                continue;
            }
            if let Some(rewritten) = attempt_register_correlation(&hart0[slot0], &hart1[slot1]) {
                used_hart0.insert(slot0);
                used_hart1.insert(slot1);
                selected.push(SelectedPair {
                    hart0_original_slot: slot0,
                    hart1_original_slot: slot1,
                    hart0_sequence: hart0[slot0].clone(),
                    hart1_sequence: rewritten,
                    kind: MultihartInteractionKind::CorrelatedHartLocalRegisters,
                    topology: None,
                    registers_correlated: true,
                    memory_related: false,
                });
                continue 'hart1;
            }
        }
    }
    selected
}

fn candidate_slots<T, R>(
    sequences: &[InstructionSequence<T>],
    require_memory: bool,
    prefer_focused: bool,
    rng: &mut R,
) -> Vec<usize>
where
    T: RuntimeOperandAccess + InstructionSequenceHints + InstructionSequenceItem,
    R: rand::Rng,
{
    let mut focused = Vec::new();
    let mut other = Vec::new();
    for (slot, sequence) in sequences.iter().enumerate() {
        let has_memory = !sequence.instruction.memory_operands().is_empty();
        let has_register = !sequence_registers(sequence).is_empty();
        if (require_memory && !has_memory) || (!require_memory && !has_register) {
            continue;
        }
        let typed_focus = has_memory
            || sequence.instruction.sequence_lr_sc_operation().is_some()
            || sequence
                .instruction
                .sequence_catalog_instruction_name()
                .is_some_and(|name| {
                    name.starts_with("amo") || name.starts_with("wrs.") || name.starts_with("ssamo")
                });
        if prefer_focused && typed_focus {
            focused.push(slot);
        } else {
            other.push(slot);
        }
    }
    focused.shuffle(rng);
    other.shuffle(rng);
    if prefer_focused {
        focused.extend(other);
        focused
    } else {
        focused.extend(other);
        focused.shuffle(rng);
        focused
    }
}

fn schedule_blocks<T, R>(
    hart0: Vec<InstructionSequence<T>>,
    hart1: Vec<InstructionSequence<T>>,
    mut pairs: Vec<SelectedPair<T>>,
    independent_range: (usize, usize),
    interaction_range: (usize, usize),
    rng: &mut R,
) -> ScheduledStreams<T>
where
    T: Clone,
    R: rand::Rng,
{
    pairs.shuffle(rng);
    let paired_hart0 = pairs
        .iter()
        .map(|pair| pair.hart0_original_slot)
        .collect::<HashSet<_>>();
    let paired_hart1 = pairs
        .iter()
        .map(|pair| pair.hart1_original_slot)
        .collect::<HashSet<_>>();
    let mut independent0 = hart0
        .into_iter()
        .enumerate()
        .filter_map(|(slot, sequence)| (!paired_hart0.contains(&slot)).then_some(sequence))
        .collect::<Vec<_>>();
    let mut independent1 = hart1
        .into_iter()
        .enumerate()
        .filter_map(|(slot, sequence)| (!paired_hart1.contains(&slot)).then_some(sequence))
        .collect::<Vec<_>>();
    independent0.shuffle(rng);
    independent1.shuffle(rng);
    let mut independent0 = VecDeque::from(independent0);
    let mut independent1 = VecDeque::from(independent1);
    let mut pairs = VecDeque::from(pairs);
    let mut output0 = Vec::new();
    let mut output1 = Vec::new();
    let mut coupled_slots = Vec::new();
    let mut emit_interaction = !pairs.is_empty() && rng.random::<bool>();

    while !pairs.is_empty() || !independent0.is_empty() || !independent1.is_empty() {
        if emit_interaction && !pairs.is_empty() {
            let length = rng.random_range(interaction_range.0..=interaction_range.1);
            for _ in 0..length {
                let Some(pair) = pairs.pop_front() else {
                    break;
                };
                let hart0_slot = output0.len();
                let hart1_slot = output1.len();
                output0.push(pair.hart0_sequence);
                output1.push(pair.hart1_sequence);
                coupled_slots.push(MultihartCoupledSlot {
                    hart0_slot,
                    hart1_slot,
                    interaction_kind: pair.kind,
                    address_topology: pair.topology,
                    register_numbers_correlated: pair.registers_correlated,
                    memory_addresses_related: pair.memory_related,
                });
            }
        } else {
            let length = rng.random_range(independent_range.0..=independent_range.1);
            for _ in 0..length {
                if let Some(sequence) = independent0.pop_front() {
                    output0.push(sequence);
                }
                if let Some(sequence) = independent1.pop_front() {
                    output1.push(sequence);
                }
                if independent0.is_empty() && independent1.is_empty() {
                    break;
                }
            }
        }
        emit_interaction = !emit_interaction;
        if pairs.is_empty() {
            emit_interaction = false;
        } else if independent0.is_empty() && independent1.is_empty() {
            emit_interaction = true;
        }
    }

    ScheduledStreams {
        hart0: output0,
        hart1: output1,
        coupled_slots,
    }
}

fn interaction_kind<T>(
    hart0: &InstructionSequence<T>,
    hart1: &InstructionSequence<T>,
) -> MultihartInteractionKind
where
    T: InstructionSequenceHints,
{
    let atomic = |sequence: &InstructionSequence<T>| {
        sequence.instruction.sequence_lr_sc_operation().is_some()
            || sequence
                .instruction
                .sequence_catalog_instruction_name()
                .is_some_and(|name| name.starts_with("amo") || name.starts_with("ssamo"))
    };
    match (atomic(hart0), atomic(hart1)) {
        (true, true) => MultihartInteractionKind::AtomicContention,
        (true, false) | (false, true) => MultihartInteractionKind::AtomicWithPlainMemory,
        (false, false) => MultihartInteractionKind::PlainMemory,
    }
}

fn sequence_registers<T>(sequence: &InstructionSequence<T>) -> Vec<PhysicalRegisterKey>
where
    T: RuntimeOperandAccess,
{
    let mut ordered = Vec::new();
    let mut seen = HashSet::new();
    for component in sequence
        .pre_instructions
        .iter()
        .chain(std::iter::once(&sequence.instruction))
        .chain(sequence.post_instructions.iter())
    {
        let mut operands = component.register_operands();
        operands.sort_by_key(register_priority);
        for operand in operands {
            let key = PhysicalRegisterKey::from(operand.register);
            if seen.insert(key) {
                ordered.push(key);
            }
        }
    }
    ordered
}

fn register_priority(operand: &RuntimeRegisterOperand) -> (u8, u8) {
    let role = match operand.usage {
        RuntimeOperandUsage::MemoryBase => 0,
        RuntimeOperandUsage::Source | RuntimeOperandUsage::Destination => 1,
        RuntimeOperandUsage::Aggregate => 2,
        RuntimeOperandUsage::SyntaxOnly => 3,
        RuntimeOperandUsage::MemoryOffset | RuntimeOperandUsage::CsrAddress => 4,
    };
    let usage = match operand.usage {
        RuntimeOperandUsage::MemoryBase => 0,
        RuntimeOperandUsage::Source => 1,
        RuntimeOperandUsage::Destination => 2,
        _ => 3,
    };
    (role, usage)
}

fn register_mapping<T>(
    hart0: &InstructionSequence<T>,
    hart1: &InstructionSequence<T>,
    required: &[(PhysicalRegisterKey, PhysicalRegisterKey)],
) -> HashMap<PhysicalRegisterKey, PhysicalRegisterKey>
where
    T: RuntimeOperandAccess,
{
    let mut mapping = HashMap::new();
    let mut used_targets = HashSet::new();
    for &(source, target) in required {
        if source.bank == target.bank && source != target {
            mapping.insert(source, target);
            used_targets.insert(target);
        }
    }
    let targets = sequence_registers(hart0);
    for source in sequence_registers(hart1) {
        if mapping.contains_key(&source) {
            continue;
        }
        if let Some(target) = targets.iter().copied().find(|target| {
            target.bank == source.bank && !used_targets.contains(target) && *target != source
        }) {
            mapping.insert(source, target);
            used_targets.insert(target);
        }
    }
    mapping
}

fn apply_register_mapping<T>(
    sequence: &mut InstructionSequence<T>,
    mapping: &HashMap<PhysicalRegisterKey, PhysicalRegisterKey>,
) -> bool
where
    T: RuntimeOperandAccess,
{
    let mut changed = false;
    for component in sequence
        .pre_instructions
        .iter_mut()
        .chain(std::iter::once(&mut sequence.instruction))
        .chain(sequence.post_instructions.iter_mut())
    {
        for operand in component.register_operands() {
            let source = PhysicalRegisterKey::from(operand.register);
            if let Some(target) = mapping.get(&source).copied()
                && source != target
                && let Ok(updated) =
                    component.set_register_operand(operand.name, target.assignment())
            {
                changed |= updated;
            }
        }
    }
    changed
}

fn attempt_register_correlation<T>(
    hart0: &InstructionSequence<T>,
    hart1: &InstructionSequence<T>,
) -> Option<InstructionSequence<T>>
where
    T: Clone + RuntimeOperandAccess,
{
    let mapping = register_mapping(hart0, hart1, &[]);
    if mapping.is_empty() {
        return None;
    }
    let mut candidate = hart1.clone();
    apply_register_mapping(&mut candidate, &mapping).then_some(candidate)
}

fn required_memory_register_pairs<T>(
    hart0: &InstructionSequence<T>,
    hart1: &InstructionSequence<T>,
) -> Vec<(PhysicalRegisterKey, PhysicalRegisterKey)>
where
    T: RuntimeOperandAccess,
{
    hart0
        .instruction
        .memory_operands()
        .into_iter()
        .zip(hart1.instruction.memory_operands())
        .filter_map(|(left, right)| {
            Some((
                PhysicalRegisterKey::from(right.base_register?.register),
                PhysicalRegisterKey::from(left.base_register?.register),
            ))
        })
        .collect()
}

fn first_effective_address<T>(sequence: &InstructionSequence<T>) -> Option<(u64, u16, i64)>
where
    T: RuntimeOperandAccess + InstructionSequenceItem,
{
    let operand = sequence.instruction.memory_operands().into_iter().next()?;
    let width = match operand.access {
        RuntimeMemoryAccess::Fixed { bytes } => bytes,
        RuntimeMemoryAccess::Prefetch => 1,
        RuntimeMemoryAccess::Vector | RuntimeMemoryAccess::CacheBlock => return None,
    };
    let offset = operand.offset_value.unwrap_or(0);
    let base = resolve_base_immediate(sequence, &operand)?;
    let effective = operand.effective_address_from_base_value(base)?;
    Some((effective, width, offset))
}

fn resolve_base_immediate<T>(
    sequence: &InstructionSequence<T>,
    operand: &RuntimeMemoryOperand,
) -> Option<u64>
where
    T: RuntimeOperandAccess + InstructionSequenceItem,
{
    if operand.fixed_base.is_some() {
        return None;
    }
    let register = PhysicalRegisterKey::from(operand.base_register.as_ref()?.register);
    sequence
        .pre_instructions
        .iter()
        .chain(sequence.post_instructions.iter())
        .find_map(|component| {
            let pseudo = component.as_pseudo_instruction()?;
            match pseudo {
                PseudoInstruction::LoadImmediate {
                    rd,
                    immediate,
                    purpose: LoadImmediatePurpose::BaseAddress,
                } if register.bank == RegisterBank::Integer
                    && rd.get() == register.physical_number =>
                {
                    Some(immediate.as_i64() as u64)
                }
                _ => None,
            }
        })
}

fn set_base_immediate<T>(
    sequence: &mut InstructionSequence<T>,
    register: PhysicalRegisterKey,
    value: u64,
) -> bool
where
    T: InstructionSequenceItem,
{
    let mut changed = false;
    for component in sequence
        .pre_instructions
        .iter_mut()
        .chain(sequence.post_instructions.iter_mut())
    {
        let Some(PseudoInstruction::LoadImmediate {
            rd,
            immediate,
            purpose: LoadImmediatePurpose::BaseAddress,
        }) = component.as_pseudo_instruction_mut()
        else {
            continue;
        };
        if register.bank != RegisterBank::Integer || rd.get() != register.physical_number {
            continue;
        }
        let next = match immediate {
            XLenImmediate::X32(_) => XLenImmediate::X32(value as u32 as i32),
            XLenImmediate::X64(_) => XLenImmediate::X64(value as i64),
        };
        if *immediate != next {
            *immediate = next;
            changed = true;
        }
    }
    changed
}

fn target_effective_address(
    source_effective: u64,
    source_width: u16,
    target_width: u16,
    topology: MultihartAddressTopology,
    range: (u64, u64),
) -> Option<u64> {
    let source_end = source_effective.checked_add(u64::from(source_width).saturating_sub(1))?;
    match topology {
        MultihartAddressTopology::SameAddress => Some(source_effective),
        MultihartAddressTopology::SameCacheLine => {
            let line = source_effective & !63;
            let target_width = u64::from(target_width);
            let mut candidates = [line, line + 16, line + 32, line + 48].into_iter();
            candidates.find(|candidate| {
                let Some(end) = candidate.checked_add(target_width.saturating_sub(1)) else {
                    return false;
                };
                *candidate >= range.0
                    && end <= range.1
                    && (*candidate & !63) == line
                    && (end < source_effective || *candidate > source_end)
            })
        }
        MultihartAddressTopology::DifferentCacheLine => {
            let target_width = u64::from(target_width);
            [
                (source_effective & !63).checked_add(64),
                (source_effective & !63).checked_sub(64),
            ]
            .into_iter()
            .flatten()
            .find(|candidate| {
                candidate
                    .checked_add(target_width.saturating_sub(1))
                    .is_some_and(|end| *candidate >= range.0 && end <= range.1)
            })
        }
    }
}

fn attempt_memory_topology<T>(
    hart0: &InstructionSequence<T>,
    hart1: &InstructionSequence<T>,
    topology: MultihartAddressTopology,
    random_config: &RandomConfig,
) -> Option<(InstructionSequence<T>, bool)>
where
    T: Clone + RuntimeOperandAccess + InstructionSequenceItem,
{
    if hart0.instruction.memory_operands().is_empty()
        || hart1.instruction.memory_operands().is_empty()
    {
        return None;
    }
    let (source_effective, source_width, _) = first_effective_address(hart0)?;
    let (_, target_width, target_offset) = first_effective_address(hart1)?;
    let target_effective = target_effective_address(
        source_effective,
        source_width,
        target_width,
        topology,
        random_config.memory_access_config.memory_base_address_range,
    )?;
    let target_base = if target_offset >= 0 {
        target_effective.checked_sub(target_offset as u64)?
    } else {
        target_effective.checked_add(target_offset.unsigned_abs())?
    };
    let required = required_memory_register_pairs(hart0, hart1);
    if required.is_empty() {
        return None;
    }
    let mapping = register_mapping(hart0, hart1, &required);
    let mut candidate = hart1.clone();
    let registers_correlated = apply_register_mapping(&mut candidate, &mapping);
    let target_register = required[0].1;
    set_base_immediate(&mut candidate, target_register, target_base);
    let (observed, _, _) = first_effective_address(&candidate)?;
    (observed == target_effective).then_some((candidate, registers_correlated))
}

#[cfg(test)]
mod tests {
    use rand::{SeedableRng as _, rngs::StdRng};
    use riscv_instruction_types::{
        AsmDecodeWithContext, IsaDecodeContext, MemoryAccessConfig, MultihartAddressTopology,
        MultihartSequenceConfig, PseudoInstruction, RandomConfig, XLenImmediate,
    };

    use super::*;
    use crate::RiscvInstruction;

    fn memory_sequence(asm: &str, base: u64) -> InstructionSequence<RiscvInstruction> {
        let instruction = RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
            .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
        let base_register = instruction
            .memory_operands()
            .into_iter()
            .next()
            .and_then(|memory| memory.base_register)
            .expect("explicit memory base")
            .register
            .physical_number;
        InstructionSequence {
            pre_instructions: vec![RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                rd: riscv_instruction_types::IntegerRegister::new(base_register).unwrap(),
                immediate: XLenImmediate::X64(base as i64),
                purpose: LoadImmediatePurpose::BaseAddress,
            })],
            instruction,
            post_instructions: Vec::new(),
        }
    }

    fn config(
        topologies: Vec<MultihartAddressTopology>,
    ) -> (RandomConfig, MultihartSequenceConfig) {
        let random = RandomConfig {
            memory_access_config: MemoryAccessConfig {
                memory_base_address_range: (0x8000, 0x8fff),
                memory_offset_immediate_range: (0, 0),
                memory_base_register_number_range: (5, 6),
                address_patterns: Vec::new(),
                cache_block_size_bytes: Some(64),
            },
            ..RandomConfig::default()
        };
        let multihart = MultihartSequenceConfig {
            interaction_slot_ratio: 1.0,
            shared_address_ratio: if topologies == vec![MultihartAddressTopology::SameAddress] {
                1.0
            } else {
                0.0
            },
            independent_block_len_range: (1, 2),
            interaction_block_len_range: (1, 2),
            address_topologies: topologies,
            correlated_register_slot_ratio: 0.0,
            ..MultihartSequenceConfig::default()
        };
        (random, multihart)
    }

    #[test]
    fn same_address_false_sharing_and_disjoint_topologies_are_real_addresses() {
        for topology in MultihartAddressTopology::ALL {
            let (random, multihart) = config(vec![topology]);
            let program = build_multihart_instruction_program_with_rng(
                vec![memory_sequence("sw x8, 0(x5)", 0x8080)],
                vec![memory_sequence("lw x9, 0(x6)", 0x8880)],
                &random,
                &multihart,
                &mut StdRng::seed_from_u64(1),
            )
            .expect("topology must be generated");
            assert_eq!(program.plan.coupled_slots.len(), 1);
            let left = first_effective_address(&program.harts[0][0]).unwrap().0;
            let right = first_effective_address(&program.harts[1][0]).unwrap().0;
            match topology {
                MultihartAddressTopology::SameAddress => assert_eq!(left, right),
                MultihartAddressTopology::SameCacheLine => {
                    assert_ne!(left, right);
                    assert_eq!(left & !63, right & !63);
                }
                MultihartAddressTopology::DifferentCacheLine => {
                    assert_ne!(left & !63, right & !63);
                }
            }
        }
    }

    #[test]
    fn invalid_domains_fail_instead_of_clamping_or_falling_back() {
        let (random, mut multihart) = config(Vec::new());
        multihart.interaction_slot_ratio = 1.0;
        let error = build_multihart_instruction_program_with_rng(
            vec![memory_sequence("sw x8, 0(x5)", 0x8080)],
            vec![memory_sequence("lw x9, 0(x6)", 0x8880)],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(2),
        )
        .expect_err("empty requested topology domain must fail");
        assert!(error.to_string().contains("address_topologies"));
    }

    #[test]
    fn initialization_rendezvous_has_finite_poll_fallthrough_on_both_harts() {
        let random = RandomConfig::default();
        let harts = build_bounded_multihart_initialization_boundary(&random, 17, 9)
            .expect("bounded rendezvous");
        assert_eq!(harts.len(), 2);
        let rendered = harts
            .iter()
            .map(|hart| {
                hart.iter()
                    .map(|sequence| sequence.instruction.to_string())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        assert!(
            rendered
                .iter()
                .all(|hart| hart.iter().any(|line| line == "li x10, 17"))
        );
        assert!(
            rendered[0]
                .iter()
                .all(|line| line != "j .Lriscv_fuzz_init_timeout_h0")
        );
        assert!(
            rendered[1]
                .iter()
                .all(|line| line != "j .Lriscv_fuzz_init_timeout_h1")
        );
        assert!(rendered.iter().all(|hart| {
            hart.iter()
                .any(|line| line.starts_with("bnez x10, .Lriscv_multihart_"))
        }));
    }
}
