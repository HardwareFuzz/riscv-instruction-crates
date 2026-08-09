//! Provider-neutral generation of related multi-hart instruction streams.
//!
//! This module owns architectural choices: typed target generation, shared
//! address topology, hart-local operand correlation, and block scheduling.
//! A fuzzing harness remains responsible for mapping the declared objects,
//! installing traps, assembling an ELF, running a simulator/DUT, and deciding
//! whether every hart reached its final marker.
//!
//! # Configuration layers
//!
//! Multi-hart generation intentionally takes several inputs because they
//! answer different questions:
//!
//! - [`GenerationPlan`] selects the extension buckets and exact instruction
//!   count generated independently for every hart;
//! - [`RandomConfig`] controls each instruction's operands and its local
//!   setup/observation/cleanup capsule;
//! - [`MultihartSequenceConfig`] controls which already-generated targets are
//!   coupled, their physical address topology, polling budgets, optional
//!   protocol families, and schedule perturbation;
//! - [`InstructionStreamGenerationConstraints`] applies harness requirements
//!   such as a stronger memory alignment before address coupling occurs;
//! - [`MultihartIsaCapabilities`] declares helper ISA features available to
//!   high-level protocol adapters. It never changes an original target opcode.
//!
//! # Basic use
//!
//! ```no_run
//! use rand::{SeedableRng, rngs::StdRng};
//! use riscv_instruction::{
//!     GenerationPlan, RV64Extensions,
//!     multihart::generate_multihart_sequences_with_rng_filtered,
//! };
//! use riscv_instruction_types::{MultihartSequenceConfig, RandomConfig};
//!
//! let generation = GenerationPlan::new([(RV64Extensions::I, 8)]);
//! let random = RandomConfig::default();
//! let multihart = MultihartSequenceConfig {
//!     // This example builds independent per-hart streams. Set a positive
//!     // ratio and retain nonempty scenario/topology domains to request real
//!     // cross-hart coupling.
//!     interaction_slot_ratio: 0.0,
//!     ..MultihartSequenceConfig::default()
//! };
//! let mut rng = StdRng::seed_from_u64(0x4841_5254);
//!
//! let program = generate_multihart_sequences_with_rng_filtered(
//!     &mut rng,
//!     4,
//!     &generation,
//!     &random,
//!     &multihart,
//!     &|mnemonic| mnemonic == "addi",
//! )?;
//!
//! assert_eq!(program.harts.len(), 4);
//! # Ok::<(), riscv_instruction_types::RandomGenerationError>(())
//! ```
//!
//! Each hart receives the full count in [`GenerationPlan`]; counts are not
//! divided by `hart_count`. With eight requested targets and four harts, the
//! base program contains eight original targets per hart.
//!
//! # Ratios versus hard domains
//!
//! A ratio is a sampling frequency, while a vector or optional config is a
//! hard legal domain. For example,
//! [`MultihartSequenceConfig::interaction_slot_ratio`] controls how frequently
//! eligible slots are considered, but
//! [`MultihartSequenceConfig::memory_interaction_scenarios`] and
//! [`MultihartSequenceConfig::address_topologies`] decide what a realized pair
//! is allowed to become. A positive ratio with an empty required domain is an
//! error. `AnyMemory` is an explicit broad scenario, never an implicit
//! fallback.
//!
//! Optional family configs are presence-gated. `None` disables that family;
//! `Some(config)` requests it exactly. If the requested pair count, opcode
//! family, platform capability, scratch registers, or memory topology cannot
//! be realized, generation returns [`RandomGenerationError`] without dropping
//! an original target or substituting another family.
//!
//! # Output and harness responsibilities
//!
//! [`MultihartInstructionProgram`] contains typed per-hart streams plus the
//! realized graph, schedule, shared/private memory objects, lifecycle records,
//! protocol metadata, and stable target identifiers. The harness must honor
//! its [`MultihartMemoryLayoutContract`], map shared objects to the same
//! physical bytes, keep private objects disjoint, supply declared platform
//! capabilities, and enforce an outer timeout. Generated polling and retry
//! loops are locally bounded, but an outer timeout is still required to
//! classify a hart that never starts or traps outside a generated continuation.
#![deny(missing_docs)]

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use rand::seq::SliceRandom as _;
use riscv_instruction_schema::{MemoryConcurrencyClass, MemoryOrdering};
use riscv_instruction_types::{
    ActiveSatpLoadExpectation, AsmDecode, AsmDecodeWithContext, AsmEncode,
    CoupledTargetRendezvousRecord, CrossHartActiveSatpProtocolRecord,
    CrossHartActiveTranslationStage, CrossHartCmoProtocolRecord, CrossHartCmoScenario,
    CrossHartFenceProtocolRecord, CrossHartFenceScenario, CrossHartInstructionFetchProtocolRecord,
    CrossHartLrScProtocolRecord, CrossHartLrScScenario, CrossHartNonTemporalHintProtocolRecord,
    CrossHartNonTemporalHintScenario, CrossHartScPolicy, CrossHartShadowStackProtocolRecord,
    CrossHartShadowStackScenario, CrossHartStackFrameProtocolRecord, CrossHartStackFrameScenario,
    CrossHartTableJumpProtocolRecord, CrossHartTranslationExecutionContext,
    CrossHartTranslationFenceProtocolRecord, CrossHartTranslationFenceScenario,
    CrossHartTranslationFenceScope, CrossHartTranslationFenceTarget,
    CrossHartVectorMemoryProtocolRecord, CrossHartVectorMemoryScenario,
    CrossHartZawrsContinuationPolicy, CrossHartZawrsProtocolRecord, CrossHartZawrsReservationState,
    InstructionSequence, InstructionSequenceHints, InstructionSequenceItem,
    InstructionStreamGenerationConstraints, IntegerRegister, IsaDecodeContext,
    LoadImmediatePurpose, LrScReservationSetStrategy, MultihartAddressTopology,
    MultihartAliasRelation, MultihartBackoffStrategy, MultihartCapabilityFamilyCell,
    MultihartCapabilityMatrixPlan, MultihartContinuationPolicy, MultihartCoupledSlot,
    MultihartExpectedExceptionPolicy, MultihartHartPlan, MultihartHotspotGroupRecord,
    MultihartHotspotMemberRecord, MultihartHotspotRendezvousMemberRecord,
    MultihartHotspotRendezvousRecord, MultihartHotspotScenario, MultihartHotspotTopology,
    MultihartInstructionProgram, MultihartInteractionGraph, MultihartInteractionKind,
    MultihartIsaCapabilities, MultihartLaunchOrder, MultihartLifecyclePlan, MultihartLitmusFamily,
    MultihartLitmusPlan, MultihartMemoryAccessClass, MultihartMemoryInteractionScenario,
    MultihartMemoryLayoutContract, MultihartMemoryObject, MultihartMemoryOwnership,
    MultihartPmaDomain, MultihartPropertyFamily, MultihartPropertyPlan,
    MultihartSchedulePerturbationConfig, MultihartSchedulePhase, MultihartSchedulePlan,
    MultihartSchedulePoint, MultihartScheduleShape, MultihartSequenceConfig, MultihartSequencePlan,
    MultihartTargetRole, MultihartTypedTarget, PseudoInstruction, RandomConfig,
    RandomGenerationError, RegisterBank, RegisterNumbering, RuntimeMemoryAccess,
    RuntimeMemoryOperand, RuntimeOperandAccess, RuntimeOperandUsage, RuntimeRegister,
    RuntimeRegisterAssignment, RuntimeRegisterOperand, StableTargetId, StableTraceId,
    StackFrameSequenceOperation, StackFrameSequenceSetup, TranslationFenceIdentifierKind,
    TypedLabelId, ValidatedValue, VectorMemoryAddressingClass, VectorMemoryOperation,
    VectorTypeImmediate, XLen, XLenImmediate,
};

use crate::RiscvInstruction;
use crate::march_util::lookup_instruction_metadata;
use crate::sequence_generator::{
    ExtensionSequenceSource, GenerationPlan, generate_sequences_with_rng_filtered,
};
use crate::typed_factory::{
    InstructionSpecId, TypedOperandMap, TypedOperandValue, build_instruction,
};

fn typed_multihart_target_role(instruction: &RiscvInstruction) -> MultihartTargetRole {
    use crate::march_util::InstructionMetadataLookup as _;

    let Some(metadata) = instruction.instruction_metadata() else {
        return MultihartTargetRole::Instruction;
    };
    if metadata.branches() {
        return MultihartTargetRole::ControlDependencyBranch;
    }
    let Some(concurrency) = metadata.concurrency_semantics() else {
        return MultihartTargetRole::Instruction;
    };
    let ordering = match concurrency
        .fixed_ordering
        .unwrap_or(MemoryOrdering::Relaxed)
    {
        MemoryOrdering::Relaxed => riscv_instruction_types::AtomicMemoryOrdering::Relaxed,
        MemoryOrdering::Acquire => riscv_instruction_types::AtomicMemoryOrdering::Acquire,
        MemoryOrdering::Release => riscv_instruction_types::AtomicMemoryOrdering::Release,
        MemoryOrdering::AcquireRelease => {
            riscv_instruction_types::AtomicMemoryOrdering::AcquireRelease
        }
    };
    let width_bytes = concurrency.access_width_bytes.unwrap_or(0);
    match concurrency.class {
        MemoryConcurrencyClass::PlainLoad | MemoryConcurrencyClass::AcquireLoad => {
            MultihartTargetRole::Reader
        }
        MemoryConcurrencyClass::PlainStore | MemoryConcurrencyClass::ReleaseStore => {
            MultihartTargetRole::Writer
        }
        MemoryConcurrencyClass::AtomicRmw => MultihartTargetRole::AtomicRmw {
            width_bytes,
            ordering,
        },
        MemoryConcurrencyClass::CompareAndSwap => MultihartTargetRole::CompareAndSwap {
            width_bytes,
            ordering,
        },
        MemoryConcurrencyClass::LoadReserved => MultihartTargetRole::LoadReserved {
            width_bytes,
            ordering,
        },
        MemoryConcurrencyClass::StoreConditional => MultihartTargetRole::StoreConditional {
            width_bytes,
            ordering,
        },
        MemoryConcurrencyClass::MemoryFence => MultihartTargetRole::Fence {
            predecessor: riscv_instruction_types::FenceMode::new(3)
                .expect("constant rw fence mode is valid"),
            successor: riscv_instruction_types::FenceMode::new(3)
                .expect("constant rw fence mode is valid"),
        },
        _ => MultihartTargetRole::Instruction,
    }
}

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
    hart_a_id: usize,
    hart_a_original_slot: usize,
    hart_b_id: usize,
    hart_b_original_slot: usize,
    hart_a_sequence: InstructionSequence<T>,
    hart_b_sequence: InstructionSequence<T>,
    kind: MultihartInteractionKind,
    topology: Option<MultihartAddressTopology>,
    memory_scenario: Option<MultihartMemoryInteractionScenario>,
    hart_a_memory_class: Option<MultihartMemoryAccessClass>,
    hart_b_memory_class: Option<MultihartMemoryAccessClass>,
    registers_correlated: bool,
    memory_related: bool,
}

#[derive(Debug, Clone)]
struct SelectedHotspotMember<T> {
    hart_id: usize,
    original_slot: usize,
    sequence: InstructionSequence<T>,
    memory_class: MultihartMemoryAccessClass,
    original_typed_opcode: String,
    effective_address: u64,
    access_width_bytes: u16,
}

#[derive(Debug, Clone)]
struct SelectedHotspotGroup<T> {
    group_index: usize,
    scenario: MultihartHotspotScenario,
    topology: MultihartHotspotTopology,
    effective_address: u64,
    members: Vec<SelectedHotspotMember<T>>,
}

/// Construct the reusable finite lifecycle metadata for a multi-hart capsule.
///
/// This is intentionally a small provider-neutral API: the harness renders
/// the labels and objects, while the instruction crate guarantees that the
/// wait budget is finite, the completion owner is valid, and every hart has a
/// distinct stable phase table entry.
pub fn build_multihart_lifecycle_plan(
    hart_count: u32,
    poll_budget: u32,
    completion_owner_hart: u32,
) -> Result<MultihartLifecyclePlan, RandomGenerationError> {
    MultihartLifecyclePlan::new(hart_count, poll_budget, completion_owner_hart)
        .map_err(|error| RandomGenerationError::new("multihart lifecycle", error.to_string()))
}

/// Build one versioned litmus target domain from typed instruction decoders.
/// The harness receives only the resulting canonical opcodes and is therefore
/// unable to silently substitute a different target when a GNU assembler or
/// Spike capability gap is encountered.
pub fn build_multihart_litmus_plan(
    family: MultihartLitmusFamily,
) -> Result<MultihartLitmusPlan<RiscvInstruction>, RandomGenerationError> {
    let sw_a = "sw x5, 0(x14)";
    let sw_b = "sw x7, 0(x15)";
    let lw_a = "lw x6, 0(x14)";
    let lw_b = "lw x8, 0(x15)";
    let sb_a = "sb x5, 0(x14)";
    let lb_a = "lbu x6, 0(x14)";
    let fence = "fence rw, rw";
    let ordering_variant = match family {
        MultihartLitmusFamily::FenceTso => {
            riscv_instruction_types::MultihartLitmusOrderingVariant::FenceTso
        }
        MultihartLitmusFamily::Lb
        | MultihartLitmusFamily::Corr
        | MultihartLitmusFamily::Corw
        | MultihartLitmusFamily::Cowr
        | MultihartLitmusFamily::Coww
        | MultihartLitmusFamily::MixedSize
        | MultihartLitmusFamily::Dependency
        | MultihartLitmusFamily::Rmw
        | MultihartLitmusFamily::CasContention
        | MultihartLitmusFamily::LrScContention
        | MultihartLitmusFamily::PauseSpin
        | MultihartLitmusFamily::TokenRing
        | MultihartLitmusFamily::FanIn
        | MultihartLitmusFamily::FanOut
        | MultihartLitmusFamily::BoundedBarrier
        | MultihartLitmusFamily::AmoSwapContention
        | MultihartLitmusFamily::AmoLogicalContention
        | MultihartLitmusFamily::SeqlockSnapshot
        | MultihartLitmusFamily::AbaCasContention
        | MultihartLitmusFamily::TicketHandoff
        | MultihartLitmusFamily::MixedSizeAtomicContention
        | MultihartLitmusFamily::AddressDependency
        | MultihartLitmusFamily::ControlDependency
        | MultihartLitmusFamily::LrScMultiWriter
        | MultihartLitmusFamily::TreeReduction
        | MultihartLitmusFamily::StoreForwarding
        | MultihartLitmusFamily::AmoMinMaxContention
        | MultihartLitmusFamily::LrScReservationAlias
        | MultihartLitmusFamily::CasBothFail
        | MultihartLitmusFamily::FenceDomainMatrix
        | MultihartLitmusFamily::AmoOrderingMatrix
        | MultihartLitmusFamily::RfiFrRsw => {
            riscv_instruction_types::MultihartLitmusOrderingVariant::Relaxed
        }
        MultihartLitmusFamily::ReleaseSequence => {
            riscv_instruction_types::MultihartLitmusOrderingVariant::FenceRwRw
        }
        MultihartLitmusFamily::ReleaseSequenceChain => {
            riscv_instruction_types::MultihartLitmusOrderingVariant::FenceRwRw
        }
        MultihartLitmusFamily::ZalasrPublication => {
            riscv_instruction_types::MultihartLitmusOrderingVariant::AcquireRelease
        }
        _ => riscv_instruction_types::MultihartLitmusOrderingVariant::FenceRwRw,
    };
    let (raw, exact_requested_extension_set): (Vec<Vec<&str>>, Vec<&str>) = match family {
        // Message passing uses a data word followed by a publication flag;
        // it is intentionally different from SB/Dekker's symmetric stores.
        MultihartLitmusFamily::Mp => (
            vec![vec![sw_a, fence, sw_b], vec![lw_b, fence, lw_a]],
            vec!["I", "Zicsr"],
        ),
        // Store buffering keeps the classic symmetric store-then-load shape.
        MultihartLitmusFamily::Sb => (
            vec![vec![sw_a, fence, lw_b], vec![sw_b, fence, lw_a]],
            vec!["I", "Zicsr"],
        ),
        // Dekker adds a second observation and ordering point so it cannot
        // silently collapse to the SB stream.
        MultihartLitmusFamily::Dekker => (
            vec![
                vec![sw_a, fence, lw_b, fence, lw_a],
                vec![sw_b, fence, lw_a, fence, lw_b],
            ],
            vec!["I", "Zicsr"],
        ),
        MultihartLitmusFamily::Lb => (vec![vec![lw_a, sw_b], vec![lw_b, sw_a]], vec!["I", "Zicsr"]),
        MultihartLitmusFamily::Iriw => (
            vec![
                vec![sw_a, fence],
                vec![sw_b, fence],
                vec![lw_a, lw_b],
                vec![lw_b, lw_a],
            ],
            vec!["I", "Zicsr"],
        ),
        MultihartLitmusFamily::Wrc => (
            vec![
                vec![sw_a, fence],
                vec![lw_a, fence, sw_b],
                vec![lw_b, fence, lw_a],
            ],
            vec!["I", "Zicsr"],
        ),
        MultihartLitmusFamily::Rwc => (
            vec![
                vec![lw_a, fence, sw_b],
                vec![sw_b, fence, lw_a],
                vec![lw_b, fence, lw_a],
            ],
            vec!["I", "Zicsr"],
        ),
        MultihartLitmusFamily::Corr => {
            (vec![vec![lw_a, lw_a], vec![lw_b, lw_b]], vec!["I", "Zicsr"])
        }
        MultihartLitmusFamily::Corw => {
            (vec![vec![lw_a, sw_a], vec![lw_b, sw_b]], vec!["I", "Zicsr"])
        }
        MultihartLitmusFamily::Cowr => {
            (vec![vec![sw_a, lw_a], vec![sw_b, lw_b]], vec!["I", "Zicsr"])
        }
        MultihartLitmusFamily::Coww => {
            (vec![vec![sw_a, sw_a], vec![sw_b, sw_b]], vec!["I", "Zicsr"])
        }
        MultihartLitmusFamily::MixedSize => {
            (vec![vec![sb_a, lb_a], vec![sb_a, lw_a]], vec!["I", "Zicsr"])
        }
        MultihartLitmusFamily::Dependency => (
            vec![
                vec![lw_a, "add x9, x6, x5", "sw x9, 0(x15)"],
                vec![lw_b, "add x10, x8, x7", "sw x10, 0(x14)"],
            ],
            vec!["I", "Zicsr"],
        ),
        MultihartLitmusFamily::Rmw => (
            vec![
                vec!["amoadd.w x6, x5, (x14)", fence, lw_b],
                vec!["amoadd.w x8, x7, (x15)", fence, lw_a],
            ],
            vec!["I", "Zaamo", "Zicsr"],
        ),
        MultihartLitmusFamily::FenceTso => (
            vec![vec![sw_a, "fence.tso", lw_b], vec![sw_b, "fence.tso", lw_a]],
            vec!["I", "Ztso", "Zicsr"],
        ),
        MultihartLitmusFamily::CasContention => (
            vec![
                vec!["amocas.w.aqrl x6, x5, (x14)"],
                vec!["amocas.w.aqrl x8, x7, (x14)"],
            ],
            vec!["I", "Zaamo", "Zacas", "Zicsr"],
        ),
        MultihartLitmusFamily::ZalasrPublication => (
            vec![vec!["sw.rl x5, (x14)"], vec!["lw.aq x6, (x14)"]],
            vec!["I", "Zalasr", "Zicsr"],
        ),
        MultihartLitmusFamily::LrScContention => (
            vec![
                vec!["lr.w.aq x6, (x14)", "sc.w.rl x8, x5, (x14)"],
                vec!["lr.w.aq x8, (x14)", "sc.w.rl x6, x7, (x14)"],
            ],
            vec!["I", "Zalrsc", "Zicsr"],
        ),
        MultihartLitmusFamily::PauseSpin => (
            vec![vec!["pause"], vec!["pause"]],
            vec!["I", "Zihintpause", "Zicsr"],
        ),
        MultihartLitmusFamily::ReleaseSequence => (
            vec![
                vec![sw_a, fence],
                vec!["amoadd.w.aqrl x6, x7, (x14)", fence],
                vec![lw_a],
            ],
            vec!["I", "Zaamo", "Zicsr"],
        ),
        MultihartLitmusFamily::ReleaseSequenceChain => (
            vec![
                vec![sw_a, fence],
                vec!["amoadd.w.aqrl x6, x7, (x14)", fence],
                vec!["amoswap.w.aqrl x8, x9, (x14)", fence],
                vec![lw_a],
            ],
            vec!["I", "Zaamo", "Zicsr"],
        ),
        // The token ring is intentionally a finite target shape.  The
        // surrounding harness owns the start/completion rendezvous; these
        // targets only exercise the load/store handoff instructions and do
        // not spin on a shared token themselves.
        MultihartLitmusFamily::TokenRing => (
            vec![
                vec![sw_a, fence, lw_b],
                vec![lw_a, fence, sw_b],
                vec![lw_b, fence, sw_a],
                vec![lw_a, fence, sw_b],
            ],
            vec!["I", "Zicsr"],
        ),
        // Fan-in keeps three independent publishers and one sink in the
        // typed plan.  The sink performs a finite read and the observed value
        // remains record-only.
        MultihartLitmusFamily::FanIn => (
            vec![
                vec![lw_a, fence, lw_b],
                vec![sw_a, fence, sw_b],
                vec![sw_a, fence, sw_b],
                vec![sw_a, fence, sw_b],
            ],
            vec!["I", "Zicsr"],
        ),
        // Fan-out keeps one publisher and three independent readers.  Each
        // reader has a finite target stream and the common harness marker is
        // the only completion condition.
        MultihartLitmusFamily::FanOut => (
            vec![
                vec![sw_a, fence, sw_b],
                vec![lw_a, fence, lw_b],
                vec![lw_a, fence, lw_b],
                vec![lw_a, fence, lw_b],
            ],
            vec!["I", "Zicsr"],
        ),
        // A barrier-shaped target stream.  The fence brackets and symmetric
        // accesses expose ordering-sensitive pipelines while the lifecycle
        // wrapper, rather than the target instructions, supplies a bounded
        // rendezvous and final exit.
        MultihartLitmusFamily::BoundedBarrier => (
            vec![
                vec![sw_a, fence, lw_b],
                vec![sw_b, fence, lw_a],
                vec![lw_a, fence, sw_b],
                vec![lw_b, fence, sw_a],
            ],
            vec!["I", "Zicsr"],
        ),
        // AMOSWAP has a distinct old-value/write path from AMOADD and CAS;
        // both harts touch one word and then read it back once.  No readback
        // value is required for termination.
        MultihartLitmusFamily::AmoSwapContention => (
            vec![
                vec!["amoswap.w.aqrl x6, x5, (x14)", lw_a],
                vec!["amoswap.w.aqrl x8, x7, (x14)", lw_b],
            ],
            vec!["I", "Zaamo", "Zicsr"],
        ),
        // Use four different ordinary AMO operations in one N-way hotspot so
        // opcode diversity cannot collapse to repeated AMOADD generation.
        MultihartLitmusFamily::AmoLogicalContention => (
            vec![
                vec!["amoand.w.aqrl x6, x5, (x14)", lw_a],
                vec!["amoor.w.aqrl x8, x7, (x14)", lw_b],
                vec!["amoxor.w.aqrl x9, x5, (x14)", lw_a],
                vec!["amomaxu.w.aqrl x10, x7, (x14)", lw_b],
            ],
            vec!["I", "Zaamo", "Zicsr"],
        ),
        // A finite seqlock-shaped pair.  The sequence values are generated
        // inputs, but the harness records observations instead of requiring
        // an impossible inter-hart value oracle.
        MultihartLitmusFamily::SeqlockSnapshot => (
            vec![
                vec![sw_a, fence, sw_b, fence, sw_a],
                vec![lw_a, fence, lw_b, fence, lw_a],
            ],
            vec!["I", "Zicsr"],
        ),
        // The writer emits A -> B -> A and the observer performs one CAS.
        // The third stream is a finite readback, not a waiter.
        MultihartLitmusFamily::AbaCasContention => (
            vec![
                vec![sw_a, "sw x7, 0(x14)", sw_a],
                vec!["amocas.w.aqrl x8, x5, (x14)"],
                vec![lw_a],
            ],
            vec!["I", "Zaamo", "Zacas", "Zicsr"],
        ),
        // Ticket-style allocation is deliberately finite: the publisher
        // writes a serving word once, while the two observers perform one
        // readback each.  No observer polls on its ticket.
        MultihartLitmusFamily::TicketHandoff => (
            vec![
                vec!["amoadd.w.aqrl x6, x5, (x14)", fence, "sw x5, 0(x15)"],
                vec!["amoadd.w.aqrl x8, x7, (x14)", fence, "lw x9, 0(x15)"],
                vec!["amoadd.w.aqrl x10, x5, (x14)", fence, "lw x11, 0(x15)"],
            ],
            vec!["I", "Zaamo", "Zicsr"],
        ),
        // Zabha is explicit here so a missing halfword-AMO capability is a
        // reportable assembler/Spike gap rather than a silent word fallback.
        MultihartLitmusFamily::MixedSizeAtomicContention => (
            vec![
                vec!["amoadd.w.aqrl x6, x5, (x14)", lw_a],
                vec!["amoadd.h.aqrl x8, x7, (x14)", "lhu x9, 0(x14)"],
            ],
            vec!["I", "Zaamo", "Zabha", "Zicsr"],
        ),
        // The loaded value is masked to zero before becoming a new base.  The
        // address dataflow remains typed while the final load stays inside
        // the initialized object on every interleaving.
        MultihartLitmusFamily::AddressDependency => (
            vec![
                vec![lw_a, "andi x9, x6, 0", "add x11, x14, x9", "lw x10, 0(x11)"],
                vec![
                    lw_b,
                    "andi x10, x8, 0",
                    "add x12, x15, x10",
                    "lw x11, 0(x12)",
                ],
            ],
            vec!["I", "Zicsr"],
        ),
        // The renderer inserts one non-target NOP after each branch.  An
        // immediate of 8 therefore skips only that helper and reaches the
        // next typed store on both taken and not-taken paths.
        MultihartLitmusFamily::ControlDependency => (
            vec![
                vec![lw_a, "beq x6, x0, . + 8", sw_b],
                vec![lw_b, "bne x8, x0, . + 8", sw_a],
            ],
            vec!["I", "Zicsr"],
        ),
        // The victim executes one LR/SC pair while two peers each perform a
        // single finite writer operation.  SC's result is record-only.
        MultihartLitmusFamily::LrScMultiWriter => (
            vec![
                vec!["lr.w.aq x6, (x14)", "sc.w.rl x8, x5, (x14)"],
                vec![sw_a],
                vec!["amoadd.w.aqrl x9, x7, (x14)"],
            ],
            vec!["I", "Zaamo", "Zalrsc", "Zicsr"],
        ),
        // A finite hierarchy: two leaves publish, one parent combines what
        // it reads and republishes the result, and a root reads the shared
        // words once.  The root does not wait for a particular parent value.
        MultihartLitmusFamily::TreeReduction => (
            vec![
                vec![sw_a],
                vec![sw_b],
                vec![lw_a, lw_b, "add x9, x6, x8", sw_a],
                vec![lw_a, lw_b],
            ],
            vec!["I", "Zicsr"],
        ),
        // Store-to-load forwarding is kept as a separate finite family.  The
        // first hart consumes its own store immediately and republishes the
        // forwarded register value; the second hart observes the object once
        // and then performs an independent store.  No observed value is used
        // as a wait/exit condition.
        MultihartLitmusFamily::StoreForwarding => (
            vec![vec![sw_a, lw_a, "sw x6, 0(x15)"], vec![lw_b, sw_a]],
            vec!["I", "Zicsr"],
        ),
        // Signed and unsigned min/max have distinct comparison and result
        // paths.  Keep all four operations in one N-way target so the
        // harness cannot replace a missing opcode with AMOADD or AMOMAXU.
        MultihartLitmusFamily::AmoMinMaxContention => (
            vec![
                vec!["amomin.w.aqrl x6, x5, (x14)", lw_a],
                vec!["amomax.w.aqrl x8, x7, (x14)", lw_b],
                vec!["amominu.w.aqrl x9, x5, (x14)", lw_a],
                vec!["amomaxu.w.aqrl x10, x7, (x14)", lw_b],
            ],
            vec!["I", "Zaamo", "Zicsr"],
        ),
        // The victim reserves `litmus_a`; the two finite writers touch
        // `litmus_b`, which the typed plan marks as a distinct object in the
        // same cache-line/reservation-set topology.  No SC result controls
        // progress, so implementations with a larger or smaller reservation
        // set still have a bounded executable capsule.
        MultihartLitmusFamily::LrScReservationAlias => (
            vec![
                vec![
                    "lr.w.aq x6, (x14)",
                    "sc.w.rl x8, x5, (x14)",
                    "lw x9, 0(x14)",
                ],
                vec![sw_b],
                vec!["amoadd.w.aqrl x10, x5, (x15)"],
            ],
            vec!["I", "Zaamo", "Zalrsc", "Zicsr"],
        ),
        // Both expected values are deliberately nonzero while the renderer
        // initializes the shared CAS object to zero.  This makes the CAS
        // failure path real without letting success/failure affect exit.
        MultihartLitmusFamily::CasBothFail => (
            vec![
                vec!["amocas.w.aqrl x6, x5, (x14)"],
                vec!["amocas.w.aqrl x8, x7, (x14)"],
            ],
            vec!["I", "Zaamo", "Zacas", "Zicsr"],
        ),
        // Keep the predecessor/successor mask as part of the target stream.
        // These are deliberately finite store/fence/load shapes; the
        // harness records the interleaving and only requires continuation.
        MultihartLitmusFamily::FenceDomainMatrix => (
            vec![
                vec![sw_a, "fence r, r", lw_b],
                vec![sw_b, "fence w, w", lw_a],
                vec![lw_a, "fence rw, w", sw_b],
                vec![lw_b, "fence iorw, iorw", sw_a],
            ],
            vec!["I", "Zicsr"],
        ),
        // The four AMOADD encodings are otherwise easy to accidentally
        // normalize to one aqrl form in a harness.  Keep the exact aq/rl
        // variants in typed metadata and use a record-only readback.
        MultihartLitmusFamily::AmoOrderingMatrix => (
            vec![
                vec!["amoadd.w x6, x5, (x14)", lw_a],
                vec!["amoadd.w.aq x8, x7, (x14)", lw_b],
                vec!["amoadd.w.rl x9, x5, (x14)", lw_a],
                vec!["amoadd.w.aqrl x10, x7, (x14)", lw_b],
            ],
            vec!["I", "Zaamo", "Zicsr"],
        ),
        // Keep three relation-shaped streams in one typed family.  The first
        // stream has a local store-to-load pair, the second is a load followed
        // by a peer-write shape, and the third exercises an LR/SC reservation
        // handoff.  All paths are finite and observations remain record-only.
        MultihartLitmusFamily::RfiFrRsw => (
            vec![
                vec![sw_a, lw_a],
                vec![lw_a, sw_b],
                vec!["lr.w.aq x9, (x14)", "sc.w.rl x10, x7, (x14)"],
            ],
            vec!["I", "Zalrsc", "Zicsr"],
        ),
    };
    if raw.len() != family.hart_count() {
        return Err(RandomGenerationError::new(
            "multihart litmus",
            format!(
                "family {} produced {} harts, expected {}",
                family.model_name(),
                raw.len(),
                family.hart_count()
            ),
        ));
    }
    let context = IsaDecodeContext::RV64;
    let decoded_harts = raw
        .into_iter()
        .enumerate()
        .map(|(hart, instructions)| {
            instructions
                .into_iter()
                .map(|assembly| {
                    RiscvInstruction::decode_asm_with_context(assembly, context).map_err(|error| {
                        RandomGenerationError::new(
                            "multihart litmus",
                            format!(
                                "cannot decode {} hart {} target `{assembly}`: {error}",
                                family.model_name(),
                                hart
                            ),
                        )
                    })
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>()?;
    let expected_outcome_classes = match family {
        MultihartLitmusFamily::Mp
        | MultihartLitmusFamily::Sb
        | MultihartLitmusFamily::Lb
        | MultihartLitmusFamily::Dekker => vec![
            "all-zero".to_string(),
            "one-or-more-observers-see-publication".to_string(),
        ],
        MultihartLitmusFamily::Iriw => vec![
            "both-observers-see-writer-order-0".to_string(),
            "both-observers-see-writer-order-1".to_string(),
            "observers-see-different-orders".to_string(),
        ],
        MultihartLitmusFamily::Wrc | MultihartLitmusFamily::Rwc => vec![
            "reader-sees-release-publication".to_string(),
            "reader-sees-initial-value".to_string(),
        ],
        MultihartLitmusFamily::CasContention => vec![
            "single-cas-winner".to_string(),
            "cas-failure-observed".to_string(),
        ],
        MultihartLitmusFamily::Corr
        | MultihartLitmusFamily::Corw
        | MultihartLitmusFamily::Cowr
        | MultihartLitmusFamily::Coww
        | MultihartLitmusFamily::MixedSize
        | MultihartLitmusFamily::Dependency
        | MultihartLitmusFamily::Rmw
        | MultihartLitmusFamily::FenceTso
        | MultihartLitmusFamily::ZalasrPublication
        | MultihartLitmusFamily::LrScContention
        | MultihartLitmusFamily::PauseSpin
        | MultihartLitmusFamily::ReleaseSequence
        | MultihartLitmusFamily::ReleaseSequenceChain
        | MultihartLitmusFamily::TokenRing
        | MultihartLitmusFamily::FanIn
        | MultihartLitmusFamily::FanOut
        | MultihartLitmusFamily::BoundedBarrier
        | MultihartLitmusFamily::AmoSwapContention
        | MultihartLitmusFamily::AmoLogicalContention
        | MultihartLitmusFamily::SeqlockSnapshot
        | MultihartLitmusFamily::AbaCasContention
        | MultihartLitmusFamily::TicketHandoff
        | MultihartLitmusFamily::MixedSizeAtomicContention
        | MultihartLitmusFamily::AddressDependency
        | MultihartLitmusFamily::ControlDependency
        | MultihartLitmusFamily::LrScMultiWriter
        | MultihartLitmusFamily::TreeReduction
        | MultihartLitmusFamily::StoreForwarding
        | MultihartLitmusFamily::AmoMinMaxContention
        | MultihartLitmusFamily::LrScReservationAlias
        | MultihartLitmusFamily::CasBothFail
        | MultihartLitmusFamily::FenceDomainMatrix
        | MultihartLitmusFamily::AmoOrderingMatrix
        | MultihartLitmusFamily::RfiFrRsw => vec![
            "initial-value-observed".to_string(),
            "publication-observed".to_string(),
            "overlap-or-reordering-observed".to_string(),
        ],
    };
    let dependency_edges = match family {
        MultihartLitmusFamily::Dependency => vec![
            riscv_instruction_types::MultihartDependencyEdge {
                producer_hart_id: 0,
                producer_slot: 0,
                consumer_hart_id: 0,
                consumer_slot: 2,
                kind: riscv_instruction_types::MultihartDependencyKind::Data,
                produced_register: 6,
                consumed_register: 9,
            },
            riscv_instruction_types::MultihartDependencyEdge {
                producer_hart_id: 1,
                producer_slot: 0,
                consumer_hart_id: 1,
                consumer_slot: 2,
                kind: riscv_instruction_types::MultihartDependencyKind::Data,
                produced_register: 8,
                consumed_register: 10,
            },
        ],
        MultihartLitmusFamily::AddressDependency => vec![
            riscv_instruction_types::MultihartDependencyEdge {
                producer_hart_id: 0,
                producer_slot: 0,
                consumer_hart_id: 0,
                consumer_slot: 1,
                kind: riscv_instruction_types::MultihartDependencyKind::Data,
                produced_register: 6,
                consumed_register: 9,
            },
            riscv_instruction_types::MultihartDependencyEdge {
                producer_hart_id: 0,
                producer_slot: 2,
                consumer_hart_id: 0,
                consumer_slot: 3,
                kind: riscv_instruction_types::MultihartDependencyKind::Address,
                produced_register: 11,
                consumed_register: 11,
            },
            riscv_instruction_types::MultihartDependencyEdge {
                producer_hart_id: 1,
                producer_slot: 0,
                consumer_hart_id: 1,
                consumer_slot: 1,
                kind: riscv_instruction_types::MultihartDependencyKind::Data,
                produced_register: 8,
                consumed_register: 10,
            },
            riscv_instruction_types::MultihartDependencyEdge {
                producer_hart_id: 1,
                producer_slot: 2,
                consumer_hart_id: 1,
                consumer_slot: 3,
                kind: riscv_instruction_types::MultihartDependencyKind::Address,
                produced_register: 12,
                consumed_register: 12,
            },
        ],
        MultihartLitmusFamily::ControlDependency => vec![
            riscv_instruction_types::MultihartDependencyEdge {
                producer_hart_id: 0,
                producer_slot: 0,
                consumer_hart_id: 0,
                consumer_slot: 1,
                kind: riscv_instruction_types::MultihartDependencyKind::Control,
                produced_register: 6,
                consumed_register: 6,
            },
            riscv_instruction_types::MultihartDependencyEdge {
                producer_hart_id: 1,
                producer_slot: 0,
                consumer_hart_id: 1,
                consumer_slot: 1,
                kind: riscv_instruction_types::MultihartDependencyKind::Control,
                produced_register: 8,
                consumed_register: 8,
            },
        ],
        _ => Vec::new(),
    };
    let lifecycle =
        MultihartLifecyclePlan::new(family.hart_count() as u32, 4_096, 0).map_err(|error| {
            RandomGenerationError::new(
                "multihart litmus lifecycle",
                format!("cannot build {} lifecycle: {error}", family.model_name()),
            )
        })?;
    let address_topology = (family == MultihartLitmusFamily::LrScReservationAlias)
        .then_some(MultihartAddressTopology::SameCacheLine);
    let harts = decoded_harts
        .into_iter()
        .enumerate()
        .map(|(hart_id, instructions)| MultihartHartPlan {
            hart_id: hart_id as u32,
            targets: instructions
                .into_iter()
                .enumerate()
                .map(|(slot, instruction)| {
                    let identity = ((hart_id as u64) << 32) | slot as u64;
                    let role = typed_multihart_target_role(&instruction);
                    let continuation =
                        if matches!(role, MultihartTargetRole::ControlDependencyBranch) {
                            MultihartContinuationPolicy::SkipLocalHelpersAndRejoin {
                                helper_count: 1,
                                join_label: TypedLabelId(identity | (1_u64 << 63)),
                            }
                        } else {
                            MultihartContinuationPolicy::FallThrough
                        };
                    MultihartTypedTarget {
                        target_id: StableTargetId(identity),
                        trace_id: StableTraceId(identity),
                        slot,
                        instruction,
                        role,
                        continuation,
                        expected_exception: MultihartExpectedExceptionPolicy::NoUnexpectedException,
                    }
                })
                .collect(),
        })
        .collect();
    let plan = MultihartLitmusPlan {
        family,
        model_version: "rvwmo-litmus-schema-v13".to_string(),
        variant_key: family.model_name().to_ascii_lowercase(),
        hart_count: family.hart_count(),
        lifecycle: Some(lifecycle),
        address_topology,
        ordering_variant,
        exact_requested_extension_set: exact_requested_extension_set
            .into_iter()
            .map(str::to_string)
            .collect(),
        harts,
        expected_outcome_classes,
        dependency_edges,
    };
    plan.validate_typed_targets().map_err(|error| {
        RandomGenerationError::new("multihart litmus typed target validation", error)
    })?;
    Ok(plan)
}

/// Expand the parameterized litmus families into a deterministic matrix of
/// typed plans.  The ordinary [`build_multihart_litmus_plan`] API remains the
/// compact representative used by callers that only need one family shape;
/// this API is the authoritative exhaustive domain used by the audit runner.
///
/// Every returned plan keeps the original family, target count and exact
/// extension contract.  Only the explicitly requested matrix operand (fence
/// mask, AMO opcode, width, or aq/rl ordering) changes.  No target is
/// substituted or silently dropped when a particular XLEN cannot represent a
/// width: that width simply is not part of that XLEN's legal domain.
pub fn build_multihart_litmus_variants(
    family: MultihartLitmusFamily,
    xlen: XLen,
) -> Result<Vec<MultihartLitmusPlan<RiscvInstruction>>, RandomGenerationError> {
    let representative = build_multihart_litmus_plan(family)?;
    match family {
        MultihartLitmusFamily::FenceDomainMatrix => {
            // FenceMode deliberately rejects the zero encoding.  The legal
            // textual domain therefore contains the 15 non-empty subsets of
            // i/o/r/w on each side, giving a complete 15 x 15 matrix.
            const MODES: [&str; 15] = [
                "w", "r", "rw", "o", "ow", "or", "orw", "i", "iw", "ir", "irw", "io", "iow", "ior",
                "iorw",
            ];
            let mut variants = Vec::with_capacity(MODES.len() * MODES.len());
            for pred in MODES {
                for succ in MODES {
                    let mut plan = representative.clone();
                    let predecessor = riscv_instruction_types::FenceMode::decode_asm(pred)
                        .map_err(|error| {
                            RandomGenerationError::new("multihart fence matrix", error.to_string())
                        })?;
                    let successor =
                        riscv_instruction_types::FenceMode::decode_asm(succ).map_err(|error| {
                            RandomGenerationError::new("multihart fence matrix", error.to_string())
                        })?;
                    let spec = InstructionSpecId::new("fence").map_err(|error| {
                        RandomGenerationError::new("multihart fence matrix", error.to_string())
                    })?;
                    let operands = TypedOperandMap::positional([
                        TypedOperandValue::FenceMode(predecessor),
                        TypedOperandValue::FenceMode(successor),
                    ]);
                    for hart in &mut plan.harts {
                        let slot = hart.targets.iter().position(|target| {
                            matches!(target.role, MultihartTargetRole::Fence { .. })
                        });
                        let Some(slot) = slot else {
                            return Err(RandomGenerationError::new(
                                "multihart fence matrix",
                                format!("family {} has no typed fence slot", family.model_name()),
                            ));
                        };
                        let instruction = build_instruction(
                            &spec,
                            &operands,
                            match xlen {
                                XLen::X32 => IsaDecodeContext::RV32,
                                XLen::X64 => IsaDecodeContext::RV64,
                            },
                        )
                        .map_err(|error| {
                            RandomGenerationError::new("multihart fence matrix", error.to_string())
                        })?;
                        hart.targets[slot].instruction = instruction;
                        hart.targets[slot].role = MultihartTargetRole::Fence {
                            predecessor,
                            successor,
                        };
                    }
                    plan.variant_key = format!("fence-{pred}-{succ}");
                    variants.push(plan);
                }
            }
            Ok(variants)
        }
        MultihartLitmusFamily::AmoOrderingMatrix => {
            const OPERATIONS: [&str; 9] = [
                "amoadd", "amoswap", "amoxor", "amoand", "amoor", "amomin", "amomax", "amominu",
                "amomaxu",
            ];
            const ORDERINGS: [&str; 4] = ["", ".aq", ".rl", ".aqrl"];
            let widths: &[&str] = match xlen {
                XLen::X32 => &["b", "h", "w"],
                XLen::X64 => &["b", "h", "w", "d"],
            };
            let mut variants =
                Vec::with_capacity(OPERATIONS.len() * widths.len() * ORDERINGS.len());
            for operation in OPERATIONS {
                for width in widths {
                    let mut plan = representative.clone();
                    let extension_set = if matches!(*width, "b" | "h") {
                        vec!["I", "Zaamo", "Zabha", "Zicsr"]
                    } else {
                        vec!["I", "Zaamo", "Zicsr"]
                    };
                    plan.exact_requested_extension_set =
                        extension_set.into_iter().map(str::to_string).collect();
                    for ordering in ORDERINGS {
                        let mnemonic = format!("{operation}.{width}{ordering}");
                        let spec = InstructionSpecId::new(&mnemonic).map_err(|error| {
                            RandomGenerationError::new("multihart AMO matrix", error.to_string())
                        })?;
                        let operands = TypedOperandMap::positional([
                            TypedOperandValue::IntegerRegister(IntegerRegister::new(6).map_err(
                                |error| {
                                    RandomGenerationError::new(
                                        "multihart AMO matrix",
                                        error.to_string(),
                                    )
                                },
                            )?),
                            TypedOperandValue::IntegerRegister(IntegerRegister::new(5).map_err(
                                |error| {
                                    RandomGenerationError::new(
                                        "multihart AMO matrix",
                                        error.to_string(),
                                    )
                                },
                            )?),
                            TypedOperandValue::IndirectMemory {
                                base: IntegerRegister::new(14).map_err(|error| {
                                    RandomGenerationError::new(
                                        "multihart AMO matrix",
                                        error.to_string(),
                                    )
                                })?,
                            },
                        ]);
                        let mut variant = plan.clone();
                        for hart in &mut variant.harts {
                            let slot = hart.targets.iter().position(|target| {
                                matches!(target.role, MultihartTargetRole::AtomicRmw { .. })
                            });
                            let Some(slot) = slot else {
                                return Err(RandomGenerationError::new(
                                    "multihart AMO matrix",
                                    format!("family {} has no typed AMO slot", family.model_name()),
                                ));
                            };
                            let instruction = build_instruction(
                                &spec,
                                &operands,
                                match xlen {
                                    XLen::X32 => IsaDecodeContext::RV32,
                                    XLen::X64 => IsaDecodeContext::RV64,
                                },
                            )
                            .map_err(|error| {
                                RandomGenerationError::new(
                                    "multihart AMO matrix",
                                    error.to_string(),
                                )
                            })?;
                            hart.targets[slot].role = typed_multihart_target_role(&instruction);
                            hart.targets[slot].instruction = instruction;
                        }
                        variant.variant_key = format!("{operation}-{width}-{}", {
                            if ordering.is_empty() {
                                "relaxed"
                            } else {
                                &ordering[1..]
                            }
                        });
                        variants.push(variant);
                    }
                }
            }
            Ok(variants)
        }
        _ => Ok(vec![representative]),
    }
}

/// Build one typed stateful-family target domain.  These are deliberately
/// small executable representatives; the family-specific config adapters in
/// this module remain the source of larger randomized matrices.
pub fn build_multihart_property_plan(
    family: MultihartPropertyFamily,
    xlen: XLen,
) -> Result<MultihartPropertyPlan<RiscvInstruction>, RandomGenerationError> {
    let rv64_only = matches!(
        family,
        MultihartPropertyFamily::MixedAtomic
            | MultihartPropertyFamily::AtomicWidthOrdering
            | MultihartPropertyFamily::ShadowStack
            | MultihartPropertyFamily::StackFrame
            | MultihartPropertyFamily::TableJump
    );
    if rv64_only && xlen != XLen::X64 {
        return Err(RandomGenerationError::new(
            "multihart property family",
            format!("{} representative requires RV64", family.name()),
        ));
    }
    let (extensions, raw, expected_exception_policy, platform_contract) = match family {
        MultihartPropertyFamily::MixedAtomic => (
            vec!["I", "A", "Zaamo", "Zalrsc", "Zicsr"],
            vec![
                vec!["amoadd.w x10, x12, (x14)"],
                vec!["amoswap.d x10, x12, (x14)"],
            ],
            "NO_UNEXPECTED_EXCEPTION",
            "RV64 naturally aligned shared object; mixed W/D overlap is record-only",
        ),
        MultihartPropertyFamily::AtomicWidthOrdering => (
            vec!["I", "Zaamo", "Zicsr"],
            vec![
                vec!["amoadd.w x10, x12, (x14)", "amoadd.d.aq x11, x12, (x14)"],
                vec![
                    "amoadd.w.rl x10, x12, (x14)",
                    "amoadd.d.aqrl x11, x12, (x14)",
                ],
            ],
            "NO_UNEXPECTED_EXCEPTION",
            "RV64 naturally aligned W/D AMO width and aq/rl matrix; observations are record-only",
        ),
        MultihartPropertyFamily::VectorMemory => (
            vec![
                "I", "V", "Zicsr", "Zve64d", "Zve64f", "Zve64x", "Zve32f", "Zve32x", "Zvl128b",
                "Zvl64b", "Zvl32b", "F", "D",
            ],
            vec![
                vec![
                    "vle8.v v1, (x14)",
                    "vse8.v v1, (x14)",
                    "vlse8.v v1, (x14), x15",
                    "vsse8.v v1, (x14), x15",
                ],
                vec![
                    "vle8.v v1, (x14)",
                    "vse8.v v1, (x14)",
                    "vlse8.v v1, (x14), x15",
                    "vsse8.v v1, (x14), x15",
                ],
            ],
            "NO_UNEXPECTED_EXCEPTION",
            "VL=1, vstart=0, naturally mapped coherent RAM",
        ),
        MultihartPropertyFamily::TranslationFence => (
            vec!["I", "Zicsr", "S", "Sm", "U"],
            vec![vec!["sfence.vma x0, x0"], vec!["sw x5, 0(x14)"]],
            "NO_UNEXPECTED_EXCEPTION",
            "inactive M-mode metadata; no live SATP remap in this termination capsule",
        ),
        MultihartPropertyFamily::ShadowStack => (
            vec!["I", "Zicsr", "Zimop", "Zaamo", "Zicfiss", "S", "Sm", "U"],
            vec![vec!["sspush x1"], vec!["ssrdp x8"]],
            "NO_UNEXPECTED_EXCEPTION",
            "private SSP state and backing storage; active privilege contract required",
        ),
        MultihartPropertyFamily::StackFrame => (
            vec!["I", "C", "Zca", "Zcmp", "Zicsr"],
            vec![vec!["cm.push {ra, s0-s1}, -32"], vec!["lb x8, 0(x14)"]],
            "NO_UNEXPECTED_EXCEPTION",
            "private aligned stack frame with fallthrough continuation",
        ),
        MultihartPropertyFamily::TableJump => (
            vec!["I", "C", "Zca", "Zcmt", "Zicsr", "Zifencei"],
            vec![vec!["cm.jt 0"], vec!["sd x9, 0(x14)"]],
            "NO_UNEXPECTED_EXCEPTION",
            "private JVT table and executable mapped continuation",
        ),
        MultihartPropertyFamily::MopOpaque => (
            vec!["I", "C", "Zca", "Zimop", "Zcmop", "Zicsr"],
            vec![vec!["mop.r.0 x8, x5"], vec!["c.mop.1"]],
            "IMPLEMENTATION_DEFINED_MAY_BE_OPERATION",
            "opaque may-be-operation capsule; preserve original opcode and record-only state",
        ),
    };
    let context = match xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let decoded_harts = raw
        .into_iter()
        .enumerate()
        .map(|(hart, instructions)| {
            instructions
                .into_iter()
                .map(|assembly| {
                    RiscvInstruction::decode_asm_with_context(assembly, context).map_err(|error| {
                        RandomGenerationError::new(
                            "multihart property family",
                            format!(
                                "cannot decode {} hart {} target `{assembly}`: {error}",
                                family.name(),
                                hart
                            ),
                        )
                    })
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>()?;
    let harts = decoded_harts
        .into_iter()
        .enumerate()
        .map(|(hart_id, instructions)| MultihartHartPlan {
            hart_id: hart_id as u32,
            targets: instructions
                .into_iter()
                .enumerate()
                .map(|(slot, instruction)| {
                    let identity = ((hart_id as u64) << 32) | slot as u64;
                    let role = typed_multihart_target_role(&instruction);
                    let expected_exception = if family == MultihartPropertyFamily::MopOpaque {
                        MultihartExpectedExceptionPolicy::ImplementationDefinedIllegalInstructionMayResume
                    } else {
                        MultihartExpectedExceptionPolicy::NoUnexpectedException
                    };
                    MultihartTypedTarget {
                        target_id: StableTargetId(identity),
                        trace_id: StableTraceId(identity),
                        slot,
                        instruction,
                        role,
                        continuation: MultihartContinuationPolicy::FallThrough,
                        expected_exception,
                    }
                })
                .collect(),
        })
        .collect();
    let plan = MultihartPropertyPlan {
        family,
        model_version: "multihart-property-schema-v3".to_string(),
        xlen,
        variant_key: family.name().to_string(),
        exact_requested_extension_set: extensions.into_iter().map(str::to_string).collect(),
        hart_count: 2,
        harts,
        expected_exception_policy: expected_exception_policy.to_string(),
        platform_contract: platform_contract.to_string(),
    };
    plan.validate_typed_targets().map_err(|error| {
        RandomGenerationError::new("multihart property typed target validation", error)
    })?;
    Ok(plan)
}

/// Expand stateful families into their explicit typed matrix cells.  The
/// property runner uses this instead of recreating opcode/width/order pairs
/// from assembly text.  `AtomicWidthOrdering` keeps both W and D targets on
/// both harts and enumerates every pair of aq/rl modes; all other families
/// retain their compact representative until a dedicated adapter is added.
pub fn build_multihart_property_variants(
    family: MultihartPropertyFamily,
    xlen: XLen,
) -> Result<Vec<MultihartPropertyPlan<RiscvInstruction>>, RandomGenerationError> {
    let representative = build_multihart_property_plan(family, xlen)?;
    if family != MultihartPropertyFamily::AtomicWidthOrdering {
        return Ok(vec![representative]);
    }

    const OPERATIONS: [&str; 9] = [
        "amoadd", "amoswap", "amoxor", "amoand", "amoor", "amomin", "amomax", "amominu", "amomaxu",
    ];
    const ORDERINGS: [&str; 4] = ["", ".aq", ".rl", ".aqrl"];
    let mut variants = Vec::with_capacity(OPERATIONS.len() * ORDERINGS.len() * ORDERINGS.len());
    for operation in OPERATIONS {
        for left_ordering in ORDERINGS {
            for right_ordering in ORDERINGS {
                let mut variant = representative.clone();
                variant.variant_key = format!(
                    "{operation}-w{}-d{}",
                    if left_ordering.is_empty() {
                        "relaxed"
                    } else {
                        &left_ordering[1..]
                    },
                    if right_ordering.is_empty() {
                        "relaxed"
                    } else {
                        &right_ordering[1..]
                    },
                );
                let typed_specs = vec![
                    vec![
                        (format!("{operation}.w{left_ordering}"), 10_u8),
                        (format!("{operation}.d{left_ordering}"), 11_u8),
                    ],
                    vec![
                        (format!("{operation}.w{right_ordering}"), 10_u8),
                        (format!("{operation}.d{right_ordering}"), 11_u8),
                    ],
                ];
                variant.harts = typed_specs
                    .into_iter()
                    .enumerate()
                    .map(|(hart_id, stream)| {
                        let targets = stream
                            .into_iter()
                            .enumerate()
                            .map(|(slot, (mnemonic, destination))| {
                                let spec = InstructionSpecId::new(&mnemonic).map_err(|error| {
                                    RandomGenerationError::new(
                                        "multihart property matrix",
                                        error.to_string(),
                                    )
                                })?;
                                let operands = TypedOperandMap::positional([
                                    TypedOperandValue::IntegerRegister(
                                        IntegerRegister::new(destination).map_err(|error| {
                                            RandomGenerationError::new(
                                                "multihart property matrix",
                                                error.to_string(),
                                            )
                                        })?,
                                    ),
                                    TypedOperandValue::IntegerRegister(
                                        IntegerRegister::new(12).map_err(|error| {
                                            RandomGenerationError::new(
                                                "multihart property matrix",
                                                error.to_string(),
                                            )
                                        })?,
                                    ),
                                    TypedOperandValue::IndirectMemory {
                                        base: IntegerRegister::new(14).map_err(|error| {
                                            RandomGenerationError::new(
                                                "multihart property matrix",
                                                error.to_string(),
                                            )
                                        })?,
                                    },
                                ]);
                                build_instruction(&spec, &operands, IsaDecodeContext::RV64)
                                .map(|instruction| {
                                    let identity = ((hart_id as u64) << 32) | slot as u64;
                                    let role = typed_multihart_target_role(&instruction);
                                    MultihartTypedTarget {
                                        target_id: StableTargetId(identity),
                                        trace_id: StableTraceId(identity),
                                        slot,
                                        instruction,
                                        role,
                                        continuation: MultihartContinuationPolicy::FallThrough,
                                        expected_exception: MultihartExpectedExceptionPolicy::NoUnexpectedException,
                                    }
                                })
                                .map_err(|error| {
                                    RandomGenerationError::new(
                                        "multihart property matrix",
                                        format!(
                                            "cannot build {} hart {} target `{mnemonic}`: {error}",
                                            family.name(),
                                            hart_id
                                        ),
                                    )
                                })
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        Ok(MultihartHartPlan {
                            hart_id: hart_id as u32,
                            targets,
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                variants.push(variant);
            }
        }
    }
    Ok(variants)
}

/// Build the complete provider applicability denominator for the typed
/// multi-hart families and generic scheduling domains owned by this crate.
/// The caller supplies the provider's exact declared extensions; this
/// function never adds dependencies or removes unsupported rows.
pub fn build_multihart_capability_matrix_plan<I, S>(
    xlen: XLen,
    supported_extensions: I,
) -> Result<MultihartCapabilityMatrixPlan, RandomGenerationError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut supported = supported_extensions
        .into_iter()
        .map(|extension| extension.as_ref().to_ascii_lowercase())
        .collect::<BTreeSet<_>>();
    // The base ISA is represented by the ISA base in several provider
    // profiles rather than repeated as a leaf.  Typed multi-hart plans use I
    // explicitly in their exact extension contracts, so normalize it here.
    supported.insert("i".to_string());
    let exact_supported_extension_set = supported.iter().cloned().collect::<Vec<_>>();
    let mut family_cells = Vec::new();

    let mut push_cell = |family_kind: &str,
                         family_name: String,
                         variant_key: String,
                         hart_count: usize,
                         requested: Vec<String>| {
        let requested_lower = requested
            .iter()
            .map(|extension| extension.to_ascii_lowercase())
            .collect::<BTreeSet<_>>();
        let missing_extensions = requested_lower
            .difference(&supported)
            .cloned()
            .collect::<Vec<_>>();
        family_cells.push(MultihartCapabilityFamilyCell {
            family_kind: family_kind.to_string(),
            family_name,
            variant_key,
            hart_count,
            exact_requested_extension_set: requested,
            supported: missing_extensions.is_empty(),
            missing_extensions,
        });
    };

    for family in MultihartLitmusFamily::ALL {
        for variant in build_multihart_litmus_variants(family, xlen)? {
            push_cell(
                "LITMUS",
                family.model_name().to_string(),
                variant.variant_key,
                variant.hart_count,
                variant.exact_requested_extension_set,
            );
        }
    }
    for family in MultihartPropertyFamily::ALL {
        match build_multihart_property_variants(family, xlen) {
            Ok(variants) => {
                for variant in variants {
                    push_cell(
                        "PROPERTY",
                        family.name().to_string(),
                        variant.variant_key,
                        variant.hart_count,
                        variant.exact_requested_extension_set,
                    );
                }
            }
            // RV32 cannot encode the RV64-only atomic width matrix.  Preserve
            // it as a capability row instead of aborting the entire CPU plan.
            Err(error) => push_cell(
                "PROPERTY_GENERATION_GAP",
                family.name().to_string(),
                "unavailable-for-xlen".to_string(),
                2,
                vec![format!("generation-gap:{error}")],
            ),
        }
    }

    Ok(MultihartCapabilityMatrixPlan {
        schema_version: 1,
        xlen,
        exact_supported_extension_set,
        family_cells,
        schedule_shapes: MultihartSchedulePerturbationConfig::extended_shapes(),
        launch_orders: vec![
            MultihartLaunchOrder::HartIdAscending,
            MultihartLaunchOrder::HartIdDescending,
            MultihartLaunchOrder::SeededPermutation,
            MultihartLaunchOrder::PublisherFirst,
            MultihartLaunchOrder::ObserverFirst,
            MultihartLaunchOrder::VictimFirst,
            MultihartLaunchOrder::AggressorFirst,
        ],
        backoff_strategies: vec![
            MultihartBackoffStrategy::None,
            MultihartBackoffStrategy::Fixed,
            MultihartBackoffStrategy::Linear,
            MultihartBackoffStrategy::BoundedExponential,
            MultihartBackoffStrategy::SeededTable,
        ],
        address_topologies: MultihartAddressTopology::ALL.to_vec(),
        interaction_graphs: MultihartInteractionGraph::EXTENDED.to_vec(),
        memory_interaction_scenarios: MultihartMemoryInteractionScenario::ALL.to_vec(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HotspotRole {
    PlainWriter,
    AtomicWriter,
    AmoWriter,
    CasWriter,
    Publisher,
    Reader,
    AnyMemory,
}

/// Build the architecture-level N-hart rendezvous inserted between shared
/// initialization and random target execution.
///
/// Both polling loops are finite.  If one hart is absent or fails to publish,
/// the other hart falls through after `poll_budget` iterations; the outer
/// harness can then classify missing per-hart markers instead of the generated
/// program manufacturing an intentional infinite loop.
pub fn build_bounded_multihart_initialization_boundary(
    random_config: &RandomConfig,
    hart_count: u32,
    poll_budget: u32,
    label_nonce: u64,
) -> Result<Vec<Vec<InstructionSequence<RiscvInstruction>>>, RandomGenerationError> {
    random_config.validate()?;
    MultihartSequenceConfig::default().validate_hart_count(hart_count)?;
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
    let prefix = format!(".Lriscv_multihart_{label_nonce:016x}");
    let ready_object = ".Lriscv_fuzz_init_ready";
    let release_object = ".Lriscv_fuzz_init_release";

    let marker = |hart_id| -> Result<RiscvInstruction, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::LoadImmediate {
            rd: register(0)?,
            immediate: immediate(0),
            purpose: LoadImmediatePurpose::MultihartInitializationBoundary {
                hart_id,
                hart_count,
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

    let mut harts = Vec::with_capacity(hart_count as usize);
    let wait_ready_h0 = format!("{prefix}_wait_ready_h0");
    let publish_release_h0 = format!("{prefix}_publish_release_h0");
    let mut hart0 = vec![marker(0)?, li(counter, i64::from(poll_budget))?];
    hart0.push(label(&wait_ready_h0));
    hart0.push(li(published, 1)?);
    hart0.push(lla(address_register, ready_object)?);
    for peer in 1..hart_count {
        let offset = peer * 4;
        hart0.push(decode(&format!(
            "lw x{loaded}, {offset}(x{address_register})"
        ))?);
        hart0.push(decode(&format!(
            "and x{published}, x{published}, x{loaded}"
        ))?);
    }
    hart0.extend([
        bnez(published, &publish_release_h0)?,
        decode(&format!("addi x{counter}, x{counter}, -1"))?,
        bnez(counter, &wait_ready_h0)?,
        label(&publish_release_h0),
        decode("fence rw, rw")?,
        lla(address_register, release_object)?,
        li(published, 1)?,
        decode(&format!("sw x{published}, 0(x{address_register})"))?,
        decode("fence rw, rw")?,
    ]);
    harts.push(hart0.into_iter().map(InstructionSequence::new).collect());

    for hart_id in 1..hart_count {
        let wait_release = format!("{prefix}_wait_release_h{hart_id}");
        let released = format!("{prefix}_released_h{hart_id}");
        let ready_offset = hart_id * 4;
        let hart = vec![
            marker(hart_id)?,
            li(published, 1)?,
            lla(address_register, ready_object)?,
            decode(&format!(
                "sw x{published}, {ready_offset}(x{address_register})"
            ))?,
            decode("fence rw, rw")?,
            li(counter, i64::from(poll_budget))?,
            label(&wait_release),
            lla(address_register, release_object)?,
            decode(&format!("lw x{loaded}, 0(x{address_register})"))?,
            bnez(loaded, &released)?,
            decode(&format!("addi x{counter}, x{counter}, -1"))?,
            bnez(counter, &wait_release)?,
            label(&released),
            decode("fence rw, rw")?,
        ];
        harts.push(hart.into_iter().map(InstructionSequence::new).collect());
    }
    Ok(harts)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProtocolWidth {
    Word,
    Doubleword,
}

impl ProtocolWidth {
    const fn bytes(self) -> u16 {
        match self {
            Self::Word => 4,
            Self::Doubleword => 8,
        }
    }

    const fn suffix(self) -> &'static str {
        match self {
            Self::Word => "w",
            Self::Doubleword => "d",
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ProtocolScratch {
    target_base: u8,
    handshake_base: u8,
    data: u8,
    status: u8,
    wait_value: u8,
    signal_value: u8,
    counter: u8,
}

impl ProtocolScratch {
    const fn registers(self) -> [u8; 7] {
        [
            self.target_base,
            self.handshake_base,
            self.data,
            self.status,
            self.wait_value,
            self.signal_value,
            self.counter,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TranslationFenceScratch {
    pte_base: u8,
    handshake_base: u8,
    data: u8,
    loaded: u8,
    signal: u8,
    counter: u8,
    address: u8,
    identifier: u8,
}

impl TranslationFenceScratch {
    const fn registers(self) -> [u8; 8] {
        [
            self.pte_base,
            self.handshake_base,
            self.data,
            self.loaded,
            self.signal,
            self.counter,
            self.address,
            self.identifier,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RendezvousScratch {
    address: u8,
    loaded: u8,
    signal: u8,
    counter: u8,
}

impl RendezvousScratch {
    const fn registers(self) -> [u8; 4] {
        [self.address, self.loaded, self.signal, self.counter]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProtocolWriter {
    None,
    Store,
    Amo,
    StoreConditional,
}

fn protocol_writer(scenario: CrossHartLrScScenario) -> ProtocolWriter {
    if !scenario.has_reservation_set_writer() {
        ProtocolWriter::None
    } else if scenario.uses_amo_writer() {
        ProtocolWriter::Amo
    } else if scenario.uses_store_conditional_writer() {
        ProtocolWriter::StoreConditional
    } else {
        ProtocolWriter::Store
    }
}

fn choose_rendezvous_scratch<T, R>(
    sequence: &InstructionSequence<T>,
    config: &RandomConfig,
    rng: &mut R,
) -> Result<RendezvousScratch, RandomGenerationError>
where
    T: RuntimeOperandAccess,
    R: rand::Rng,
{
    choose_rendezvous_scratch_for_sequences(&[sequence], config, rng)
}

fn choose_rendezvous_scratch_for_sequences<T, R>(
    sequences: &[&InstructionSequence<T>],
    config: &RandomConfig,
    rng: &mut R,
) -> Result<RendezvousScratch, RandomGenerationError>
where
    T: RuntimeOperandAccess,
    R: rand::Rng,
{
    choose_rendezvous_scratch_for_sequences_excluding(sequences, &[], config, rng)
}

fn choose_rendezvous_scratch_for_sequences_excluding<T, R>(
    sequences: &[&InstructionSequence<T>],
    additionally_excluded: &[u8],
    config: &RandomConfig,
    rng: &mut R,
) -> Result<RendezvousScratch, RandomGenerationError>
where
    T: RuntimeOperandAccess,
    R: rand::Rng,
{
    let mut used = sequences
        .iter()
        .flat_map(|sequence| sequence_registers(sequence))
        .filter(|register| register.bank == RegisterBank::Integer)
        .map(|register| register.physical_number)
        .collect::<HashSet<_>>();
    used.extend(additionally_excluded.iter().copied());
    let mut available = (config
        .register_operand_config
        .integer_register_number_range
        .0
        ..=config
            .register_operand_config
            .integer_register_number_range
            .1)
        .filter(|register| {
            *register != 0
                && config.integer_register_is_comparable(*register)
                && !used.contains(register)
        })
        .collect::<Vec<_>>();
    available.shuffle(rng);
    if available.len() < 4 {
        return Err(RandomGenerationError::new(
            "coupled-target rendezvous",
            format!(
                "target needs four comparable helper registers outside its typed register footprint, found {}",
                available.len()
            ),
        ));
    }
    Ok(RendezvousScratch {
        address: available[0],
        loaded: available[1],
        signal: available[2],
        counter: available[3],
    })
}

#[allow(clippy::too_many_arguments)]
fn build_bounded_target_rendezvous_prefixes(
    pair_index: usize,
    label_nonce: u64,
    poll_budget: u32,
    hart_a_id: u32,
    hart_a: RendezvousScratch,
    hart_b_id: u32,
    hart_b: RendezvousScratch,
    xlen: XLen,
) -> Result<(Vec<RiscvInstruction>, Vec<RiscvInstruction>), RandomGenerationError> {
    let context = match xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let failure = |message| RandomGenerationError::new("coupled-target rendezvous", message);
    let register = |number| {
        IntegerRegister::new(number)
            .map_err(|error| failure(format!("invalid helper x{number}: {error}")))
    };
    let decode = |assembly: &str| {
        RiscvInstruction::decode_asm_with_context(assembly, context)
            .map_err(|error| failure(format!("cannot decode `{assembly}`: {error}")))
    };
    let pseudo = |instruction| RiscvInstruction::Pseudo(instruction);
    let label = |name: &str| {
        pseudo(PseudoInstruction::Label {
            name: name.to_string(),
        })
    };
    let jump = |target: &str| {
        pseudo(PseudoInstruction::Jump {
            label: target.to_string(),
        })
    };
    let bnez = |rs: u8, target: &str| -> Result<RiscvInstruction, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::BranchNotZero {
            rs: register(rs)?,
            label: target.to_string(),
        }))
    };
    let lla = |rd: u8, target: &str| -> Result<RiscvInstruction, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::LoadLabelAddress {
            rd: register(rd)?,
            label: target.to_string(),
        }))
    };
    let li = |rd: u8, value: i64| -> Result<RiscvInstruction, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::LoadImmediate {
            rd: register(rd)?,
            immediate: match xlen {
                XLen::X32 => XLenImmediate::X32(value as i32),
                XLen::X64 => XLenImmediate::X64(value),
            },
            purpose: LoadImmediatePurpose::Generic,
        }))
    };

    let prefix = format!(".Lriscv_coupled_launch_{label_nonce:016x}_{pair_index}");
    let ready_a = format!("{prefix}_ready_h{hart_a_id}");
    let ready_b = format!("{prefix}_ready_h{hart_b_id}");
    let after_data = format!("{prefix}_after_data");
    let wait_a = format!("{prefix}_wait_h{hart_a_id}");
    let wait_b = format!("{prefix}_wait_h{hart_b_id}");
    let launch_a = format!("{prefix}_launch_h{hart_a_id}");
    let launch_b = format!("{prefix}_launch_h{hart_b_id}");

    let side = |scratch: RendezvousScratch,
                own_ready: &str,
                peer_ready: &str,
                wait: &str,
                launch: &str|
     -> Result<Vec<RiscvInstruction>, RandomGenerationError> {
        Ok(vec![
            lla(scratch.address, own_ready)?,
            li(scratch.signal, 1)?,
            decode(&format!("sw x{}, 0(x{})", scratch.signal, scratch.address))?,
            // Publish this hart's readiness before observing the peer.  FENCE
            // only orders this hart's accesses; the finite loop is still
            // required because the other hart may be delayed or absent.
            decode("fence rw, rw")?,
            li(scratch.counter, i64::from(poll_budget))?,
            label(wait),
            lla(scratch.address, peer_ready)?,
            decode(&format!("lw x{}, 0(x{})", scratch.loaded, scratch.address))?,
            bnez(scratch.loaded, launch)?,
            decode(&format!(
                "addi x{}, x{}, -1",
                scratch.counter, scratch.counter
            ))?,
            bnez(scratch.counter, wait)?,
            label(launch),
            decode("fence rw, rw")?,
        ])
    };

    let mut hart_a_prefix = vec![
        jump(&after_data),
        pseudo(PseudoInstruction::Align { bytes: 4 }),
        label(&ready_a),
        pseudo(PseudoInstruction::ZeroFill { bytes: 4 }),
        label(&ready_b),
        pseudo(PseudoInstruction::ZeroFill { bytes: 4 }),
        label(&after_data),
    ];
    hart_a_prefix.extend(side(hart_a, &ready_a, &ready_b, &wait_a, &launch_a)?);
    let hart_b_prefix = side(hart_b, &ready_b, &ready_a, &wait_b, &launch_b)?;
    Ok((hart_a_prefix, hart_b_prefix))
}

/// Add finite two-sided launch synchronization to a configured subset of the
/// already coupled memory targets.  Each side publishes a private ready word,
/// polls the peer with a local countdown, and falls through on timeout.  The
/// target opcode and all of its existing setup/operand metadata remain intact.
///
/// The update is transactional: no sequence or plan metadata is committed if
/// any selected pair lacks legal scratch registers or cannot build its typed
/// helper capsule.
pub fn append_bounded_coupled_target_rendezvous_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    rng: &mut R,
) -> Result<(), RandomGenerationError> {
    config.validate()?;
    random_config.validate()?;
    if config.coupled_target_rendezvous_ratio == 0.0 {
        return Ok(());
    }
    config.validate_hart_count(program.harts.len() as u32)?;
    if random_config.isa_profile.xlen == XLen::X32 && config.poll_budget_range.1 > i32::MAX as u32 {
        return Err(RandomGenerationError::new(
            "coupled-target rendezvous",
            format!(
                "RV32 poll budget maximum {} exceeds i32::MAX",
                config.poll_budget_range.1
            ),
        ));
    }

    let mut eligible = program
        .plan
        .coupled_slots
        .iter()
        .enumerate()
        .filter_map(|(pair_index, pair)| pair.memory_addresses_related.then_some(pair_index))
        .collect::<Vec<_>>();
    let target = ratio_count(eligible.len(), config.coupled_target_rendezvous_ratio);
    if target == 0 {
        return Ok(());
    }
    eligible.shuffle(rng);
    eligible.truncate(target);
    eligible.sort_unstable();

    let mut candidate = program.clone();
    for pair_index in eligible {
        let coupled = candidate.plan.coupled_slots[pair_index].clone();
        let hart_a = coupled.hart_a_id as usize;
        let hart_b = coupled.hart_b_id as usize;
        let hart_a_sequence = candidate
            .harts
            .get(hart_a)
            .and_then(|hart| hart.get(coupled.hart_a_slot))
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "coupled-target rendezvous",
                    format!(
                        "coupled pair {pair_index} references missing hart {} slot {}",
                        coupled.hart_a_id, coupled.hart_a_slot
                    ),
                )
            })?;
        let hart_b_sequence = candidate
            .harts
            .get(hart_b)
            .and_then(|hart| hart.get(coupled.hart_b_slot))
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "coupled-target rendezvous",
                    format!(
                        "coupled pair {pair_index} references missing hart {} slot {}",
                        coupled.hart_b_id, coupled.hart_b_slot
                    ),
                )
            })?;
        let hart_a_scratch = choose_rendezvous_scratch(hart_a_sequence, random_config, rng)?;
        let hart_b_scratch = choose_rendezvous_scratch(hart_b_sequence, random_config, rng)?;
        let poll_budget = rng.random_range(config.poll_budget_range.0..=config.poll_budget_range.1);
        let (hart_a_prefix, hart_b_prefix) = build_bounded_target_rendezvous_prefixes(
            pair_index,
            rng.random(),
            poll_budget,
            coupled.hart_a_id,
            hart_a_scratch,
            coupled.hart_b_id,
            hart_b_scratch,
            random_config.isa_profile.xlen,
        )?;
        let (stream_a, stream_b) = two_mut(&mut candidate.harts, hart_a, hart_b);
        stream_a[coupled.hart_a_slot]
            .pre_instructions
            .splice(0..0, hart_a_prefix);
        stream_b[coupled.hart_b_slot]
            .pre_instructions
            .splice(0..0, hart_b_prefix);
        candidate
            .plan
            .coupled_target_rendezvous
            .push(CoupledTargetRendezvousRecord {
                pair_index,
                hart_a_id: coupled.hart_a_id,
                hart_a_slot: coupled.hart_a_slot,
                hart_b_id: coupled.hart_b_id,
                hart_b_slot: coupled.hart_b_slot,
                poll_budget,
                hart_a_helper_registers: hart_a_scratch.registers(),
                hart_b_helper_registers: hart_b_scratch.registers(),
            });
    }
    candidate.plan.generator_loops_are_bounded = true;
    *program = candidate;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn build_bounded_hotspot_rendezvous_prefixes(
    group_index: usize,
    label_nonce: u64,
    poll_budget: u32,
    members: &[(u32, RendezvousScratch)],
    xlen: XLen,
) -> Result<Vec<Vec<RiscvInstruction>>, RandomGenerationError> {
    let context = match xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let failure = |message| RandomGenerationError::new("hotspot rendezvous", message);
    let register = |number| {
        IntegerRegister::new(number)
            .map_err(|error| failure(format!("invalid helper x{number}: {error}")))
    };
    let decode = |assembly: &str| {
        RiscvInstruction::decode_asm_with_context(assembly, context)
            .map_err(|error| failure(format!("cannot decode `{assembly}`: {error}")))
    };
    let pseudo = |instruction| RiscvInstruction::Pseudo(instruction);
    let label = |name: &str| {
        pseudo(PseudoInstruction::Label {
            name: name.to_string(),
        })
    };
    let jump = |target: &str| {
        pseudo(PseudoInstruction::Jump {
            label: target.to_string(),
        })
    };
    let bnez = |rs: u8, target: &str| -> Result<RiscvInstruction, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::BranchNotZero {
            rs: register(rs)?,
            label: target.to_string(),
        }))
    };
    let lla = |rd: u8, target: &str| -> Result<RiscvInstruction, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::LoadLabelAddress {
            rd: register(rd)?,
            label: target.to_string(),
        }))
    };
    let li = |rd: u8, value: i64| -> Result<RiscvInstruction, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::LoadImmediate {
            rd: register(rd)?,
            immediate: match xlen {
                XLen::X32 => XLenImmediate::X32(value as i32),
                XLen::X64 => XLenImmediate::X64(value),
            },
            purpose: LoadImmediatePurpose::Generic,
        }))
    };

    let prefix = format!(".Lriscv_hotspot_launch_{label_nonce:016x}_{group_index}");
    let ready_labels = members
        .iter()
        .map(|(hart_id, _)| format!("{prefix}_ready_h{hart_id}"))
        .collect::<Vec<_>>();
    let after_data = format!("{prefix}_after_data");
    let mut prefixes = Vec::with_capacity(members.len());
    for (member_index, (hart_id, scratch)) in members.iter().copied().enumerate() {
        let wait = format!("{prefix}_wait_h{hart_id}");
        let retry = format!("{prefix}_retry_h{hart_id}");
        let launch = format!("{prefix}_launch_h{hart_id}");
        let mut side = Vec::new();
        if member_index == 0 {
            side.extend([
                jump(&after_data),
                pseudo(PseudoInstruction::Align { bytes: 4 }),
            ]);
            for ready in &ready_labels {
                side.push(label(ready));
                side.push(pseudo(PseudoInstruction::ZeroFill { bytes: 4 }));
            }
            side.push(label(&after_data));
        }
        side.extend([
            lla(scratch.address, &ready_labels[member_index])?,
            li(scratch.signal, 1)?,
            decode(&format!("sw x{}, 0(x{})", scratch.signal, scratch.address))?,
            decode("fence rw, rw")?,
            li(scratch.counter, i64::from(poll_budget))?,
            label(&wait),
        ]);
        for (peer_index, peer_ready) in ready_labels.iter().enumerate() {
            if peer_index == member_index {
                continue;
            }
            let peer_ready_label = format!("{prefix}_h{hart_id}_peer{peer_index}_ready");
            side.extend([
                lla(scratch.address, peer_ready)?,
                decode(&format!("lw x{}, 0(x{})", scratch.loaded, scratch.address))?,
                bnez(scratch.loaded, &peer_ready_label)?,
                jump(&retry),
                label(&peer_ready_label),
            ]);
        }
        side.extend([
            jump(&launch),
            label(&retry),
            decode(&format!(
                "addi x{}, x{}, -1",
                scratch.counter, scratch.counter
            ))?,
            bnez(scratch.counter, &wait)?,
            label(&launch),
            decode("fence rw, rw")?,
        ]);
        prefixes.push(side);
    }
    Ok(prefixes)
}

/// Add finite N-way launch synchronization to a configured subset of realized
/// same-address hotspot groups.  Each member publishes one private ready word
/// and scans all peers with a local countdown.  A missing or delayed hart can
/// never turn the generated workload into an intentional infinite wait.
pub fn append_bounded_hotspot_rendezvous_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    rng: &mut R,
) -> Result<(), RandomGenerationError> {
    config.validate()?;
    random_config.validate()?;
    let Some(hotspot_config) = &config.hotspot_config else {
        return Ok(());
    };
    if hotspot_config.rendezvous_ratio == 0.0 || program.plan.hotspot_groups.is_empty() {
        return Ok(());
    }
    if random_config.isa_profile.xlen == XLen::X32 && config.poll_budget_range.1 > i32::MAX as u32 {
        return Err(RandomGenerationError::new(
            "hotspot rendezvous",
            format!(
                "RV32 poll budget maximum {} exceeds i32::MAX",
                config.poll_budget_range.1
            ),
        ));
    }
    let mut eligible = (0..program.plan.hotspot_groups.len()).collect::<Vec<_>>();
    let target = ratio_count(eligible.len(), hotspot_config.rendezvous_ratio);
    if target == 0 {
        return Ok(());
    }
    eligible.shuffle(rng);
    eligible.truncate(target);
    eligible.sort_unstable();

    let mut candidate = program.clone();
    for group_slot in eligible {
        let group = candidate.plan.hotspot_groups[group_slot].clone();
        let mut member_scratch = Vec::with_capacity(group.members.len());
        let mut unique_harts = HashSet::new();
        for member in &group.members {
            if !unique_harts.insert(member.hart_id) {
                return Err(RandomGenerationError::new(
                    "hotspot rendezvous",
                    format!(
                        "hotspot group {} contains more than one target on hart {}",
                        group.group_index, member.hart_id
                    ),
                ));
            }
            let sequence = candidate
                .harts
                .get(member.hart_id as usize)
                .and_then(|hart| hart.get(member.slot))
                .ok_or_else(|| {
                    RandomGenerationError::new(
                        "hotspot rendezvous",
                        format!(
                            "hotspot group {} references missing hart {} slot {}",
                            group.group_index, member.hart_id, member.slot
                        ),
                    )
                })?;
            member_scratch.push((
                member.hart_id,
                member.slot,
                choose_rendezvous_scratch(sequence, random_config, rng)?,
            ));
        }
        member_scratch.sort_by_key(|(hart_id, _, _)| *hart_id);
        let poll_budget = rng.random_range(config.poll_budget_range.0..=config.poll_budget_range.1);
        let (epoch_minimum, epoch_maximum) = hotspot_config.target_epoch_count_range;
        let target_epoch_count = if epoch_minimum == epoch_maximum {
            epoch_minimum
        } else {
            rng.random_range(epoch_minimum..=epoch_maximum)
        };
        let prefix_inputs = member_scratch
            .iter()
            .map(|(hart_id, _, scratch)| (*hart_id, *scratch))
            .collect::<Vec<_>>();
        let label_nonce = rng.random();
        let prefixes = build_bounded_hotspot_rendezvous_prefixes(
            group.group_index,
            label_nonce,
            poll_budget,
            &prefix_inputs,
            random_config.isa_profile.xlen,
        )?;
        let mut records = Vec::with_capacity(member_scratch.len());
        for ((hart_id, slot, scratch), prefix) in
            member_scratch.into_iter().zip(prefixes.into_iter())
        {
            let sequence = &mut candidate.harts[hart_id as usize][slot];
            sequence.pre_instructions.splice(0..0, prefix);
            if target_epoch_count > 1 {
                let loop_label = format!(
                    ".Lriscv_hotspot_epoch_{label_nonce:016x}_{}_h{hart_id}",
                    group.group_index
                );
                sequence.pre_instructions.extend([
                    protocol_li(
                        scratch.counter,
                        u64::from(target_epoch_count),
                        LoadImmediatePurpose::Generic,
                        random_config.isa_profile.xlen,
                    )?,
                    RiscvInstruction::Pseudo(PseudoInstruction::Label {
                        name: loop_label.clone(),
                    }),
                ]);
                let decrement = protocol_decode(
                    &format!("addi x{}, x{}, -1", scratch.counter, scratch.counter),
                    random_config.isa_profile.xlen,
                    "hotspot target epoch",
                )?;
                let repeat = RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero {
                    rs: IntegerRegister::new(scratch.counter).map_err(|error| {
                        RandomGenerationError::new(
                            "hotspot target epoch",
                            format!("invalid epoch counter x{}: {error}", scratch.counter),
                        )
                    })?,
                    label: loop_label,
                });
                sequence.post_instructions.splice(0..0, [decrement, repeat]);
            }
            records.push(MultihartHotspotRendezvousMemberRecord {
                hart_id,
                slot,
                helper_registers: scratch.registers(),
            });
        }
        candidate
            .plan
            .hotspot_rendezvous
            .push(MultihartHotspotRendezvousRecord {
                group_index: group.group_index,
                poll_budget,
                target_epoch_count,
                members: records,
            });
    }
    candidate.plan.generator_loops_are_bounded = true;
    *program = candidate;
    Ok(())
}

fn protocol_li(
    register: u8,
    value: u64,
    purpose: LoadImmediatePurpose,
    xlen: XLen,
) -> Result<RiscvInstruction, RandomGenerationError> {
    Ok(RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
        rd: IntegerRegister::new(register).map_err(|error| {
            RandomGenerationError::new(
                "cross-hart stateful protocol",
                format!("invalid helper x{register}: {error}"),
            )
        })?,
        immediate: match xlen {
            XLen::X32 => XLenImmediate::X32(value as u32 as i32),
            XLen::X64 => XLenImmediate::X64(value as i64),
        },
        purpose,
    }))
}

fn protocol_decode(
    assembly: &str,
    xlen: XLen,
    target: &'static str,
) -> Result<RiscvInstruction, RandomGenerationError> {
    let context = match xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    RiscvInstruction::decode_asm_with_context(assembly, context).map_err(|error| {
        RandomGenerationError::new(target, format!("cannot decode `{assembly}`: {error}"))
    })
}

fn protocol_flag_addresses(data_address: u64, data_width: u16, range: (u64, u64)) -> Vec<u64> {
    if range.0 > range.1 {
        return Vec::new();
    }
    let Some(data_end) = data_address.checked_add(u64::from(data_width).saturating_sub(1)) else {
        return Vec::new();
    };
    let align_up = |address: u64| {
        let remainder = address & 3;
        if remainder == 0 {
            Some(address)
        } else {
            address.checked_add(4 - remainder)
        }
    };
    let align_down = |address: u64| address & !3;
    let last_start = range.1.checked_sub(3).map(align_down);
    let mut candidates = Vec::with_capacity(24);

    // Do not scan the complete configured memory window.  A normal window is
    // hundreds of megabytes wide, and the old word-by-word loop could spend
    // minutes enumerating addresses before the first fence capsule was even
    // assembled.  A small deterministic boundary/stride domain is enough to
    // produce distinct mapped flag words while keeping generation bounded.
    if let Some(first) = align_up(range.0) {
        candidates.push(first);
    }
    if let Some(last) = last_start {
        candidates.push(last);
    }
    for delta in [4_u64, 8, 16, 32, 64, 128, 256, 4096, 8192, 65536] {
        if let Some(address) = data_end.checked_add(delta).and_then(align_up) {
            candidates.push(address);
        }
        if let Some(address) = data_address.checked_sub(delta) {
            candidates.push(align_down(address));
        }
    }

    let mut addresses = Vec::new();
    let mut seen = HashSet::new();
    for address in candidates {
        let Some(end) = address.checked_add(3) else {
            continue;
        };
        if address < range.0
            || end > range.1
            || !(end < data_address || data_end < address)
            || !seen.insert(address)
        {
            continue;
        }
        addresses.push(address);
    }
    addresses
}

fn sequence_concurrency_class<T>(
    sequence: &InstructionSequence<T>,
) -> Option<MemoryConcurrencyClass>
where
    T: InstructionSequenceHints,
{
    sequence
        .instruction
        .sequence_catalog_instruction_name()
        .and_then(lookup_instruction_metadata)
        .and_then(|metadata| metadata.concurrency_semantics())
        .map(|semantics| semantics.class)
}

fn cache_block_effective_address<T>(sequence: &InstructionSequence<T>) -> Option<u64>
where
    T: RuntimeOperandAccess + InstructionSequenceItem,
{
    let operand = sequence.instruction.memory_operands().into_iter().next()?;
    if operand.access != RuntimeMemoryAccess::CacheBlock {
        return None;
    }
    let base = resolve_base_immediate(sequence, &operand)?;
    operand.effective_address_from_base_value(base)
}

fn relocate_cache_block_sequence(
    sequence: &InstructionSequence<RiscvInstruction>,
    effective_address: u64,
) -> Option<InstructionSequence<RiscvInstruction>> {
    let operand = sequence.instruction.memory_operands().into_iter().next()?;
    if operand.access != RuntimeMemoryAccess::CacheBlock {
        return None;
    }
    let offset = operand.offset_value.unwrap_or(0);
    let base_register = PhysicalRegisterKey::from(operand.base_register?.register);
    let base = if offset >= 0 {
        effective_address.checked_sub(offset as u64)?
    } else {
        effective_address.checked_add(offset.unsigned_abs())?
    };
    let mut relocated = sequence.clone();
    set_base_immediate(&mut relocated, base_register, base);
    (cache_block_effective_address(&relocated) == Some(effective_address)).then_some(relocated)
}

/// Attach a bounded same-cache-block observer to original typed CBO targets.
/// CBO effects are implementation/platform state, so this exit-only adapter
/// verifies execution and continuation without claiming a particular value
/// must be observed by the peer load.
pub fn append_bounded_cross_hart_cmo_protocols_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    rng: &mut R,
) -> Result<(), RandomGenerationError> {
    let Some(cmo_config) = &config.cross_hart_cmo_config else {
        return Ok(());
    };
    config.validate()?;
    random_config.validate()?;
    let Some(block_size) = random_config
        .memory_access_config
        .cache_block_size_bytes
        .map(u64::from)
    else {
        return Err(RandomGenerationError::new(
            "cross-hart CMO protocol",
            "same-block CMO scenarios require an explicit cache_block_size_bytes platform contract",
        ));
    };

    let mut candidate = program.clone();
    let mut reserved = candidate.plan.protected_sequence_indices.clone();
    let mut scheduled = Vec::with_capacity(cmo_config.pair_count);
    while scheduled.len() < cmo_config.pair_count {
        let mut cycle = cmo_config.scenarios.clone();
        cycle.shuffle(rng);
        let remaining = cmo_config.pair_count - scheduled.len();
        scheduled.extend(cycle.into_iter().take(remaining));
    }

    for (pair_index, scenario) in scheduled.into_iter().enumerate() {
        let protected = &reserved;
        let mut operators = candidate
            .harts
            .iter()
            .enumerate()
            .flat_map(|(hart_id, hart)| {
                hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                    (!protected[hart_id].contains(&slot)
                        && sequence_concurrency_class(sequence)
                            == Some(MemoryConcurrencyClass::CacheBlockOperation)
                        && cache_block_effective_address(sequence).is_some())
                    .then_some((hart_id, slot))
                })
            })
            .collect::<Vec<_>>();
        let mut observers = candidate
            .harts
            .iter()
            .enumerate()
            .flat_map(|(hart_id, hart)| {
                hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                    let class = sequence_concurrency_class(sequence);
                    let word =
                        first_effective_address(sequence).is_some_and(|(_, width, _)| width == 4);
                    let observer_class_matches =
                        if matches!(scenario, CrossHartCmoScenario::SameBlockWriter) {
                            matches!(
                                class,
                                Some(MemoryConcurrencyClass::PlainStore)
                                    | Some(MemoryConcurrencyClass::ReleaseStore)
                            )
                        } else {
                            matches!(
                                class,
                                Some(MemoryConcurrencyClass::PlainLoad)
                                    | Some(MemoryConcurrencyClass::AcquireLoad)
                            )
                        };
                    (!protected[hart_id].contains(&slot) && word && observer_class_matches)
                        .then_some((hart_id, slot))
                })
            })
            .collect::<Vec<_>>();
        operators.shuffle(rng);
        observers.shuffle(rng);
        let Some((operator_hart, cmo_slot, observer_hart, observer_slot)) = operators
            .iter()
            .flat_map(|(operator_hart, cmo_slot)| {
                observers
                    .iter()
                    .filter_map(move |(observer_hart, observer_slot)| {
                        (*operator_hart != *observer_hart).then_some((
                            *operator_hart,
                            *cmo_slot,
                            *observer_hart,
                            *observer_slot,
                        ))
                    })
            })
            .next()
        else {
            return Err(RandomGenerationError::new(
                "cross-hart CMO protocol",
                format!(
                    "cannot realize CMO pair {}/{} without reusing protected slots, replacing an opcode, or substituting an unconfigured scenario",
                    pair_index + 1,
                    cmo_config.pair_count
                ),
            ));
        };
        let Some((observer_effective, observer_width, _)) =
            first_effective_address(&candidate.harts[observer_hart][observer_slot])
        else {
            return Err(RandomGenerationError::new(
                "cross-hart CMO protocol",
                "selected observer lost its effective address",
            ));
        };
        let cache_block_address = observer_effective & !(block_size - 1);
        let Some(observer_end) =
            observer_effective.checked_add(u64::from(observer_width).saturating_sub(1))
        else {
            return Err(RandomGenerationError::new(
                "cross-hart CMO protocol",
                "observer footprint overflowed its configured memory domain",
            ));
        };
        if observer_end >= cache_block_address.saturating_add(block_size) {
            return Err(RandomGenerationError::new(
                "cross-hart CMO protocol",
                "observer footprint crosses the selected cache-block boundary",
            ));
        }
        let Some(relocated_cmo) = relocate_cache_block_sequence(
            &candidate.harts[operator_hart][cmo_slot],
            observer_effective,
        ) else {
            return Err(RandomGenerationError::new(
                "cross-hart CMO protocol",
                "selected CBO target cannot be relocated into the observer cache block",
            ));
        };
        candidate.harts[operator_hart][cmo_slot] = relocated_cmo;
        let operator_scratch = choose_rendezvous_scratch(
            &candidate.harts[operator_hart][cmo_slot],
            random_config,
            rng,
        )?;
        let observer_scratch = choose_rendezvous_scratch(
            &candidate.harts[observer_hart][observer_slot],
            random_config,
            rng,
        )?;
        let poll_budget = rng.random_range(config.poll_budget_range.0..=config.poll_budget_range.1);
        let (operator_prefix, observer_prefix) = build_bounded_target_rendezvous_prefixes(
            pair_index,
            rng.random(),
            poll_budget,
            operator_hart as u32,
            operator_scratch,
            observer_hart as u32,
            observer_scratch,
            random_config.isa_profile.xlen,
        )?;
        candidate.harts[operator_hart][cmo_slot]
            .pre_instructions
            .splice(0..0, operator_prefix);
        candidate.harts[observer_hart][observer_slot]
            .pre_instructions
            .splice(0..0, observer_prefix);
        let original_cmo_opcode = candidate.harts[operator_hart][cmo_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart CMO protocol",
                    "selected CBO target has no original typed opcode",
                )
            })?
            .to_string();
        let original_observer_opcode = candidate.harts[observer_hart][observer_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart CMO protocol",
                    "selected CBO observer has no original typed opcode",
                )
            })?
            .to_string();
        reserved[operator_hart].insert(cmo_slot);
        reserved[observer_hart].insert(observer_slot);
        candidate.plan.protected_sequence_indices[operator_hart].insert(cmo_slot);
        candidate.plan.protected_sequence_indices[observer_hart].insert(observer_slot);
        candidate.plan.shared_base_address_sequence_indices[operator_hart].insert(cmo_slot);
        candidate.plan.shared_base_address_sequence_indices[observer_hart].insert(observer_slot);
        candidate
            .plan
            .cross_hart_cmo_protocols
            .push(CrossHartCmoProtocolRecord {
                pair_index,
                scenario,
                operator_hart_id: operator_hart as u32,
                cmo_slot,
                original_typed_cmo_opcode: original_cmo_opcode,
                observer_hart_id: observer_hart as u32,
                observer_slot,
                original_typed_observer_opcode: original_observer_opcode,
                cache_block_address,
                observer_effective_address: observer_effective,
                poll_budget,
                operator_helper_registers: operator_scratch.registers(),
                observer_helper_registers: observer_scratch.registers(),
            });
    }
    candidate.plan.generator_loops_are_bounded = true;
    *program = candidate;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VectorMemoryTargetInfo {
    operation: VectorMemoryOperation,
    addressing_class: VectorMemoryAddressingClass,
    base_address: u64,
    original_vl: u32,
    active_vtype: VectorTypeImmediate,
}

fn vector_memory_target_info(
    sequence: &InstructionSequence<RiscvInstruction>,
) -> Option<VectorMemoryTargetInfo> {
    let memory = sequence.instruction.memory_operands().into_iter().next()?;
    if memory.access != RuntimeMemoryAccess::Vector
        || sequence.instruction.sequence_vector_masked() == Some(true)
    {
        return None;
    }
    let registers = sequence.instruction.register_operands();
    let operation = if registers.iter().any(|operand| {
        operand.register.bank == RegisterBank::Vector
            && operand.usage == RuntimeOperandUsage::Destination
    }) {
        VectorMemoryOperation::Load
    } else if registers.iter().any(|operand| {
        operand.register.bank == RegisterBank::Vector
            && operand.usage == RuntimeOperandUsage::Source
    }) {
        VectorMemoryOperation::Store
    } else {
        return None;
    };
    let addressing_class = if registers.iter().any(|operand| {
        operand.name == "vs2"
            && operand.register.bank == RegisterBank::Vector
            && operand.usage == RuntimeOperandUsage::Source
    }) {
        VectorMemoryAddressingClass::Indexed
    } else if registers.iter().any(|operand| {
        operand.name == "xs2"
            && operand.register.bank == RegisterBank::Integer
            && operand.usage == RuntimeOperandUsage::Source
    }) {
        VectorMemoryAddressingClass::Strided
    } else {
        VectorMemoryAddressingClass::Linear
    };
    let base_address = resolve_base_immediate(sequence, &memory)?;
    let (active_vtype, original_vl) =
        sequence
            .pre_instructions
            .iter()
            .rev()
            .find_map(|component| {
                Some((
                    component.sequence_vector_type_immediate()?,
                    component.sequence_vector_length_immediate()?,
                ))
            })?;
    (original_vl != 0).then_some(VectorMemoryTargetInfo {
        operation,
        addressing_class,
        base_address,
        original_vl,
        active_vtype,
    })
}

fn indexed_vector_element_bits(name: &str) -> Option<u16> {
    let (_, suffix) = name.split_once("ei")?;
    let digits = suffix
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>();
    let bits = digits.parse::<u16>().ok()?;
    matches!(bits, 8 | 16 | 32 | 64).then_some(bits)
}

fn vector_memory_active_anchor_setup(
    sequence: &InstructionSequence<RiscvInstruction>,
    info: VectorMemoryTargetInfo,
    xlen: XLen,
    active_vl: u32,
) -> Result<(Vec<RiscvInstruction>, bool), RandomGenerationError> {
    let target = "cross-hart vector-memory protocol";
    let mut setup = Vec::new();
    let index_forced_zero = info.addressing_class == VectorMemoryAddressingClass::Indexed;
    if index_forced_zero {
        let opcode = sequence
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| RandomGenerationError::new(target, "indexed target has no opcode"))?;
        let index_bits = indexed_vector_element_bits(opcode).ok_or_else(|| {
            RandomGenerationError::new(
                target,
                format!("indexed vector-memory opcode `{opcode}` has no typed ei8/16/32/64 width"),
            )
        })?;
        let index = sequence
            .instruction
            .register_operands()
            .into_iter()
            .find(|operand| {
                operand.name == "vs2"
                    && operand.register.bank == RegisterBank::Vector
                    && operand.usage == RuntimeOperandUsage::Source
            })
            .ok_or_else(|| {
                RandomGenerationError::new(target, "indexed target has no typed vector vs2 source")
            })?;
        setup.push(protocol_decode(
            &format!("vsetivli x0, 1, e{index_bits}, m1, tu, mu"),
            xlen,
            target,
        )?);
        setup.push(protocol_decode(
            &format!("vmv.v.i {}, 0", index.register),
            xlen,
            target,
        )?);
    }
    setup.push(protocol_decode(
        &format!(
            "vsetivli x0, {active_vl}, {}",
            info.active_vtype.encode_asm()
        ),
        xlen,
        target,
    )?);
    setup.push(protocol_decode("csrrwi x0, vstart, 0", xlen, target)?);
    Ok((setup, index_forced_zero))
}

fn vector_memory_scenario_matches(
    operation: VectorMemoryOperation,
    peer_class: MemoryConcurrencyClass,
    scenario: CrossHartVectorMemoryScenario,
) -> bool {
    matches!(
        (operation, peer_class, scenario),
        (
            VectorMemoryOperation::Load,
            MemoryConcurrencyClass::PlainStore,
            CrossHartVectorMemoryScenario::VectorLoadWithPlainStore,
        ) | (
            VectorMemoryOperation::Store,
            MemoryConcurrencyClass::PlainLoad,
            CrossHartVectorMemoryScenario::VectorStoreWithPlainLoad,
        )
    )
}

/// Couple an original unmasked vector-memory target to one original typed byte
/// access on another hart.  The adapter selects a configured legal active VL
/// and vstart=0 immediately before the target; indexed forms additionally
/// receive a typed zero first index.  The vector base is therefore an active
/// address without relocating the vector sequence or invalidating its
/// complete safe footprint.  Only the byte peer is relocated to that active
/// anchor.
pub fn append_bounded_cross_hart_vector_memory_protocols_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    rng: &mut R,
) -> Result<(), RandomGenerationError> {
    let Some(vector_config) = &config.cross_hart_vector_memory_config else {
        return Ok(());
    };
    config.validate()?;
    random_config.validate()?;

    let mut candidate = program.clone();
    let mut reserved = candidate.plan.protected_sequence_indices.clone();
    let mut scheduled = Vec::with_capacity(vector_config.pair_count);
    while scheduled.len() < vector_config.pair_count {
        let mut cycle = vector_config.scenarios.clone();
        cycle.shuffle(rng);
        let remaining = vector_config.pair_count - scheduled.len();
        scheduled.extend(cycle.into_iter().take(remaining));
    }

    for (pair_index, scenario) in scheduled.into_iter().enumerate() {
        let protected = &reserved;
        let mut vector_targets = candidate
            .harts
            .iter()
            .enumerate()
            .flat_map(|(hart_id, hart)| {
                hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                    (!protected[hart_id].contains(&slot))
                        .then(|| vector_memory_target_info(sequence))
                        .flatten()
                        .map(|info| (hart_id, slot, info))
                })
            })
            .collect::<Vec<_>>();
        let mut peers = candidate
            .harts
            .iter()
            .enumerate()
            .flat_map(|(hart_id, hart)| {
                hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                    let class = sequence_concurrency_class(sequence)?;
                    let byte =
                        first_effective_address(sequence).is_some_and(|(_, width, _)| width == 1);
                    (!protected[hart_id].contains(&slot) && byte).then_some((hart_id, slot, class))
                })
            })
            .collect::<Vec<_>>();
        vector_targets.shuffle(rng);
        peers.shuffle(rng);
        let Some((vector_hart, vector_slot, vector_info, peer_hart, peer_slot)) = vector_targets
            .iter()
            .flat_map(|(vector_hart, vector_slot, vector_info)| {
                peers
                    .iter()
                    .filter_map(move |(peer_hart, peer_slot, peer_class)| {
                        (*vector_hart != *peer_hart
                            && vector_memory_scenario_matches(
                                vector_info.operation,
                                *peer_class,
                                scenario,
                            ))
                        .then_some((
                            *vector_hart,
                            *vector_slot,
                            *vector_info,
                            *peer_hart,
                            *peer_slot,
                        ))
                    })
            })
            .next()
        else {
            return Err(RandomGenerationError::new(
                "cross-hart vector-memory protocol",
                format!(
                    "cannot realize vector-memory pair {}/{} for {scenario:?} without reusing protected slots, changing a typed opcode, or selecting a masked target",
                    pair_index + 1,
                    vector_config.pair_count
                ),
            ));
        };
        let Some(relocated_peer) = relocate_sequence_to_effective_address(
            &candidate.harts[peer_hart][peer_slot],
            vector_info.base_address,
        ) else {
            return Err(RandomGenerationError::new(
                "cross-hart vector-memory protocol",
                "selected byte peer cannot be relocated to the vector active-element anchor",
            ));
        };
        candidate.harts[peer_hart][peer_slot] = relocated_peer;

        let vector_scratch = choose_rendezvous_scratch(
            &candidate.harts[vector_hart][vector_slot],
            random_config,
            rng,
        )?;
        let peer_scratch =
            choose_rendezvous_scratch(&candidate.harts[peer_hart][peer_slot], random_config, rng)?;
        let poll_budget = rng.random_range(config.poll_budget_range.0..=config.poll_budget_range.1);
        let (vector_prefix, peer_prefix) = build_bounded_target_rendezvous_prefixes(
            pair_index,
            rng.random(),
            poll_budget,
            vector_hart as u32,
            vector_scratch,
            peer_hart as u32,
            peer_scratch,
            random_config.isa_profile.xlen,
        )?;
        candidate.harts[vector_hart][vector_slot]
            .pre_instructions
            .splice(0..0, vector_prefix);
        candidate.harts[peer_hart][peer_slot]
            .pre_instructions
            .splice(0..0, peer_prefix);
        let active_vl_candidates = vector_config
            .active_vl_values
            .iter()
            .copied()
            .filter(|value| *value <= vector_info.original_vl)
            .collect::<Vec<_>>();
        if active_vl_candidates.is_empty() {
            return Err(RandomGenerationError::new(
                "cross-hart vector-memory protocol",
                format!(
                    "no configured active VL is legal for original VL {}",
                    vector_info.original_vl
                ),
            ));
        }
        let active_vl = *active_vl_candidates
            .get(rng.random_range(0..active_vl_candidates.len()))
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart vector-memory protocol",
                    format!(
                        "no configured active VL is legal for original VL {}",
                        vector_info.original_vl
                    ),
                )
            })?;
        let (anchor_setup, index_forced_zero) = vector_memory_active_anchor_setup(
            &candidate.harts[vector_hart][vector_slot],
            vector_info,
            random_config.isa_profile.xlen,
            active_vl,
        )?;
        candidate.harts[vector_hart][vector_slot]
            .pre_instructions
            .extend(anchor_setup);

        let original_vector_opcode = candidate.harts[vector_hart][vector_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart vector-memory protocol",
                    "selected vector target has no original typed opcode",
                )
            })?
            .to_string();
        let original_peer_opcode = candidate.harts[peer_hart][peer_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart vector-memory protocol",
                    "selected byte peer has no original typed opcode",
                )
            })?
            .to_string();

        reserved[vector_hart].insert(vector_slot);
        reserved[peer_hart].insert(peer_slot);
        candidate.plan.protected_sequence_indices[vector_hart].insert(vector_slot);
        candidate.plan.protected_sequence_indices[peer_hart].insert(peer_slot);
        candidate.plan.shared_base_address_sequence_indices[vector_hart].insert(vector_slot);
        candidate.plan.shared_base_address_sequence_indices[peer_hart].insert(peer_slot);
        candidate.plan.cross_hart_vector_memory_protocols.push(
            CrossHartVectorMemoryProtocolRecord {
                pair_index,
                scenario,
                vector_operation: vector_info.operation,
                addressing_class: vector_info.addressing_class,
                vector_hart_id: vector_hart as u32,
                vector_slot,
                original_typed_vector_opcode: original_vector_opcode,
                peer_hart_id: peer_hart as u32,
                peer_slot,
                original_typed_peer_opcode: original_peer_opcode,
                active_element_anchor_address: vector_info.base_address,
                original_vl: vector_info.original_vl,
                active_vl,
                active_vtype: vector_info.active_vtype,
                vstart_forced_zero: true,
                index_forced_zero,
                poll_budget,
                vector_helper_registers: vector_scratch.registers(),
                peer_helper_registers: peer_scratch.registers(),
            },
        );
    }
    candidate.plan.generator_loops_are_bounded = true;
    *program = candidate;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StackFrameTargetInfo {
    setup: StackFrameSequenceSetup,
    initial_stack_pointer: u64,
    register_word_bytes: u8,
    active_byte_anchor_address: u64,
}

fn stack_frame_target_info(
    sequence: &InstructionSequence<RiscvInstruction>,
    xlen: XLen,
) -> Option<StackFrameTargetInfo> {
    let setup = sequence.instruction.sequence_stack_frame_setup()?;
    if setup.operation == StackFrameSequenceOperation::PopReturn || setup.register_count == 0 {
        return None;
    }
    let initial_stack_pointer = sequence.pre_instructions.iter().find_map(|component| {
        let PseudoInstruction::LoadImmediate {
            rd,
            immediate,
            purpose: LoadImmediatePurpose::BaseAddress,
        } = component.as_pseudo_instruction()?
        else {
            return None;
        };
        (rd.get() == 2).then_some(immediate.as_i64() as u64)
    })?;
    let register_word_bytes = match xlen {
        XLen::X32 => 4u8,
        XLen::X64 => 8u8,
    };
    let restored_bytes =
        u64::from(setup.register_count).checked_mul(u64::from(register_word_bytes))?;
    let adjustment = u64::from(setup.stack_adjustment);
    if adjustment < restored_bytes {
        return None;
    }
    let active_byte_anchor_address = match setup.operation {
        StackFrameSequenceOperation::Push => initial_stack_pointer.checked_sub(restored_bytes)?,
        StackFrameSequenceOperation::Pop => initial_stack_pointer
            .checked_add(adjustment)?
            .checked_sub(restored_bytes)?,
        StackFrameSequenceOperation::PopReturn => unreachable!("excluded above"),
    };
    let frame_start = match setup.operation {
        StackFrameSequenceOperation::Push => initial_stack_pointer.checked_sub(adjustment)?,
        StackFrameSequenceOperation::Pop => initial_stack_pointer,
        StackFrameSequenceOperation::PopReturn => unreachable!("excluded above"),
    };
    let frame_end_exclusive = match setup.operation {
        StackFrameSequenceOperation::Push => initial_stack_pointer,
        StackFrameSequenceOperation::Pop => initial_stack_pointer.checked_add(adjustment)?,
        StackFrameSequenceOperation::PopReturn => unreachable!("excluded above"),
    };
    let accessed_end = active_byte_anchor_address.checked_add(restored_bytes)?;
    (active_byte_anchor_address >= frame_start && accessed_end <= frame_end_exclusive).then_some(
        StackFrameTargetInfo {
            setup,
            initial_stack_pointer,
            register_word_bytes,
            active_byte_anchor_address,
        },
    )
}

fn stack_frame_scenario_matches(
    operation: StackFrameSequenceOperation,
    peer_class: MemoryConcurrencyClass,
    scenario: CrossHartStackFrameScenario,
) -> bool {
    matches!(
        (operation, peer_class, scenario),
        (
            StackFrameSequenceOperation::Push,
            MemoryConcurrencyClass::PlainLoad,
            CrossHartStackFrameScenario::PushWithPlainByteLoad,
        ) | (
            StackFrameSequenceOperation::Pop,
            MemoryConcurrencyClass::PlainStore,
            CrossHartStackFrameScenario::PopWithPlainByteStore,
        )
    )
}

/// Couple an original CM.PUSH/CM.POP implicit frame access to one original
/// typed byte access on another hart. The stack target keeps its generated
/// aligned SP and complete safe frame; only the peer is relocated to a byte
/// that the register save/restore set actually touches. CM.POPRET/POPZ,
/// table-jump reads, and implicit shadow-stack instructions are not silently
/// substituted because their control-flow or platform-state contracts differ.
pub fn append_bounded_cross_hart_stack_frame_protocols_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    rng: &mut R,
) -> Result<(), RandomGenerationError> {
    let Some(stack_config) = &config.cross_hart_stack_frame_config else {
        return Ok(());
    };
    config.validate()?;
    random_config.validate()?;

    let mut candidate = program.clone();
    let mut reserved = candidate.plan.protected_sequence_indices.clone();
    let mut scheduled = Vec::with_capacity(stack_config.pair_count);
    while scheduled.len() < stack_config.pair_count {
        let mut cycle = stack_config.scenarios.clone();
        cycle.shuffle(rng);
        let remaining = stack_config.pair_count - scheduled.len();
        scheduled.extend(cycle.into_iter().take(remaining));
    }

    for (pair_index, scenario) in scheduled.into_iter().enumerate() {
        let protected = &reserved;
        let mut stack_targets = candidate
            .harts
            .iter()
            .enumerate()
            .flat_map(|(hart_id, hart)| {
                hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                    (!protected[hart_id].contains(&slot))
                        .then(|| stack_frame_target_info(sequence, random_config.isa_profile.xlen))
                        .flatten()
                        .map(|info| (hart_id, slot, info))
                })
            })
            .collect::<Vec<_>>();
        let mut peers = candidate
            .harts
            .iter()
            .enumerate()
            .flat_map(|(hart_id, hart)| {
                hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                    let class = sequence_concurrency_class(sequence)?;
                    let byte =
                        first_effective_address(sequence).is_some_and(|(_, width, _)| width == 1);
                    (!protected[hart_id].contains(&slot) && byte).then_some((hart_id, slot, class))
                })
            })
            .collect::<Vec<_>>();
        stack_targets.shuffle(rng);
        peers.shuffle(rng);
        let Some((stack_hart, stack_slot, stack_info, peer_hart, peer_slot)) = stack_targets
            .iter()
            .flat_map(|(stack_hart, stack_slot, stack_info)| {
                peers
                    .iter()
                    .filter_map(move |(peer_hart, peer_slot, peer_class)| {
                        (*stack_hart != *peer_hart
                            && stack_frame_scenario_matches(
                                stack_info.setup.operation,
                                *peer_class,
                                scenario,
                            ))
                        .then_some((
                            *stack_hart,
                            *stack_slot,
                            *stack_info,
                            *peer_hart,
                            *peer_slot,
                        ))
                    })
            })
            .next()
        else {
            return Err(RandomGenerationError::new(
                "cross-hart stack-frame protocol",
                format!(
                    "cannot realize stack-frame pair {}/{} for {scenario:?} without reusing protected slots, changing an opcode, or substituting pop-return/table-jump/shadow-stack state",
                    pair_index + 1,
                    stack_config.pair_count
                ),
            ));
        };
        let Some(relocated_peer) = relocate_sequence_to_effective_address(
            &candidate.harts[peer_hart][peer_slot],
            stack_info.active_byte_anchor_address,
        ) else {
            return Err(RandomGenerationError::new(
                "cross-hart stack-frame protocol",
                "selected byte peer cannot be relocated to the implicit stack-frame anchor",
            ));
        };
        candidate.harts[peer_hart][peer_slot] = relocated_peer;

        let stack_scratch = choose_rendezvous_scratch(
            &candidate.harts[stack_hart][stack_slot],
            random_config,
            rng,
        )?;
        let peer_scratch =
            choose_rendezvous_scratch(&candidate.harts[peer_hart][peer_slot], random_config, rng)?;
        let poll_budget = rng.random_range(config.poll_budget_range.0..=config.poll_budget_range.1);
        let (stack_prefix, peer_prefix) = build_bounded_target_rendezvous_prefixes(
            pair_index,
            rng.random(),
            poll_budget,
            stack_hart as u32,
            stack_scratch,
            peer_hart as u32,
            peer_scratch,
            random_config.isa_profile.xlen,
        )?;
        candidate.harts[stack_hart][stack_slot]
            .pre_instructions
            .splice(0..0, stack_prefix);
        candidate.harts[peer_hart][peer_slot]
            .pre_instructions
            .splice(0..0, peer_prefix);

        let original_stack_opcode = candidate.harts[stack_hart][stack_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart stack-frame protocol",
                    "selected stack target has no original typed opcode",
                )
            })?
            .to_string();
        let original_peer_opcode = candidate.harts[peer_hart][peer_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart stack-frame protocol",
                    "selected byte peer has no original typed opcode",
                )
            })?
            .to_string();

        reserved[stack_hart].insert(stack_slot);
        reserved[peer_hart].insert(peer_slot);
        candidate.plan.protected_sequence_indices[stack_hart].insert(stack_slot);
        candidate.plan.protected_sequence_indices[peer_hart].insert(peer_slot);
        candidate.plan.shared_base_address_sequence_indices[stack_hart].insert(stack_slot);
        candidate.plan.shared_base_address_sequence_indices[peer_hart].insert(peer_slot);
        candidate
            .plan
            .cross_hart_stack_frame_protocols
            .push(CrossHartStackFrameProtocolRecord {
                pair_index,
                scenario,
                stack_operation: stack_info.setup.operation,
                stack_hart_id: stack_hart as u32,
                stack_slot,
                original_typed_stack_opcode: original_stack_opcode,
                peer_hart_id: peer_hart as u32,
                peer_slot,
                original_typed_peer_opcode: original_peer_opcode,
                initial_stack_pointer: stack_info.initial_stack_pointer,
                stack_adjustment: stack_info.setup.stack_adjustment,
                register_count: stack_info.setup.register_count,
                register_word_bytes: stack_info.register_word_bytes,
                active_byte_anchor_address: stack_info.active_byte_anchor_address,
                poll_budget,
                stack_helper_registers: stack_scratch.registers(),
                peer_helper_registers: peer_scratch.registers(),
            });
    }
    candidate.plan.generator_loops_are_bounded = true;
    *program = candidate;
    Ok(())
}

/// Build an NTL+memory capsule without losing either typed target.  All setup
/// instructions for the local memory access execute before the hint; the hint
/// main instruction is then followed immediately by the memory main
/// instruction in the next typed slot.  A bounded launch rendezvous pairs that
/// access with an original plain access on another hart.
pub fn append_bounded_cross_hart_non_temporal_hint_protocols_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    rng: &mut R,
) -> Result<(), RandomGenerationError> {
    let Some(ntl_config) = &config.cross_hart_non_temporal_hint_config else {
        return Ok(());
    };
    config.validate()?;
    random_config.validate()?;

    let mut candidate = program.clone();
    let mut reserved = candidate.plan.protected_sequence_indices.clone();
    let mut scheduled = Vec::with_capacity(ntl_config.pair_count);
    while scheduled.len() < ntl_config.pair_count {
        let mut cycle = ntl_config.scenarios.clone();
        cycle.shuffle(rng);
        let remaining = ntl_config.pair_count - scheduled.len();
        scheduled.extend(cycle.into_iter().take(remaining));
    }

    for (pair_index, scenario) in scheduled.into_iter().enumerate() {
        let (local_class, peer_class) = match scenario {
            CrossHartNonTemporalHintScenario::HintedLoadWithPlainStore => (
                MemoryConcurrencyClass::PlainLoad,
                MemoryConcurrencyClass::PlainStore,
            ),
            CrossHartNonTemporalHintScenario::HintedStoreWithPlainLoad => (
                MemoryConcurrencyClass::PlainStore,
                MemoryConcurrencyClass::PlainLoad,
            ),
        };

        let protected = &reserved;
        let mut hints = candidate
            .harts
            .iter()
            .enumerate()
            .flat_map(|(hart_id, hart)| {
                hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                    (!protected[hart_id].contains(&slot)
                        && sequence.post_instructions.is_empty()
                        && sequence_concurrency_class(sequence)
                            == Some(MemoryConcurrencyClass::NonTemporalHint))
                    .then_some((hart_id, slot))
                })
            })
            .collect::<Vec<_>>();
        hints.shuffle(rng);

        let mut selection = None;
        'search: for (hinted_hart, source_hint_slot) in hints {
            let mut adjacent_windows = (0..candidate.harts[hinted_hart].len().saturating_sub(1))
                .filter(|slot| {
                    !protected[hinted_hart].contains(slot)
                        && !protected[hinted_hart].contains(&(slot + 1))
                })
                .collect::<Vec<_>>();
            adjacent_windows.shuffle(rng);
            let mut local_memories = candidate.harts[hinted_hart]
                .iter()
                .enumerate()
                .filter_map(|(slot, sequence)| {
                    (!protected[hinted_hart].contains(&slot)
                        && slot != source_hint_slot
                        && sequence_concurrency_class(sequence) == Some(local_class)
                        && first_effective_address(sequence).is_some())
                    .then_some(slot)
                })
                .collect::<Vec<_>>();
            local_memories.shuffle(rng);

            for source_memory_slot in local_memories {
                let Some((effective_address, _, _)) =
                    first_effective_address(&candidate.harts[hinted_hart][source_memory_slot])
                else {
                    continue;
                };
                let mut peers = candidate
                    .harts
                    .iter()
                    .enumerate()
                    .filter(|(hart_id, _)| *hart_id != hinted_hart)
                    .flat_map(|(hart_id, hart)| {
                        hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                            (!protected[hart_id].contains(&slot)
                                && sequence_concurrency_class(sequence) == Some(peer_class)
                                && first_effective_address(sequence).is_some())
                            .then_some((hart_id, slot))
                        })
                    })
                    .collect::<Vec<_>>();
                peers.shuffle(rng);

                for &capsule_hint_slot in &adjacent_windows {
                    let capsule_memory_slot = capsule_hint_slot + 1;
                    for (peer_hart, peer_slot) in peers.iter().copied() {
                        let Some(relocated_peer) = relocate_sequence_to_effective_address(
                            &candidate.harts[peer_hart][peer_slot],
                            effective_address,
                        ) else {
                            continue;
                        };
                        let Some((observed_address, peer_width, _)) =
                            first_effective_address(&relocated_peer)
                        else {
                            continue;
                        };
                        let range = random_config.memory_access_config.memory_base_address_range;
                        let Some(peer_end) =
                            observed_address.checked_add(u64::from(peer_width).saturating_sub(1))
                        else {
                            continue;
                        };
                        if observed_address < range.0 || peer_end > range.1 {
                            continue;
                        }
                        selection = Some((
                            hinted_hart,
                            source_hint_slot,
                            source_memory_slot,
                            capsule_hint_slot,
                            capsule_memory_slot,
                            peer_hart,
                            peer_slot,
                            effective_address,
                            relocated_peer,
                        ));
                        break 'search;
                    }
                }
            }
        }

        let Some((
            hinted_hart,
            source_hint_slot,
            source_memory_slot,
            hint_slot,
            hinted_memory_slot,
            peer_hart,
            peer_slot,
            effective_address,
            relocated_peer,
        )) = selection
        else {
            return Err(RandomGenerationError::new(
                "cross-hart non-temporal hint protocol",
                format!(
                    "cannot realize NTL pair {}/{} without reusing a protected slot, separating the hint from its explicit memory target, replacing an opcode, or substituting an unconfigured scenario",
                    pair_index + 1,
                    ntl_config.pair_count
                ),
            ));
        };

        let original_hint_opcode = candidate.harts[hinted_hart][source_hint_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart non-temporal hint protocol",
                    "selected NTL target has no original typed opcode",
                )
            })?
            .to_string();
        let original_memory_opcode = candidate.harts[hinted_hart][source_memory_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart non-temporal hint protocol",
                    "selected local memory target has no original typed opcode",
                )
            })?
            .to_string();
        let original_peer_opcode = candidate.harts[peer_hart][peer_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart non-temporal hint protocol",
                    "selected peer memory target has no original typed opcode",
                )
            })?
            .to_string();

        let mut current_memory_slot = source_memory_slot;
        if source_hint_slot != hint_slot {
            candidate.harts[hinted_hart].swap(source_hint_slot, hint_slot);
            if current_memory_slot == hint_slot {
                current_memory_slot = source_hint_slot;
            }
        }
        if current_memory_slot != hinted_memory_slot {
            candidate.harts[hinted_hart].swap(current_memory_slot, hinted_memory_slot);
        }
        candidate.harts[peer_hart][peer_slot] = relocated_peer;

        let memory_setup =
            std::mem::take(&mut candidate.harts[hinted_hart][hinted_memory_slot].pre_instructions);
        candidate.harts[hinted_hart][hint_slot]
            .pre_instructions
            .extend(memory_setup);
        if !candidate.harts[hinted_hart][hinted_memory_slot]
            .pre_instructions
            .is_empty()
            || !candidate.harts[hinted_hart][hint_slot]
                .post_instructions
                .is_empty()
        {
            return Err(RandomGenerationError::new(
                "cross-hart non-temporal hint protocol",
                "NTL adjacency construction left executable setup between the hint and memory targets",
            ));
        }

        let hinted_scratch = choose_rendezvous_scratch_for_sequences(
            &[
                &candidate.harts[hinted_hart][hint_slot],
                &candidate.harts[hinted_hart][hinted_memory_slot],
            ],
            random_config,
            rng,
        )?;
        let peer_scratch =
            choose_rendezvous_scratch(&candidate.harts[peer_hart][peer_slot], random_config, rng)?;
        let poll_budget = rng.random_range(config.poll_budget_range.0..=config.poll_budget_range.1);
        let (hinted_prefix, peer_prefix) = build_bounded_target_rendezvous_prefixes(
            pair_index,
            rng.random(),
            poll_budget,
            hinted_hart as u32,
            hinted_scratch,
            peer_hart as u32,
            peer_scratch,
            random_config.isa_profile.xlen,
        )?;
        candidate.harts[hinted_hart][hint_slot]
            .pre_instructions
            .splice(0..0, hinted_prefix);
        candidate.harts[peer_hart][peer_slot]
            .pre_instructions
            .splice(0..0, peer_prefix);

        for slot in [hint_slot, hinted_memory_slot] {
            reserved[hinted_hart].insert(slot);
            candidate.plan.protected_sequence_indices[hinted_hart].insert(slot);
        }
        reserved[peer_hart].insert(peer_slot);
        candidate.plan.protected_sequence_indices[peer_hart].insert(peer_slot);
        // The memory target's BaseAddress setup was deliberately moved before
        // the NTL target.  The shared physical mapping therefore belongs to
        // the hint slot that now owns that setup, not the immediately following
        // memory slot whose pre-instruction list must stay empty.
        candidate.plan.shared_base_address_sequence_indices[hinted_hart].insert(hint_slot);
        candidate.plan.shared_base_address_sequence_indices[peer_hart].insert(peer_slot);
        candidate.plan.cross_hart_non_temporal_hint_protocols.push(
            CrossHartNonTemporalHintProtocolRecord {
                pair_index,
                scenario,
                hinted_hart_id: hinted_hart as u32,
                hint_slot,
                original_typed_hint_opcode: original_hint_opcode,
                hinted_memory_slot,
                original_typed_memory_opcode: original_memory_opcode,
                peer_hart_id: peer_hart as u32,
                peer_slot,
                original_typed_peer_opcode: original_peer_opcode,
                effective_address,
                poll_budget,
                hinted_helper_registers: hinted_scratch.registers(),
                peer_helper_registers: peer_scratch.registers(),
            },
        );
    }

    candidate.plan.generator_loops_are_bounded = true;
    *program = candidate;
    Ok(())
}

fn table_jump_continuation_label(
    sequence: &InstructionSequence<RiscvInstruction>,
) -> Option<String> {
    let target = sequence.pre_instructions.iter().find_map(|instruction| {
        let RiscvInstruction::Pseudo(PseudoInstruction::SymbolAddress { symbol, .. }) = instruction
        else {
            return None;
        };
        symbol
            .starts_with(".Lriscv_jvt_target_")
            .then(|| symbol.clone())
    })?;
    sequence
        .post_instructions
        .iter()
        .any(|instruction| {
            matches!(
                instruction,
                RiscvInstruction::Pseudo(PseudoInstruction::Label { name }) if name == &target
            )
        })
        .then_some(target)
}

fn table_jump_writer_operands(
    sequence: &InstructionSequence<RiscvInstruction>,
    entry_width_bytes: u16,
) -> Option<(u8, u8, i64)> {
    if sequence_concurrency_class(sequence) != Some(MemoryConcurrencyClass::PlainStore) {
        return None;
    }
    let memory_operands = sequence.instruction.memory_operands();
    let [memory] = memory_operands.as_slice() else {
        return None;
    };
    if memory.fixed_base.is_some()
        || memory.access
            != (RuntimeMemoryAccess::Fixed {
                bytes: entry_width_bytes,
            })
    {
        return None;
    }
    let base_register = memory.base_register.as_ref()?.register;
    if base_register.bank != RegisterBank::Integer || base_register.physical_number == 0 {
        return None;
    }
    let mut data_registers = sequence
        .instruction
        .register_operands()
        .into_iter()
        .filter(|operand| {
            operand.usage == RuntimeOperandUsage::Source
                && operand.register.bank == RegisterBank::Integer
                && operand.register.physical_number != base_register.physical_number
        })
        .map(|operand| operand.register.physical_number)
        .collect::<Vec<_>>();
    data_registers.sort_unstable();
    data_registers.dedup();
    let [data_register] = data_registers.as_slice() else {
        return None;
    };
    (*data_register != 0).then_some((
        base_register.physical_number,
        *data_register,
        memory.offset_value.unwrap_or(0),
    ))
}

/// Couple an original typed `cm.jt`/`cm.jalt` with an original typed
/// XLEN-wide integer store on another hart.  The inline JVT initially points
/// at one safe trampoline; the store may replace that entry with a second
/// safe trampoline.  Both converge on the continuation already owned by the
/// table-jump capsule.  Publication and the executor's local FENCE.I are
/// finite, and timeout selects the initial entry instead of waiting forever.
///
/// The helper is deliberately strict: it requires exact Zicsr/Zifencei
/// capabilities, a writable JVT contract, writable shared inline text, a
/// naturally aligned XLEN-wide original store, and distinct existing base and
/// data operands.  It never inserts an extension, changes an opcode, changes
/// an encoded operand, or substitutes a narrower store.
pub fn append_bounded_cross_hart_table_jump_protocols_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    capabilities: MultihartIsaCapabilities,
    rng: &mut R,
) -> Result<(), RandomGenerationError> {
    let Some(table_jump_config) = &config.cross_hart_table_jump_config else {
        return Ok(());
    };
    config.validate()?;
    random_config.validate()?;
    config.validate_hart_count(program.harts.len() as u32)?;
    if capabilities.xlen != random_config.isa_profile.xlen {
        return Err(RandomGenerationError::new(
            "cross-hart table-jump protocol",
            format!(
                "capability XLEN {:?} does not match random-generation XLEN {:?}",
                capabilities.xlen, random_config.isa_profile.xlen
            ),
        ));
    }
    if !capabilities.zicsr || !capabilities.zifencei {
        return Err(RandomGenerationError::new(
            "cross-hart table-jump protocol",
            format!(
                "PeerRewritesSelectedEntry requires exact Zicsr and Zifencei capabilities (zicsr={}, zifencei={})",
                capabilities.zicsr, capabilities.zifencei
            ),
        ));
    }
    if !random_config.table_jump_config.jvt_writable {
        return Err(RandomGenerationError::new(
            "cross-hart table-jump protocol",
            "table_jump_config.jvt_writable=true is required; a read-only or WARL-rejected JVT cannot be repaired by the generator",
        ));
    }

    let entry_width_bytes = u16::from(random_config.xlen_bits() / 8);
    let mut candidate = program.clone();
    let mut reserved = candidate.plan.protected_sequence_indices.clone();
    let mut scheduled = Vec::with_capacity(table_jump_config.pair_count);
    while scheduled.len() < table_jump_config.pair_count {
        let mut cycle = table_jump_config.scenarios.clone();
        cycle.shuffle(rng);
        let remaining = table_jump_config.pair_count - scheduled.len();
        scheduled.extend(cycle.into_iter().take(remaining));
    }

    for (pair_index, scenario) in scheduled.into_iter().enumerate() {
        let mut executors = candidate
            .harts
            .iter()
            .enumerate()
            .flat_map(|(hart_id, hart)| {
                let reserved = &reserved;
                hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                    if reserved[hart_id].contains(&slot) {
                        return None;
                    }
                    let table_index = sequence.instruction.sequence_table_jump_index()?;
                    let continuation = table_jump_continuation_label(sequence)?;
                    Some((hart_id, slot, table_index, continuation))
                })
            })
            .collect::<Vec<_>>();
        executors.shuffle(rng);

        let mut selection = None;
        'executor: for (executor_hart, table_jump_slot, table_index, continuation) in executors {
            let mut writers = candidate
                .harts
                .iter()
                .enumerate()
                .filter(|(hart_id, _)| *hart_id != executor_hart)
                .flat_map(|(hart_id, hart)| {
                    let reserved = &reserved;
                    hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                        (!reserved[hart_id].contains(&slot))
                            .then(|| {
                                table_jump_writer_operands(sequence, entry_width_bytes)
                                    .map(|operands| (hart_id, slot, operands))
                            })
                            .flatten()
                    })
                })
                .collect::<Vec<_>>();
            writers.shuffle(rng);
            if let Some((writer_hart, writer_slot, (base, data, offset))) =
                writers.into_iter().next()
            {
                selection = Some((
                    executor_hart,
                    table_jump_slot,
                    table_index,
                    continuation,
                    writer_hart,
                    writer_slot,
                    base,
                    data,
                    offset,
                ));
                break 'executor;
            }
        }
        let Some((
            executor_hart,
            table_jump_slot,
            table_index,
            continuation_label,
            writer_hart,
            writer_slot,
            writer_base_register,
            writer_data_register,
            writer_offset,
        )) = selection
        else {
            return Err(RandomGenerationError::new(
                "cross-hart table-jump protocol",
                format!(
                    "cannot realize JVT pair {}/{} with an unprotected original typed cm.jt/cm.jalt and an unprotected XLEN-wide integer plain store on a distinct hart; no target, width, operand, or opcode was substituted",
                    pair_index + 1,
                    table_jump_config.pair_count
                ),
            ));
        };

        let table_jump_opcode = candidate.harts[executor_hart][table_jump_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart table-jump protocol",
                    "selected table jump has no original typed opcode",
                )
            })?
            .to_string();
        let writer_opcode = candidate.harts[writer_hart][writer_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart table-jump protocol",
                    "selected JVT writer has no original typed opcode",
                )
            })?
            .to_string();
        let executor_scratch = choose_rendezvous_scratch(
            &candidate.harts[executor_hart][table_jump_slot],
            random_config,
            rng,
        )?;
        let writer_scratch = choose_rendezvous_scratch(
            &candidate.harts[writer_hart][writer_slot],
            random_config,
            rng,
        )?;
        let poll_budget = rng.random_range(config.poll_budget_range.0..=config.poll_budget_range.1);
        let nonce = rng.random::<u64>();
        let prefix = format!(".Lriscv_cross_jvt_{nonce:016x}_{pair_index}");
        let ready_label = format!("{prefix}_ready");
        let table_label = format!("{prefix}_table");
        let table_entry_label = format!("{prefix}_entry_{table_index}");
        let after_data_label = format!("{prefix}_after_data");
        let wait_label = format!("{prefix}_wait");
        let execute_label = format!("{prefix}_execute");
        let initial_trampoline_label = format!("{prefix}_initial");
        let replacement_trampoline_label = format!("{prefix}_replacement");
        let after_trampolines_label = format!("{prefix}_after_trampolines");
        let register = |number: u8| {
            IntegerRegister::new(number).map_err(|error| {
                RandomGenerationError::new(
                    "cross-hart table-jump protocol",
                    format!("invalid helper x{number}: {error}"),
                )
            })
        };
        let pseudo = |instruction| RiscvInstruction::Pseudo(instruction);
        let label = |name: &str| {
            pseudo(PseudoInstruction::Label {
                name: name.to_string(),
            })
        };
        let jump = |name: &str| {
            pseudo(PseudoInstruction::Jump {
                label: name.to_string(),
            })
        };
        let lla = |rd: u8, name: &str| -> Result<_, RandomGenerationError> {
            Ok(pseudo(PseudoInstruction::LoadLabelAddress {
                rd: register(rd)?,
                label: name.to_string(),
            }))
        };
        let bnez = |rs: u8, name: &str| -> Result<_, RandomGenerationError> {
            Ok(pseudo(PseudoInstruction::BranchNotZero {
                rs: register(rs)?,
                label: name.to_string(),
            }))
        };
        let zero_fill_bytes = u32::from(table_index)
            .checked_mul(u32::from(entry_width_bytes))
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart table-jump protocol",
                    "selected JVT entry offset overflowed",
                )
            })?;

        let mut executor_prefix = vec![
            jump(&after_data_label),
            pseudo(PseudoInstruction::Align { bytes: 64 }),
            label(&table_label),
        ];
        if zero_fill_bytes != 0 {
            executor_prefix.push(pseudo(PseudoInstruction::ZeroFill {
                bytes: zero_fill_bytes,
            }));
        }
        executor_prefix.extend([
            label(&table_entry_label),
            pseudo(PseudoInstruction::SymbolAddress {
                symbol: initial_trampoline_label.clone(),
                xlen: random_config.isa_profile.xlen,
            }),
            pseudo(PseudoInstruction::Align { bytes: 4 }),
            label(&ready_label),
            pseudo(PseudoInstruction::ZeroFill { bytes: 4 }),
            label(&after_data_label),
            protocol_li(
                executor_scratch.counter,
                u64::from(poll_budget),
                LoadImmediatePurpose::Generic,
                random_config.isa_profile.xlen,
            )?,
            label(&wait_label),
            lla(executor_scratch.address, &ready_label)?,
            protocol_decode(
                &format!(
                    "lw x{}, 0(x{})",
                    executor_scratch.loaded, executor_scratch.address
                ),
                random_config.isa_profile.xlen,
                "cross-hart table-jump protocol",
            )?,
            bnez(executor_scratch.loaded, &execute_label)?,
            protocol_decode(
                &format!(
                    "addi x{}, x{}, -1",
                    executor_scratch.counter, executor_scratch.counter
                ),
                random_config.isa_profile.xlen,
                "cross-hart table-jump protocol",
            )?,
            bnez(executor_scratch.counter, &wait_label)?,
            label(&execute_label),
            protocol_decode(
                "fence rw, rw",
                random_config.isa_profile.xlen,
                "cross-hart table-jump protocol",
            )?,
            protocol_decode(
                "fence.i",
                random_config.isa_profile.xlen,
                "cross-hart table-jump protocol",
            )?,
            lla(executor_scratch.address, &table_label)?,
            protocol_decode(
                &format!("csrrw x0, jvt, x{}", executor_scratch.address),
                random_config.isa_profile.xlen,
                "cross-hart table-jump protocol",
            )?,
        ]);

        let writer_base_expression = if writer_offset == 0 {
            table_entry_label.clone()
        } else if writer_offset > 0 {
            format!("{table_entry_label}-{writer_offset}")
        } else {
            format!("{table_entry_label}+{}", writer_offset.unsigned_abs())
        };
        let writer_prefix = vec![
            lla(writer_data_register, &replacement_trampoline_label)?,
            lla(writer_base_register, &writer_base_expression)?,
        ];
        let writer_suffix = vec![
            protocol_decode(
                "fence rw, rw",
                random_config.isa_profile.xlen,
                "cross-hart table-jump protocol",
            )?,
            lla(writer_scratch.address, &ready_label)?,
            protocol_li(
                writer_scratch.signal,
                1,
                LoadImmediatePurpose::Generic,
                random_config.isa_profile.xlen,
            )?,
            protocol_decode(
                &format!(
                    "sw x{}, 0(x{})",
                    writer_scratch.signal, writer_scratch.address
                ),
                random_config.isa_profile.xlen,
                "cross-hart table-jump protocol",
            )?,
            protocol_decode(
                "fence rw, rw",
                random_config.isa_profile.xlen,
                "cross-hart table-jump protocol",
            )?,
        ];
        let executor_suffix = vec![
            jump(&after_trampolines_label),
            label(&initial_trampoline_label),
            jump(&continuation_label),
            label(&replacement_trampoline_label),
            jump(&continuation_label),
            label(&after_trampolines_label),
        ];

        let (executor_stream, writer_stream) =
            two_mut(&mut candidate.harts, executor_hart, writer_hart);
        executor_stream[table_jump_slot]
            .pre_instructions
            .extend(executor_prefix);
        executor_stream[table_jump_slot]
            .post_instructions
            .extend(executor_suffix);
        writer_stream[writer_slot]
            .pre_instructions
            .extend(writer_prefix);
        writer_stream[writer_slot]
            .post_instructions
            .splice(0..0, writer_suffix);

        reserved[executor_hart].insert(table_jump_slot);
        reserved[writer_hart].insert(writer_slot);
        candidate.plan.protected_sequence_indices[executor_hart].insert(table_jump_slot);
        candidate.plan.protected_sequence_indices[writer_hart].insert(writer_slot);
        candidate
            .plan
            .cross_hart_table_jump_protocols
            .push(CrossHartTableJumpProtocolRecord {
                pair_index,
                scenario,
                executor_hart_id: executor_hart as u32,
                table_jump_slot,
                original_typed_table_jump_opcode: table_jump_opcode.clone(),
                table_index,
                link_register: u8::from(table_jump_opcode == "cm.jalt"),
                writer_hart_id: writer_hart as u32,
                writer_slot,
                original_typed_writer_opcode: writer_opcode,
                writer_access_width_bytes: entry_width_bytes,
                writer_base_register,
                writer_data_register,
                writer_offset,
                entry_width_bytes,
                poll_budget,
                ready_label,
                table_label,
                table_entry_label,
                initial_trampoline_label,
                replacement_trampoline_label,
                continuation_label,
                executor_helper_registers: executor_scratch.registers(),
                writer_helper_registers: writer_scratch.registers(),
            });
    }

    candidate.plan.generator_loops_are_bounded = true;
    *program = candidate;
    Ok(())
}

#[derive(Debug, Clone)]
struct PreparedShadowStackTarget {
    sequence: InstructionSequence<RiscvInstruction>,
    stack_slot_label: String,
    stack_top_label: String,
    root_page_table_label: String,
    intermediate_page_table_label: Option<String>,
    leaf_page_table_label: String,
    companion_opcode: Option<String>,
    state_helper_registers: Vec<u8>,
    access_width_bytes: u16,
    active_supervisor_mode: bool,
}

fn shadow_stack_target_info(
    sequence: &InstructionSequence<RiscvInstruction>,
    xlen_word_bytes: u8,
) -> Option<(CrossHartShadowStackScenario, u16, Option<u8>)> {
    let opcode = sequence.instruction.sequence_catalog_instruction_name()?;
    match opcode {
        // The current Unified DB represents the unrestricted spelling as
        // `sspush`/`sspopchk` and carries x1/x5 in the typed operand.  Keep
        // the historical suffixed names accepted for old serialized test
        // cases, and include the compressed fixed-link forms as well.
        "sspush" | "sspush.x1" | "sspush.x5" => Some((
            CrossHartShadowStackScenario::PrivatePushPopIsolation,
            u16::from(xlen_word_bytes),
            shadow_stack_link_register(sequence, opcode),
        )),
        "sspopchk" | "sspopchk.x1" | "sspopchk.x5" => Some((
            CrossHartShadowStackScenario::PrivatePushPopIsolation,
            u16::from(xlen_word_bytes),
            shadow_stack_link_register(sequence, opcode),
        )),
        "c.sspush" => Some((
            CrossHartShadowStackScenario::PrivatePushPopIsolation,
            u16::from(xlen_word_bytes),
            Some(1),
        )),
        "c.sspopchk" => Some((
            CrossHartShadowStackScenario::PrivatePushPopIsolation,
            u16::from(xlen_word_bytes),
            Some(5),
        )),
        "ssrdp" => Some((
            CrossHartShadowStackScenario::PrivateSspReadIsolation,
            0,
            None,
        )),
        "ssamoswap.w" | "ssamoswap.d" => {
            let memory = sequence.instruction.memory_operands().into_iter().next()?;
            let RuntimeMemoryAccess::Fixed { bytes } = memory.access else {
                return None;
            };
            Some((
                CrossHartShadowStackScenario::PrivateAtomicSwapIsolation,
                bytes,
                None,
            ))
        }
        _ => None,
    }
}

/// Recover the fixed x1/x5 link operand from a typed, non-compressed shadow
/// stack instruction.  The catalog name intentionally does not encode the
/// selected register, so use the original typed assembly only as a read-only
/// projection; the opcode and operand remain unchanged in the generated
/// target record.
fn shadow_stack_link_register(
    sequence: &InstructionSequence<RiscvInstruction>,
    opcode: &str,
) -> Option<u8> {
    match opcode {
        "sspush.x1" | "sspopchk.x1" => Some(1),
        "sspush.x5" | "sspopchk.x5" => Some(5),
        "sspush" | "sspopchk" => sequence
            .instruction
            .encode_asm()
            .split_whitespace()
            .last()
            .and_then(|operand| operand.strip_prefix('x'))
            .and_then(|value| value.parse::<u8>().ok())
            .filter(|value| matches!(value, 1 | 5)),
        _ => None,
    }
}

fn choose_shadow_stack_state_helpers<R: rand::Rng>(
    sequence: &InstructionSequence<RiscvInstruction>,
    additionally_excluded: &[u8],
    count: usize,
    config: &RandomConfig,
    rng: &mut R,
) -> Result<Vec<u8>, RandomGenerationError> {
    let mut used = sequence_registers(sequence)
        .into_iter()
        .filter(|register| register.bank == RegisterBank::Integer)
        .map(|register| register.physical_number)
        .collect::<HashSet<_>>();
    used.extend(additionally_excluded.iter().copied());
    let mut available = (config
        .register_operand_config
        .integer_register_number_range
        .0
        ..=config
            .register_operand_config
            .integer_register_number_range
            .1)
        .filter(|register| {
            *register != 0
                && config.integer_register_is_comparable(*register)
                && !used.contains(register)
        })
        .collect::<Vec<_>>();
    available.shuffle(rng);
    if available.len() < count {
        return Err(RandomGenerationError::new(
            "cross-hart shadow-stack protocol",
            format!(
                "active shadow-stack capsule needs {count} comparable state helpers outside the complete target/rendezvous footprint, found {}",
                available.len()
            ),
        ));
    }
    available.truncate(count);
    Ok(available)
}

#[allow(clippy::too_many_arguments)]
fn prepare_private_shadow_stack_target(
    mut sequence: InstructionSequence<RiscvInstruction>,
    scenario: CrossHartShadowStackScenario,
    access_width_bytes: u16,
    fixed_link_register: Option<u8>,
    state_helper_registers: Vec<u8>,
    random_config: &RandomConfig,
    virtual_alias_offset_bytes: u64,
    pair_index: usize,
    hart_id: usize,
    nonce: u64,
) -> Result<PreparedShadowStackTarget, RandomGenerationError> {
    let opcode = sequence
        .instruction
        .sequence_catalog_instruction_name()
        .ok_or_else(|| {
            RandomGenerationError::new(
                "cross-hart shadow-stack protocol",
                "selected shadow-stack target has no original typed opcode",
            )
        })?
        .to_string();
    let xlen_word_bytes = random_config.xlen_bits() / 8;
    let object_width = if access_width_bytes == 0 {
        u16::from(xlen_word_bytes)
    } else {
        access_width_bytes
    };
    let prefix = format!(".Lriscv_shadow_{nonce:016x}_{pair_index}_h{hart_id}");
    let stack_slot_label = format!("{prefix}_slot");
    let stack_top_label = format!("{prefix}_top");
    let root_page_table_label = format!("{prefix}_root_pt");
    let intermediate_page_table_label = random_config
        .is_rv64()
        .then(|| format!("{prefix}_middle_pt"));
    let leaf_page_table_label = format!("{prefix}_leaf_pt");
    let after_data_label = format!("{prefix}_after_data");
    let supervisor_label = format!("{prefix}_supervisor");
    let trap_label = format!("{prefix}_trap");
    let resume_label = format!("{prefix}_resume");
    let register = |number: u8| {
        IntegerRegister::new(number).map_err(|error| {
            RandomGenerationError::new(
                "cross-hart shadow-stack protocol",
                format!("invalid helper x{number}: {error}"),
            )
        })
    };
    let pseudo = |instruction| RiscvInstruction::Pseudo(instruction);
    let label = |name: &str| {
        pseudo(PseudoInstruction::Label {
            name: name.to_string(),
        })
    };
    let jump = |name: &str| {
        pseudo(PseudoInstruction::Jump {
            label: name.to_string(),
        })
    };
    let lla = |rd: u8, name: &str| -> Result<_, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::LoadLabelAddress {
            rd: register(rd)?,
            label: name.to_string(),
        }))
    };

    const PAGE_BYTES: u32 = 4096;
    sequence.pre_instructions.extend([
        jump(&after_data_label),
        pseudo(PseudoInstruction::Align { bytes: PAGE_BYTES }),
        label(&stack_slot_label),
        pseudo(PseudoInstruction::ZeroFill {
            bytes: u32::from(object_width),
        }),
        label(&stack_top_label),
        pseudo(PseudoInstruction::ZeroFill {
            bytes: PAGE_BYTES - u32::from(object_width),
        }),
        label(&root_page_table_label),
        pseudo(PseudoInstruction::ZeroFill { bytes: PAGE_BYTES }),
    ]);
    if let Some(intermediate) = &intermediate_page_table_label {
        sequence.pre_instructions.extend([
            label(intermediate),
            pseudo(PseudoInstruction::ZeroFill { bytes: PAGE_BYTES }),
        ]);
    }
    sequence.pre_instructions.extend([
        label(&leaf_page_table_label),
        pseudo(PseudoInstruction::ZeroFill { bytes: PAGE_BYTES }),
        label(&after_data_label),
    ]);

    let [
        saved_mstatus,
        saved_mtvec,
        saved_medeleg,
        saved_mepc,
        saved_mcause,
        saved_mtval,
        saved_menvcfg,
        saved_ssp,
        saved_satp,
        temporary,
        scratch_address,
        scratch_value,
    ] = state_helper_registers.as_slice()
    else {
        return Err(RandomGenerationError::new(
            "cross-hart shadow-stack protocol",
            format!(
                "active {opcode} capsule requires exactly twelve state helper registers, got {}",
                state_helper_registers.len()
            ),
        ));
    };
    let decode = |assembly: &str| {
        protocol_decode(
            assembly,
            random_config.isa_profile.xlen,
            "cross-hart shadow-stack protocol",
        )
    };
    let entry_index_mask = if random_config.is_rv32() { 1023 } else { 511 };
    let entry_shift = if random_config.is_rv32() { 2 } else { 3 };
    let root_shift = if random_config.is_rv32() { 22 } else { 30 };
    let leaf_shift = 12;
    let entry_store = if random_config.is_rv32() { "sw" } else { "sd" };
    let satp_mode = if random_config.is_rv32() {
        1_u64 << 31
    } else {
        8_u64 << 60
    };

    let mut setup = vec![
        decode(&format!("csrrci x{saved_mstatus}, mstatus, 8"))?,
        decode(&format!("csrrs x{saved_mtvec}, mtvec, x0"))?,
        decode(&format!("csrrs x{saved_medeleg}, medeleg, x0"))?,
        decode(&format!("csrrs x{saved_mepc}, mepc, x0"))?,
        decode(&format!("csrrs x{saved_mcause}, mcause, x0"))?,
        decode(&format!("csrrs x{saved_mtval}, mtval, x0"))?,
        decode(&format!("csrrs x{saved_satp}, satp, x0"))?,
        protocol_li(
            *temporary,
            8,
            LoadImmediatePurpose::CsrValue,
            random_config.isa_profile.xlen,
        )?,
        decode(&format!("csrrs x{saved_menvcfg}, menvcfg, x{temporary}"))?,
    ];

    // Map the program's root region as an identity leaf so the temporary
    // S-mode capsule can continue fetching code after SATP is installed.
    setup.extend([
        lla(*temporary, &root_page_table_label)?,
        lla(*scratch_address, &supervisor_label)?,
        decode(&format!(
            "srli x{scratch_value}, x{scratch_address}, {root_shift}"
        ))?,
        decode(&format!(
            "andi x{scratch_value}, x{scratch_value}, {entry_index_mask}"
        ))?,
        decode(&format!(
            "slli x{scratch_value}, x{scratch_value}, {entry_shift}"
        ))?,
        decode(&format!("add x{temporary}, x{temporary}, x{scratch_value}"))?,
        decode(&format!(
            "srli x{scratch_value}, x{scratch_address}, {root_shift}"
        ))?,
        decode(&format!(
            "slli x{scratch_value}, x{scratch_value}, {}",
            root_shift - 2
        ))?,
        decode(&format!("ori x{scratch_value}, x{scratch_value}, 207"))?,
        decode(&format!("{entry_store} x{scratch_value}, 0(x{temporary})"))?,
    ]);

    // Build a second root-table path for a virtual alias of the private
    // physical backing page.  Only that leaf has the shadow-stack PTE shape
    // V=1,R=0,W=1,X=0,A=1,D=1 (0xc5).
    setup.extend([
        lla(*scratch_address, &stack_slot_label)?,
        protocol_li(
            *scratch_value,
            virtual_alias_offset_bytes,
            LoadImmediatePurpose::Generic,
            random_config.isa_profile.xlen,
        )?,
        decode(&format!(
            "add x{scratch_address}, x{scratch_address}, x{scratch_value}"
        ))?,
        lla(*temporary, &root_page_table_label)?,
        decode(&format!(
            "srli x{scratch_value}, x{scratch_address}, {root_shift}"
        ))?,
        decode(&format!(
            "andi x{scratch_value}, x{scratch_value}, {entry_index_mask}"
        ))?,
        decode(&format!(
            "slli x{scratch_value}, x{scratch_value}, {entry_shift}"
        ))?,
        decode(&format!("add x{temporary}, x{temporary}, x{scratch_value}"))?,
        lla(
            *scratch_value,
            intermediate_page_table_label
                .as_deref()
                .unwrap_or(&leaf_page_table_label),
        )?,
        decode(&format!("srli x{scratch_value}, x{scratch_value}, 2"))?,
        decode(&format!("ori x{scratch_value}, x{scratch_value}, 1"))?,
        decode(&format!("{entry_store} x{scratch_value}, 0(x{temporary})"))?,
    ]);
    if let Some(intermediate) = &intermediate_page_table_label {
        setup.extend([
            lla(*temporary, intermediate)?,
            decode(&format!("srli x{scratch_value}, x{scratch_address}, 21"))?,
            decode(&format!("andi x{scratch_value}, x{scratch_value}, 511"))?,
            decode(&format!("slli x{scratch_value}, x{scratch_value}, 3"))?,
            decode(&format!("add x{temporary}, x{temporary}, x{scratch_value}"))?,
            lla(*scratch_value, &leaf_page_table_label)?,
            decode(&format!("srli x{scratch_value}, x{scratch_value}, 2"))?,
            decode(&format!("ori x{scratch_value}, x{scratch_value}, 1"))?,
            decode(&format!("sd x{scratch_value}, 0(x{temporary})"))?,
        ]);
    }
    setup.extend([
        lla(*temporary, &leaf_page_table_label)?,
        decode(&format!(
            "srli x{scratch_value}, x{scratch_address}, {leaf_shift}"
        ))?,
        decode(&format!(
            "andi x{scratch_value}, x{scratch_value}, {entry_index_mask}"
        ))?,
        decode(&format!(
            "slli x{scratch_value}, x{scratch_value}, {entry_shift}"
        ))?,
        decode(&format!("add x{temporary}, x{temporary}, x{scratch_value}"))?,
        lla(*scratch_value, &stack_slot_label)?,
        decode(&format!("srli x{scratch_value}, x{scratch_value}, 2"))?,
        decode(&format!("ori x{scratch_value}, x{scratch_value}, 197"))?,
        decode(&format!("{entry_store} x{scratch_value}, 0(x{temporary})"))?,
        lla(*temporary, &stack_top_label)?,
        protocol_li(
            *scratch_value,
            virtual_alias_offset_bytes,
            LoadImmediatePurpose::Generic,
            random_config.isa_profile.xlen,
        )?,
        decode(&format!("add x{temporary}, x{temporary}, x{scratch_value}"))?,
        decode(&format!("csrrw x{saved_ssp}, ssp, x{temporary}"))?,
    ]);

    if scenario == CrossHartShadowStackScenario::PrivateAtomicSwapIsolation {
        let memory = sequence
            .instruction
            .memory_operands()
            .into_iter()
            .next()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart shadow-stack protocol",
                    "SSAMOSWAP target exposes no typed memory operand",
                )
            })?;
        let base = memory.base_register.as_ref().ok_or_else(|| {
            RandomGenerationError::new(
                "cross-hart shadow-stack protocol",
                "SSAMOSWAP target exposes no writable base register",
            )
        })?;
        if base.register.bank != RegisterBank::Integer || base.register.physical_number == 0 {
            return Err(RandomGenerationError::new(
                "cross-hart shadow-stack protocol",
                "SSAMOSWAP target requires a nonzero integer base register",
            ));
        }
        setup.extend([
            lla(base.register.physical_number, &stack_slot_label)?,
            protocol_li(
                *scratch_value,
                virtual_alias_offset_bytes,
                LoadImmediatePurpose::Generic,
                random_config.isa_profile.xlen,
            )?,
            decode(&format!(
                "add x{}, x{}, x{scratch_value}",
                base.register.physical_number, base.register.physical_number
            ))?,
        ]);
        let offset = memory.offset_value.unwrap_or(0);
        if offset != 0 {
            setup.push(protocol_li(
                *scratch_value,
                offset.unsigned_abs(),
                LoadImmediatePurpose::Generic,
                random_config.isa_profile.xlen,
            )?);
            let operation = if offset > 0 { "sub" } else { "add" };
            setup.push(decode(&format!(
                "{operation} x{}, x{}, x{scratch_value}",
                base.register.physical_number, base.register.physical_number
            ))?);
        }
    }

    setup.extend([
        lla(*temporary, &trap_label)?,
        decode(&format!("csrrw x0, mtvec, x{temporary}"))?,
        decode("csrrw x0, medeleg, x0")?,
        lla(*temporary, &root_page_table_label)?,
        decode(&format!("srli x{temporary}, x{temporary}, 12"))?,
        protocol_li(
            *scratch_value,
            satp_mode,
            LoadImmediatePurpose::CsrValue,
            random_config.isa_profile.xlen,
        )?,
        decode(&format!("or x{temporary}, x{temporary}, x{scratch_value}"))?,
        decode(&format!("csrrw x0, satp, x{temporary}"))?,
        decode("sfence.vma x0, x0")?,
        lla(*temporary, &supervisor_label)?,
        decode(&format!("csrrw x0, mepc, x{temporary}"))?,
        protocol_li(
            *temporary,
            0x800,
            LoadImmediatePurpose::CsrValue,
            random_config.isa_profile.xlen,
        )?,
        decode(&format!("csrrw x0, mstatus, x{temporary}"))?,
        decode("mret")?,
        decode("ebreak")?,
        pseudo(PseudoInstruction::Align { bytes: 4 }),
        label(&supervisor_label),
    ]);
    sequence.pre_instructions.extend(setup);

    let is_pop_check = matches!(
        opcode.as_str(),
        "sspopchk" | "sspopchk.x1" | "sspopchk.x5" | "c.sspopchk"
    );
    let is_push = matches!(
        opcode.as_str(),
        "sspush" | "sspush.x1" | "sspush.x5" | "c.sspush"
    );
    let companion_opcode = if is_pop_check {
        let link = fixed_link_register.ok_or_else(|| {
            RandomGenerationError::new(
                "cross-hart shadow-stack protocol",
                "SSPOPCHK target has no fixed link-register metadata",
            )
        })?;
        let companion = format!("sspush x{link}");
        sequence.pre_instructions.push(decode(&companion)?);
        Some(companion)
    } else if is_push {
        fixed_link_register.map(|link| format!("sspopchk x{link}"))
    } else {
        None
    };

    let mut capsule_post = Vec::new();
    if is_push {
        capsule_post.push(decode(companion_opcode.as_deref().ok_or_else(|| {
            RandomGenerationError::new(
                "cross-hart shadow-stack protocol",
                "SSPUSH target has no matching pop-check companion",
            )
        })?)?);
    }
    capsule_post.extend([
        decode("ecall")?,
        decode("ebreak")?,
        pseudo(PseudoInstruction::Align { bytes: 4 }),
        label(&trap_label),
        lla(*temporary, &resume_label)?,
        decode(&format!("csrrw x0, mepc, x{temporary}"))?,
        protocol_li(
            *temporary,
            0x1800,
            LoadImmediatePurpose::CsrValue,
            random_config.isa_profile.xlen,
        )?,
        decode(&format!("csrrw x0, mstatus, x{temporary}"))?,
        decode("mret")?,
        label(&resume_label),
        decode(&format!("csrrw x0, satp, x{saved_satp}"))?,
        decode("sfence.vma x0, x0")?,
        decode(&format!("csrrw x0, ssp, x{saved_ssp}"))?,
        decode(&format!("csrrw x0, menvcfg, x{saved_menvcfg}"))?,
        decode(&format!("csrrw x0, mtval, x{saved_mtval}"))?,
        decode(&format!("csrrw x0, mcause, x{saved_mcause}"))?,
        decode(&format!("csrrw x0, mepc, x{saved_mepc}"))?,
        decode(&format!("csrrw x0, medeleg, x{saved_medeleg}"))?,
        decode(&format!("csrrw x0, mtvec, x{saved_mtvec}"))?,
        decode(&format!("csrrw x0, mstatus, x{saved_mstatus}"))?,
    ]);
    sequence.post_instructions.splice(0..0, capsule_post);

    Ok(PreparedShadowStackTarget {
        sequence,
        stack_slot_label,
        stack_top_label,
        root_page_table_label,
        intermediate_page_table_label,
        leaf_page_table_label,
        companion_opcode,
        state_helper_registers,
        access_width_bytes,
        active_supervisor_mode: true,
    })
}

/// Attach finite two-hart launch rendezvous to pairs of original typed
/// shadow-stack instructions while giving each hart a distinct private `ssp`
/// and backing object.  Every target runs in an explicit temporary S-mode+SSE
/// capsule.  A private Sv32/Sv39 page-table path gives the backing page the
/// architectural shadow-stack PTE encoding while a root leaf identity-maps
/// the program region; the private direct-mode M trap then restores all state.
/// No generated loop is peer-dependent after its local countdown expires.
pub fn append_bounded_cross_hart_shadow_stack_protocols_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    capabilities: MultihartIsaCapabilities,
    rng: &mut R,
) -> Result<(), RandomGenerationError> {
    let Some(shadow_config) = &config.cross_hart_shadow_stack_config else {
        return Ok(());
    };
    config.validate()?;
    random_config.validate()?;
    config.validate_hart_count(program.harts.len() as u32)?;
    if capabilities.xlen != random_config.isa_profile.xlen {
        return Err(RandomGenerationError::new(
            "cross-hart shadow-stack protocol",
            "capability XLEN does not match the random-generation profile",
        ));
    }
    if !(capabilities.zicfiss && capabilities.zicsr && capabilities.zimop && capabilities.zaamo) {
        return Err(RandomGenerationError::new(
            "cross-hart shadow-stack protocol",
            format!(
                "shadow-stack protocols require exact Zicfiss+Zicsr+Zimop+Zaamo capabilities (zicfiss={}, zicsr={}, zimop={}, zaamo={})",
                capabilities.zicfiss, capabilities.zicsr, capabilities.zimop, capabilities.zaamo
            ),
        ));
    }
    if !capabilities.supervisor_mode {
        return Err(RandomGenerationError::new(
            "cross-hart shadow-stack protocol",
            "active shadow-stack protocols require exact Supervisor-mode capability",
        ));
    }
    let xlen_word_bytes = random_config.xlen_bits() / 8;
    let expected_alias_offset = if random_config.is_rv32() {
        1_u64 << 22
    } else {
        1_u64 << 30
    };
    if shadow_config.virtual_alias_offset_bytes != expected_alias_offset {
        return Err(RandomGenerationError::new(
            "cross-hart shadow-stack protocol",
            format!(
                "RV{} requires virtual_alias_offset_bytes={expected_alias_offset} so the private page uses one distinct root entry; got {}",
                random_config.xlen_bits(),
                shadow_config.virtual_alias_offset_bytes
            ),
        ));
    }
    let mut candidate = program.clone();
    let mut reserved = candidate.plan.protected_sequence_indices.clone();
    let mut scheduled = Vec::with_capacity(shadow_config.pair_count);
    while scheduled.len() < shadow_config.pair_count {
        let mut cycle = shadow_config.scenarios.clone();
        cycle.shuffle(rng);
        let remaining = shadow_config.pair_count - scheduled.len();
        scheduled.extend(cycle.into_iter().take(remaining));
    }

    for (pair_index, scenario) in scheduled.into_iter().enumerate() {
        let mut targets = candidate
            .harts
            .iter()
            .enumerate()
            .flat_map(|(hart_id, hart)| {
                let reserved = &reserved;
                hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                    if reserved[hart_id].contains(&slot) {
                        return None;
                    }
                    let (observed, width, fixed_link) =
                        shadow_stack_target_info(sequence, xlen_word_bytes)?;
                    (observed == scenario).then_some((hart_id, slot, width, fixed_link))
                })
            })
            .collect::<Vec<_>>();
        targets.shuffle(rng);
        let selection = targets.iter().find_map(|left| {
            targets
                .iter()
                .find(|right| left.0 != right.0)
                .map(|right| (*left, *right))
        });
        let Some(((hart_a, slot_a, width_a, fixed_a), (hart_b, slot_b, width_b, fixed_b))) =
            selection
        else {
            return Err(RandomGenerationError::new(
                "cross-hart shadow-stack protocol",
                format!(
                    "cannot realize shadow-stack pair {}/{} for {scenario:?} from two distinct harts without reusing a protected target or substituting another family",
                    pair_index + 1,
                    shadow_config.pair_count
                ),
            ));
        };

        let sequence_a = &candidate.harts[hart_a][slot_a];
        let sequence_b = &candidate.harts[hart_b][slot_b];
        let fixed_excluded_a = fixed_a.into_iter().collect::<Vec<_>>();
        let fixed_excluded_b = fixed_b.into_iter().collect::<Vec<_>>();
        let rendezvous_a = choose_rendezvous_scratch_for_sequences_excluding(
            &[sequence_a],
            &fixed_excluded_a,
            random_config,
            rng,
        )?;
        let rendezvous_b = choose_rendezvous_scratch_for_sequences_excluding(
            &[sequence_b],
            &fixed_excluded_b,
            random_config,
            rng,
        )?;
        let mut excluded_a = fixed_excluded_a;
        excluded_a.extend(rendezvous_a.registers());
        let mut excluded_b = fixed_excluded_b;
        excluded_b.extend(rendezvous_b.registers());
        let state_a =
            choose_shadow_stack_state_helpers(sequence_a, &excluded_a, 12, random_config, rng)?;
        let state_b =
            choose_shadow_stack_state_helpers(sequence_b, &excluded_b, 12, random_config, rng)?;
        let opcode_a = sequence_a
            .instruction
            .sequence_catalog_instruction_name()
            .expect("shadow-stack target was classified by typed opcode")
            .to_string();
        let opcode_b = sequence_b
            .instruction
            .sequence_catalog_instruction_name()
            .expect("shadow-stack target was classified by typed opcode")
            .to_string();
        let poll_budget = rng.random_range(config.poll_budget_range.0..=config.poll_budget_range.1);
        let nonce = rng.random::<u64>();
        let (launch_a, launch_b) = build_bounded_target_rendezvous_prefixes(
            pair_index,
            nonce,
            poll_budget,
            hart_a as u32,
            rendezvous_a,
            hart_b as u32,
            rendezvous_b,
            random_config.isa_profile.xlen,
        )?;
        let mut prepared_a = prepare_private_shadow_stack_target(
            sequence_a.clone(),
            scenario,
            width_a,
            fixed_a,
            state_a,
            random_config,
            shadow_config.virtual_alias_offset_bytes,
            pair_index,
            hart_a,
            nonce ^ 0xa5a5_a5a5_a5a5_a5a5,
        )?;
        let mut prepared_b = prepare_private_shadow_stack_target(
            sequence_b.clone(),
            scenario,
            width_b,
            fixed_b,
            state_b,
            random_config,
            shadow_config.virtual_alias_offset_bytes,
            pair_index,
            hart_b,
            nonce ^ 0x5a5a_5a5a_5a5a_5a5a,
        )?;
        prepared_a.sequence.pre_instructions.splice(0..0, launch_a);
        prepared_b.sequence.pre_instructions.splice(0..0, launch_b);

        let record = CrossHartShadowStackProtocolRecord {
            pair_index,
            scenario,
            hart_a_id: hart_a as u32,
            hart_a_slot: slot_a,
            hart_a_original_typed_opcode: opcode_a,
            hart_b_id: hart_b as u32,
            hart_b_slot: slot_b,
            hart_b_original_typed_opcode: opcode_b,
            xlen_word_bytes,
            shadow_stack_page_bytes: 4096,
            translation_mode: if random_config.is_rv32() {
                "Sv32".to_string()
            } else {
                "Sv39".to_string()
            },
            virtual_alias_offset_bytes: shadow_config.virtual_alias_offset_bytes,
            hart_a_access_width_bytes: prepared_a.access_width_bytes,
            hart_b_access_width_bytes: prepared_b.access_width_bytes,
            poll_budget,
            hart_a_stack_slot_label: prepared_a.stack_slot_label.clone(),
            hart_a_stack_top_label: prepared_a.stack_top_label.clone(),
            hart_b_stack_slot_label: prepared_b.stack_slot_label.clone(),
            hart_b_stack_top_label: prepared_b.stack_top_label.clone(),
            hart_a_root_page_table_label: prepared_a.root_page_table_label.clone(),
            hart_a_intermediate_page_table_label: prepared_a.intermediate_page_table_label.clone(),
            hart_a_leaf_page_table_label: prepared_a.leaf_page_table_label.clone(),
            hart_b_root_page_table_label: prepared_b.root_page_table_label.clone(),
            hart_b_intermediate_page_table_label: prepared_b.intermediate_page_table_label.clone(),
            hart_b_leaf_page_table_label: prepared_b.leaf_page_table_label.clone(),
            hart_a_companion_opcode: prepared_a.companion_opcode.clone(),
            hart_b_companion_opcode: prepared_b.companion_opcode.clone(),
            hart_a_rendezvous_helper_registers: rendezvous_a.registers(),
            hart_b_rendezvous_helper_registers: rendezvous_b.registers(),
            hart_a_state_helper_registers: prepared_a.state_helper_registers.clone(),
            hart_b_state_helper_registers: prepared_b.state_helper_registers.clone(),
            active_supervisor_mode: prepared_a.active_supervisor_mode
                && prepared_b.active_supervisor_mode,
            target_exceptions_resume_to_m_mode: true,
        };
        let (stream_a, stream_b) = two_mut(&mut candidate.harts, hart_a, hart_b);
        stream_a[slot_a] = prepared_a.sequence;
        stream_b[slot_b] = prepared_b.sequence;
        reserved[hart_a].insert(slot_a);
        reserved[hart_b].insert(slot_b);
        candidate.plan.protected_sequence_indices[hart_a].insert(slot_a);
        candidate.plan.protected_sequence_indices[hart_b].insert(slot_b);
        candidate
            .plan
            .cross_hart_shadow_stack_protocols
            .push(record);
    }

    candidate.plan.generator_loops_are_bounded = true;
    *program = candidate;
    Ok(())
}

const REMOTE_FENCE_I_PATCHED_RESULT_REGISTER: u8 = 16;
const REMOTE_FENCE_I_PATCHED_RESULT_VALUE: u64 = 77;
const REMOTE_FENCE_I_PATCHED_ENCODING: u32 = 0x04d0_0813; // addi x16, x0, 77

/// Attach a bounded remote code-update capsule to two original typed FENCE.I
/// targets.  The writer patches an aligned four-byte code slot, executes its
/// FENCE.I, then publishes a handoff word.  The executor polls that word with
/// a local countdown, executes its own FENCE.I, and calls the code slot.  Both
/// the old slot (`addi x0, x0, 0`) and the patched slot return through the same
/// finite continuation, so an absent or delayed peer cannot deadlock or divert
/// the remaining random stream.
///
/// This helper deliberately requires an explicit writable/executable shared
/// text contract in configuration.  It does not infer Ziccid/Ziccif, does not
/// substitute a memory FENCE, and does not replace either original target.
pub fn append_bounded_cross_hart_instruction_fetch_protocols_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    rng: &mut R,
) -> Result<(), RandomGenerationError> {
    let Some(fetch_config) = &config.cross_hart_instruction_fetch_config else {
        return Ok(());
    };
    config.validate()?;
    random_config.validate()?;

    let mut candidate = program.clone();
    let mut reserved = candidate.plan.protected_sequence_indices.clone();
    let mut scheduled = Vec::with_capacity(fetch_config.pair_count);
    while scheduled.len() < fetch_config.pair_count {
        let mut cycle = fetch_config.scenarios.clone();
        cycle.shuffle(rng);
        let remaining = fetch_config.pair_count - scheduled.len();
        scheduled.extend(cycle.into_iter().take(remaining));
    }

    for (pair_index, scenario) in scheduled.into_iter().enumerate() {
        let protected = &reserved;
        let mut targets = candidate
            .harts
            .iter()
            .enumerate()
            .flat_map(|(hart_id, hart)| {
                hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                    (!protected[hart_id].contains(&slot)
                        && sequence_concurrency_class(sequence)
                            == Some(MemoryConcurrencyClass::InstructionFetchFence))
                    .then_some((hart_id, slot))
                })
            })
            .collect::<Vec<_>>();
        targets.shuffle(rng);
        let Some((writer_hart, writer_slot, executor_hart, executor_slot)) = targets
            .iter()
            .flat_map(|(writer_hart, writer_slot)| {
                targets
                    .iter()
                    .filter_map(move |(executor_hart, executor_slot)| {
                        (*writer_hart != *executor_hart).then_some((
                            *writer_hart,
                            *writer_slot,
                            *executor_hart,
                            *executor_slot,
                        ))
                    })
            })
            .next()
        else {
            return Err(RandomGenerationError::new(
                "cross-hart instruction-fetch protocol",
                format!(
                    "cannot realize FENCE.I pair {}/{} with two distinct harts and unprotected original typed targets; no opcode was inserted, cloned, or substituted",
                    pair_index + 1,
                    fetch_config.pair_count
                ),
            ));
        };

        let writer_sequence = &candidate.harts[writer_hart][writer_slot];
        let executor_sequence = &candidate.harts[executor_hart][executor_slot];
        let writer_opcode = writer_sequence
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart instruction-fetch protocol",
                    "writer FENCE.I target has no original typed opcode",
                )
            })?
            .to_string();
        let executor_opcode = executor_sequence
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart instruction-fetch protocol",
                    "executor FENCE.I target has no original typed opcode",
                )
            })?
            .to_string();
        let writer_scratch = choose_rendezvous_scratch_for_sequences_excluding(
            &[writer_sequence],
            &[REMOTE_FENCE_I_PATCHED_RESULT_REGISTER],
            random_config,
            rng,
        )?;
        let executor_scratch = choose_rendezvous_scratch_for_sequences_excluding(
            &[executor_sequence],
            &[REMOTE_FENCE_I_PATCHED_RESULT_REGISTER],
            random_config,
            rng,
        )?;
        let poll_budget = rng.random_range(config.poll_budget_range.0..=config.poll_budget_range.1);
        let nonce = rng.random::<u64>();
        let prefix = format!(".Lriscv_remote_fence_i_{nonce:016x}_{pair_index}");
        let ready_label = format!("{prefix}_ready");
        let after_ready_label = format!("{prefix}_after_ready");
        let wait_label = format!("{prefix}_wait");
        let execute_label = format!("{prefix}_execute");
        let code_label = format!("{prefix}_code");
        let continuation_label = format!("{prefix}_continuation");
        let register = |number: u8| {
            IntegerRegister::new(number).map_err(|error| {
                RandomGenerationError::new(
                    "cross-hart instruction-fetch protocol",
                    format!("invalid helper x{number}: {error}"),
                )
            })
        };
        let pseudo = |instruction| RiscvInstruction::Pseudo(instruction);
        let label = |name: &str| {
            pseudo(PseudoInstruction::Label {
                name: name.to_string(),
            })
        };
        let lla = |rd: u8, name: &str| -> Result<_, RandomGenerationError> {
            Ok(pseudo(PseudoInstruction::LoadLabelAddress {
                rd: register(rd)?,
                label: name.to_string(),
            }))
        };
        let jump = |name: &str| {
            pseudo(PseudoInstruction::Jump {
                label: name.to_string(),
            })
        };
        let bnez = |rs: u8, name: &str| -> Result<_, RandomGenerationError> {
            Ok(pseudo(PseudoInstruction::BranchNotZero {
                rs: register(rs)?,
                label: name.to_string(),
            }))
        };

        let writer_prefix = vec![
            jump(&after_ready_label),
            pseudo(PseudoInstruction::Align { bytes: 4 }),
            label(&ready_label),
            pseudo(PseudoInstruction::ZeroFill { bytes: 4 }),
            label(&after_ready_label),
            lla(writer_scratch.address, &code_label)?,
            protocol_li(
                writer_scratch.signal,
                u64::from(REMOTE_FENCE_I_PATCHED_ENCODING),
                LoadImmediatePurpose::Generic,
                random_config.isa_profile.xlen,
            )?,
            protocol_decode(
                &format!(
                    "sw x{}, 0(x{})",
                    writer_scratch.signal, writer_scratch.address
                ),
                random_config.isa_profile.xlen,
                "cross-hart instruction-fetch protocol",
            )?,
        ];
        let writer_suffix = vec![
            protocol_decode(
                "fence rw, rw",
                random_config.isa_profile.xlen,
                "cross-hart instruction-fetch protocol",
            )?,
            lla(writer_scratch.address, &ready_label)?,
            protocol_li(
                writer_scratch.signal,
                1,
                LoadImmediatePurpose::Generic,
                random_config.isa_profile.xlen,
            )?,
            protocol_decode(
                &format!(
                    "sw x{}, 0(x{})",
                    writer_scratch.signal, writer_scratch.address
                ),
                random_config.isa_profile.xlen,
                "cross-hart instruction-fetch protocol",
            )?,
        ];
        let executor_prefix = vec![
            lla(executor_scratch.address, &ready_label)?,
            protocol_li(
                executor_scratch.counter,
                u64::from(poll_budget),
                LoadImmediatePurpose::Generic,
                random_config.isa_profile.xlen,
            )?,
            label(&wait_label),
            protocol_decode(
                &format!(
                    "lw x{}, 0(x{})",
                    executor_scratch.loaded, executor_scratch.address
                ),
                random_config.isa_profile.xlen,
                "cross-hart instruction-fetch protocol",
            )?,
            bnez(executor_scratch.loaded, &execute_label)?,
            protocol_decode(
                &format!(
                    "addi x{}, x{}, -1",
                    executor_scratch.counter, executor_scratch.counter
                ),
                random_config.isa_profile.xlen,
                "cross-hart instruction-fetch protocol",
            )?,
            bnez(executor_scratch.counter, &wait_label)?,
            label(&execute_label),
            protocol_decode(
                "fence rw, rw",
                random_config.isa_profile.xlen,
                "cross-hart instruction-fetch protocol",
            )?,
        ];
        let executor_suffix = vec![
            lla(executor_scratch.signal, &continuation_label)?,
            lla(executor_scratch.address, &code_label)?,
            pseudo(PseudoInstruction::JumpRegister {
                rs: register(executor_scratch.address)?,
            }),
            protocol_decode(
                "ebreak",
                random_config.isa_profile.xlen,
                "cross-hart instruction-fetch protocol",
            )?,
            pseudo(PseudoInstruction::OptionPush),
            pseudo(PseudoInstruction::OptionNoRvc),
            pseudo(PseudoInstruction::Align { bytes: 4 }),
            label(&code_label),
            protocol_decode(
                "addi x0, x0, 0",
                random_config.isa_profile.xlen,
                "cross-hart instruction-fetch protocol",
            )?,
            pseudo(PseudoInstruction::OptionPop),
            pseudo(PseudoInstruction::JumpRegister {
                rs: register(executor_scratch.signal)?,
            }),
            label(&continuation_label),
        ];

        let (writer_stream, executor_stream) =
            two_mut(&mut candidate.harts, writer_hart, executor_hart);
        writer_stream[writer_slot]
            .pre_instructions
            .splice(0..0, writer_prefix);
        writer_stream[writer_slot]
            .post_instructions
            .splice(0..0, writer_suffix);
        executor_stream[executor_slot]
            .pre_instructions
            .splice(0..0, executor_prefix);
        executor_stream[executor_slot]
            .post_instructions
            .splice(0..0, executor_suffix);

        reserved[writer_hart].insert(writer_slot);
        reserved[executor_hart].insert(executor_slot);
        candidate.plan.protected_sequence_indices[writer_hart].insert(writer_slot);
        candidate.plan.protected_sequence_indices[executor_hart].insert(executor_slot);
        candidate.plan.cross_hart_instruction_fetch_protocols.push(
            CrossHartInstructionFetchProtocolRecord {
                pair_index,
                scenario,
                writer_hart_id: writer_hart as u32,
                writer_slot,
                original_typed_writer_opcode: writer_opcode,
                executor_hart_id: executor_hart as u32,
                executor_slot,
                original_typed_executor_opcode: executor_opcode,
                poll_budget,
                patched_instruction_encoding: REMOTE_FENCE_I_PATCHED_ENCODING,
                patched_result_register: REMOTE_FENCE_I_PATCHED_RESULT_REGISTER,
                patched_result_value: REMOTE_FENCE_I_PATCHED_RESULT_VALUE,
                ready_label,
                code_label,
                continuation_label,
                writer_helper_registers: writer_scratch.registers(),
                executor_helper_registers: executor_scratch.registers(),
            },
        );
    }

    candidate.plan.generator_loops_are_bounded = true;
    *program = candidate;
    Ok(())
}

/// Attach bounded stateful publisher/observer protocols to original typed
/// `fence`/`fence.tso` targets.  The observer poll always has a local
/// countdown; observing a particular value is deliberately not an exit
/// condition for the overall program.
pub fn append_bounded_cross_hart_fence_protocols_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    rng: &mut R,
) -> Result<(), RandomGenerationError> {
    let Some(fence_config) = &config.cross_hart_fence_config else {
        return Ok(());
    };
    config.validate()?;
    random_config.validate()?;

    let mut candidate = program.clone();
    let mut reserved = candidate.plan.protected_sequence_indices.clone();
    let mut scheduled = Vec::with_capacity(fence_config.pair_count);
    while scheduled.len() < fence_config.pair_count {
        let mut cycle = fence_config.scenarios.clone();
        cycle.shuffle(rng);
        let remaining = fence_config.pair_count - scheduled.len();
        scheduled.extend(cycle.into_iter().take(remaining));
    }

    for (pair_index, scenario) in scheduled.into_iter().enumerate() {
        let protected = &reserved;
        let mut fences = candidate
            .harts
            .iter()
            .enumerate()
            .flat_map(|(hart_id, hart)| {
                hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                    (!protected[hart_id].contains(&slot)
                        && sequence_concurrency_class(sequence)
                            == Some(MemoryConcurrencyClass::MemoryFence))
                    .then_some((hart_id, slot))
                })
            })
            .collect::<Vec<_>>();
        let mut observers = candidate
            .harts
            .iter()
            .enumerate()
            .flat_map(|(hart_id, hart)| {
                hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                    let class = sequence_concurrency_class(sequence);
                    let width_is_word =
                        first_effective_address(sequence).is_some_and(|(_, width, _)| width == 4);
                    (!protected[hart_id].contains(&slot)
                        && width_is_word
                        && matches!(
                            class,
                            Some(MemoryConcurrencyClass::PlainLoad)
                                | Some(MemoryConcurrencyClass::AcquireLoad)
                        ))
                    .then_some((hart_id, slot))
                })
            })
            .collect::<Vec<_>>();
        fences.shuffle(rng);
        observers.shuffle(rng);
        let Some((publisher_hart, fence_slot, observer_hart, observer_slot)) = fences
            .iter()
            .flat_map(|(publisher_hart, fence_slot)| {
                observers
                    .iter()
                    .filter_map(move |(observer_hart, observer_slot)| {
                        (*publisher_hart != *observer_hart).then_some((
                            *publisher_hart,
                            *fence_slot,
                            *observer_hart,
                            *observer_slot,
                        ))
                    })
            })
            .next()
        else {
            return Err(RandomGenerationError::new(
                "cross-hart fence protocol",
                format!(
                    "cannot realize fence pair {}/{} without reusing a protected slot, changing an opcode, or substituting an unconfigured scenario",
                    pair_index + 1,
                    fence_config.pair_count
                ),
            ));
        };

        let observer_sequence = &candidate.harts[observer_hart][observer_slot];
        let Some((data_address, data_width, _)) = first_effective_address(observer_sequence) else {
            return Err(RandomGenerationError::new(
                "cross-hart fence protocol",
                "selected observer lost its fixed effective address",
            ));
        };
        let mut flag_addresses = protocol_flag_addresses(
            data_address,
            data_width,
            random_config.memory_access_config.memory_base_address_range,
        );
        flag_addresses.shuffle(rng);
        let Some(flag_address) = flag_addresses.first().copied() else {
            return Err(RandomGenerationError::new(
                "cross-hart fence protocol",
                "memory range contains no distinct aligned word for the publication flag",
            ));
        };
        let publisher_scratch = choose_rendezvous_scratch(
            &candidate.harts[publisher_hart][fence_slot],
            random_config,
            rng,
        )?;
        let observer_scratch = choose_rendezvous_scratch(observer_sequence, random_config, rng)?;
        let poll_budget = rng.random_range(config.poll_budget_range.0..=config.poll_budget_range.1);
        let label_nonce = rng.random::<u64>();
        let wait_label = format!(".Lriscv_fence_observer_{label_nonce:016x}_{pair_index}_wait");
        let observe_label =
            format!(".Lriscv_fence_observer_{label_nonce:016x}_{pair_index}_observe");
        let label = |name: &str| {
            RiscvInstruction::Pseudo(PseudoInstruction::Label {
                name: name.to_string(),
            })
        };
        let bnez = |register: u8, target: &str| {
            Ok::<_, RandomGenerationError>(RiscvInstruction::Pseudo(
                PseudoInstruction::BranchNotZero {
                    rs: IntegerRegister::new(register).map_err(|error| {
                        RandomGenerationError::new(
                            "cross-hart fence protocol",
                            format!("invalid helper x{register}: {error}"),
                        )
                    })?,
                    label: target.to_string(),
                },
            ))
        };

        let original_fence_opcode = candidate.harts[publisher_hart][fence_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart fence protocol",
                    "selected fence has no original typed opcode",
                )
            })?
            .to_string();
        let original_observer_opcode = candidate.harts[observer_hart][observer_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart fence protocol",
                    "selected observer has no original typed opcode",
                )
            })?
            .to_string();

        let publisher_prefix = vec![
            protocol_li(
                publisher_scratch.address,
                data_address,
                LoadImmediatePurpose::BaseAddress,
                random_config.isa_profile.xlen,
            )?,
            protocol_li(
                publisher_scratch.signal,
                0xa5a5_5a5a,
                LoadImmediatePurpose::Generic,
                random_config.isa_profile.xlen,
            )?,
            match scenario {
                CrossHartFenceScenario::StoreFenceStoreObserved
                | CrossHartFenceScenario::StoreFenceLoadObserved => protocol_decode(
                    &format!(
                        "sw x{}, 0(x{})",
                        publisher_scratch.signal, publisher_scratch.address
                    ),
                    random_config.isa_profile.xlen,
                    "cross-hart fence protocol",
                )?,
                CrossHartFenceScenario::LoadFenceLoadObserved
                | CrossHartFenceScenario::LoadFenceStoreObserved => protocol_decode(
                    &format!(
                        "lw x{}, 0(x{})",
                        publisher_scratch.loaded, publisher_scratch.address
                    ),
                    random_config.isa_profile.xlen,
                    "cross-hart fence protocol",
                )?,
            },
        ];
        candidate.harts[publisher_hart][fence_slot]
            .pre_instructions
            .splice(0..0, publisher_prefix);
        let publisher_suffix = vec![
            protocol_li(
                publisher_scratch.address,
                data_address,
                LoadImmediatePurpose::BaseAddress,
                random_config.isa_profile.xlen,
            )?,
            match scenario {
                CrossHartFenceScenario::LoadFenceLoadObserved
                | CrossHartFenceScenario::StoreFenceLoadObserved => protocol_decode(
                    &format!(
                        "lw x{}, 0(x{})",
                        publisher_scratch.loaded, publisher_scratch.address
                    ),
                    random_config.isa_profile.xlen,
                    "cross-hart fence protocol",
                )?,
                CrossHartFenceScenario::StoreFenceStoreObserved
                | CrossHartFenceScenario::LoadFenceStoreObserved => protocol_decode(
                    &format!(
                        "sw x{}, 0(x{})",
                        publisher_scratch.signal, publisher_scratch.address
                    ),
                    random_config.isa_profile.xlen,
                    "cross-hart fence protocol",
                )?,
            },
            protocol_li(
                publisher_scratch.address,
                flag_address,
                LoadImmediatePurpose::BaseAddress,
                random_config.isa_profile.xlen,
            )?,
            protocol_decode(
                &format!(
                    "sw x{}, 0(x{})",
                    publisher_scratch.signal, publisher_scratch.address
                ),
                random_config.isa_profile.xlen,
                "cross-hart fence protocol",
            )?,
        ];
        candidate.harts[publisher_hart][fence_slot]
            .post_instructions
            .splice(0..0, publisher_suffix);

        let observer_prefix = vec![
            protocol_li(
                observer_scratch.address,
                flag_address,
                LoadImmediatePurpose::BaseAddress,
                random_config.isa_profile.xlen,
            )?,
            protocol_li(
                observer_scratch.counter,
                u64::from(poll_budget),
                LoadImmediatePurpose::Generic,
                random_config.isa_profile.xlen,
            )?,
            label(&wait_label),
            protocol_decode(
                &format!(
                    "lw x{}, 0(x{})",
                    observer_scratch.loaded, observer_scratch.address
                ),
                random_config.isa_profile.xlen,
                "cross-hart fence protocol",
            )?,
            bnez(observer_scratch.loaded, &observe_label)?,
            protocol_decode(
                &format!(
                    "addi x{}, x{}, -1",
                    observer_scratch.counter, observer_scratch.counter
                ),
                random_config.isa_profile.xlen,
                "cross-hart fence protocol",
            )?,
            bnez(observer_scratch.counter, &wait_label)?,
            label(&observe_label),
        ];
        candidate.harts[observer_hart][observer_slot]
            .pre_instructions
            .splice(0..0, observer_prefix);

        reserved[publisher_hart].insert(fence_slot);
        reserved[observer_hart].insert(observer_slot);
        candidate.plan.protected_sequence_indices[publisher_hart].insert(fence_slot);
        candidate.plan.protected_sequence_indices[observer_hart].insert(observer_slot);
        candidate.plan.shared_base_address_sequence_indices[publisher_hart].insert(fence_slot);
        candidate.plan.shared_base_address_sequence_indices[observer_hart].insert(observer_slot);
        candidate
            .plan
            .cross_hart_fence_protocols
            .push(CrossHartFenceProtocolRecord {
                pair_index,
                scenario,
                publisher_hart_id: publisher_hart as u32,
                fence_slot,
                original_typed_fence_opcode: original_fence_opcode,
                observer_hart_id: observer_hart as u32,
                observer_slot,
                original_typed_observer_opcode: original_observer_opcode,
                data_address,
                flag_address,
                poll_budget,
                publisher_helper_registers: publisher_scratch.registers(),
                observer_helper_registers: observer_scratch.registers(),
            });
    }
    candidate.plan.generator_loops_are_bounded = true;
    *program = candidate;
    Ok(())
}

fn choose_translation_fence_scratch<R: rand::Rng>(
    config: &RandomConfig,
    rng: &mut R,
) -> Result<TranslationFenceScratch, RandomGenerationError> {
    let mut bases = (config
        .memory_access_config
        .memory_base_register_number_range
        .0
        ..=config
            .memory_access_config
            .memory_base_register_number_range
            .1)
        .filter(|register| *register != 0)
        .collect::<Vec<_>>();
    bases.shuffle(rng);
    if bases.len() < 2 {
        return Err(RandomGenerationError::new(
            "cross-hart translation-fence protocol",
            format!(
                "requires two configured nonzero memory-base registers, found {}",
                bases.len()
            ),
        ));
    }
    let mut ordinary = (config
        .register_operand_config
        .integer_register_number_range
        .0
        ..=config
            .register_operand_config
            .integer_register_number_range
            .1)
        .filter(|register| *register != 0 && config.integer_register_is_comparable(*register))
        .filter(|register| !bases[..2].contains(register))
        .collect::<Vec<_>>();
    ordinary.shuffle(rng);
    if ordinary.len() < 6 {
        return Err(RandomGenerationError::new(
            "cross-hart translation-fence protocol",
            format!(
                "requires six comparable helpers distinct from two base registers, found {}",
                ordinary.len()
            ),
        ));
    }
    Ok(TranslationFenceScratch {
        pte_base: bases[0],
        handshake_base: bases[1],
        data: ordinary[0],
        loaded: ordinary[1],
        signal: ordinary[2],
        counter: ordinary[3],
        address: ordinary[4],
        identifier: ordinary[5],
    })
}

fn choose_active_satp_state_helpers<R: rand::Rng>(
    config: &RandomConfig,
    scratch: TranslationFenceScratch,
    required: usize,
    rng: &mut R,
) -> Result<(Vec<u8>, u8), RandomGenerationError> {
    let reserved = scratch.registers().into_iter().collect::<HashSet<_>>();
    let mut available = (config
        .register_operand_config
        .integer_register_number_range
        .0
        ..=config
            .register_operand_config
            .integer_register_number_range
            .1)
        .filter(|register| *register != 0 && config.integer_register_is_comparable(*register))
        .filter(|register| !reserved.contains(register))
        .collect::<Vec<_>>();
    available.shuffle(rng);
    if available.len() < required {
        return Err(RandomGenerationError::new(
            "cross-hart active SATP protocol",
            format!(
                "requires {required} comparable saved-state helpers outside the eight translation helpers, found {}",
                available.len()
            ),
        ));
    }
    available.truncate(required);
    let mut record_only = (config
        .register_operand_config
        .record_only_integer_register_number_range
        .0
        ..=config
            .register_operand_config
            .record_only_integer_register_number_range
            .1)
        .filter(|register| *register != 0 && !reserved.contains(register))
        .collect::<Vec<_>>();
    record_only.shuffle(rng);
    let result_register = record_only.into_iter().next().ok_or_else(|| {
        RandomGenerationError::new(
            "cross-hart active SATP protocol",
            "requires one configured nonzero record-only integer register for schedule-dependent old/new translation observations",
        )
    })?;
    Ok((available, result_register))
}

fn translation_fence_opcode(
    target: CrossHartTranslationFenceTarget,
    scope: Option<CrossHartTranslationFenceScope>,
    scratch: TranslationFenceScratch,
) -> Result<(String, Option<u8>, Option<u8>), RandomGenerationError> {
    if !target.has_scope_operands() {
        let mnemonic = match target {
            CrossHartTranslationFenceTarget::SfenceWInval => "sfence.w.inval",
            CrossHartTranslationFenceTarget::SfenceInvalIr => "sfence.inval.ir",
            _ => unreachable!("operand-bearing target handled below"),
        };
        return Ok((mnemonic.to_string(), None, None));
    }
    let scope = scope.ok_or_else(|| {
        RandomGenerationError::new(
            "cross-hart translation-fence protocol",
            format!("operand-bearing target {target:?} has no configured scope"),
        )
    })?;
    let (address, identifier) = match scope {
        CrossHartTranslationFenceScope::Global => (0, 0),
        CrossHartTranslationFenceScope::Address => (scratch.address, 0),
        CrossHartTranslationFenceScope::Identifier => (0, scratch.identifier),
        CrossHartTranslationFenceScope::AddressAndIdentifier => {
            (scratch.address, scratch.identifier)
        }
    };
    let mnemonic = match target {
        CrossHartTranslationFenceTarget::SfenceVma => "sfence.vma",
        CrossHartTranslationFenceTarget::HfenceGvma => "hfence.gvma",
        CrossHartTranslationFenceTarget::HfenceVvma => "hfence.vvma",
        CrossHartTranslationFenceTarget::SinvalVma => "sinval.vma",
        CrossHartTranslationFenceTarget::HinvalGvma => "hinval.gvma",
        CrossHartTranslationFenceTarget::HinvalVvma => "hinval.vvma",
        CrossHartTranslationFenceTarget::SfenceWInval
        | CrossHartTranslationFenceTarget::SfenceInvalIr => {
            unreachable!("operand-free target handled above")
        }
    };
    Ok((
        format!("{mnemonic} x{address}, x{identifier}"),
        (address != 0).then_some(address),
        (identifier != 0).then_some(identifier),
    ))
}

fn translation_identifier_kind(
    target: CrossHartTranslationFenceTarget,
) -> TranslationFenceIdentifierKind {
    match target {
        CrossHartTranslationFenceTarget::HfenceGvma
        | CrossHartTranslationFenceTarget::HinvalGvma => TranslationFenceIdentifierKind::Vmid,
        CrossHartTranslationFenceTarget::SfenceVma
        | CrossHartTranslationFenceTarget::HfenceVvma
        | CrossHartTranslationFenceTarget::SinvalVma
        | CrossHartTranslationFenceTarget::HinvalVvma => TranslationFenceIdentifierKind::Asid,
        CrossHartTranslationFenceTarget::SfenceWInval
        | CrossHartTranslationFenceTarget::SfenceInvalIr => TranslationFenceIdentifierKind::None,
    }
}

fn append_svinval_bracket(
    target: CrossHartTranslationFenceTarget,
    xlen: XLen,
    pre: &mut Vec<RiscvInstruction>,
    post: &mut Vec<RiscvInstruction>,
) -> Result<bool, RandomGenerationError> {
    let decode =
        |assembly| protocol_decode(assembly, xlen, "cross-hart translation-fence protocol");
    match target {
        CrossHartTranslationFenceTarget::SinvalVma
        | CrossHartTranslationFenceTarget::HinvalGvma
        | CrossHartTranslationFenceTarget::HinvalVvma => {
            pre.push(decode("sfence.w.inval")?);
            post.push(decode("sfence.inval.ir")?);
            Ok(true)
        }
        CrossHartTranslationFenceTarget::SfenceWInval => {
            post.extend([decode("sinval.vma x0, x0")?, decode("sfence.inval.ir")?]);
            Ok(true)
        }
        CrossHartTranslationFenceTarget::SfenceInvalIr => {
            pre.extend([decode("sfence.w.inval")?, decode("sinval.vma x0, x0")?]);
            Ok(true)
        }
        CrossHartTranslationFenceTarget::SfenceVma
        | CrossHartTranslationFenceTarget::HfenceGvma
        | CrossHartTranslationFenceTarget::HfenceVvma => Ok(false),
    }
}

/// Append a fully typed, bounded translation-invalidation matrix.  A peer
/// performs one XLEN-wide store to page-aligned PTE-shaped metadata while the
/// other hart executes its original SFENCE/HFENCE/SINVAL target.  The metadata
/// is intentionally not installed into SATP/VSATP/HGATP in this first family,
/// so the result proves execution/continuation only and cannot be mislabeled
/// as a remote shootdown or active translation oracle.
pub fn append_bounded_cross_hart_translation_fence_protocols_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    capabilities: MultihartIsaCapabilities,
    rng: &mut R,
) -> Result<(), RandomGenerationError> {
    let Some(translation_config) = &config.cross_hart_translation_fence_config else {
        return Ok(());
    };
    config.validate()?;
    random_config.validate()?;
    config.validate_hart_count(program.harts.len() as u32)?;
    if !capabilities.supervisor_mode {
        return Err(RandomGenerationError::new(
            "cross-hart translation-fence protocol",
            "translation-fence targets require the exact S capability",
        ));
    }
    if translation_config
        .targets
        .iter()
        .any(|target| target.requires_hypervisor())
        && !capabilities.hypervisor_mode
    {
        return Err(RandomGenerationError::new(
            "cross-hart translation-fence protocol",
            "HFENCE/HINVAL targets were configured without the exact H capability",
        ));
    }
    if translation_config
        .targets
        .iter()
        .any(|target| target.requires_svinval())
        && !capabilities.svinval
    {
        return Err(RandomGenerationError::new(
            "cross-hart translation-fence protocol",
            "SINVAL/HINVAL split-invalidation targets were configured without exact Svinval",
        ));
    }
    if translation_config.execution_context
        != CrossHartTranslationExecutionContext::MachineModeInactivePteMetadata
    {
        return Err(RandomGenerationError::new(
            "cross-hart translation-fence protocol",
            "unsupported translation execution context; no fallback context is selected",
        ));
    }
    let pte_width_bytes = match capabilities.xlen {
        XLen::X32 => 4,
        XLen::X64 => 8,
    };

    let mut scheduled_targets = Vec::with_capacity(translation_config.pair_count);
    while scheduled_targets.len() < translation_config.pair_count {
        let mut cycle = translation_config.targets.clone();
        cycle.shuffle(rng);
        scheduled_targets.extend(cycle);
    }
    scheduled_targets.truncate(translation_config.pair_count);
    let mut scheduled_scenarios = Vec::with_capacity(translation_config.pair_count);
    while scheduled_scenarios.len() < translation_config.pair_count {
        let mut cycle = translation_config.scenarios.clone();
        cycle.shuffle(rng);
        scheduled_scenarios.extend(cycle);
    }
    scheduled_scenarios.truncate(translation_config.pair_count);
    let operand_target_count = scheduled_targets
        .iter()
        .filter(|target| target.has_scope_operands())
        .count();
    let mut scheduled_scopes = Vec::with_capacity(operand_target_count);
    while scheduled_scopes.len() < operand_target_count {
        let mut cycle = translation_config.scopes.clone();
        cycle.shuffle(rng);
        scheduled_scopes.extend(cycle);
    }
    scheduled_scopes.truncate(operand_target_count);
    let mut scope_iter = scheduled_scopes.into_iter();

    let graph = program
        .plan
        .interaction_graph
        .unwrap_or(MultihartInteractionGraph::Ring);
    let mut edges = interaction_graph_edges(program.harts.len(), graph, rng);
    let mut scheduled_edges = Vec::with_capacity(translation_config.pair_count);
    while scheduled_edges.len() < translation_config.pair_count {
        edges.shuffle(rng);
        scheduled_edges.extend(edges.iter().copied());
    }
    scheduled_edges.truncate(translation_config.pair_count);

    let mut candidate = program.clone();
    for (pair_index, ((target, scenario), (mut invalidator_hart, mut writer_hart))) in
        scheduled_targets
            .into_iter()
            .zip(scheduled_scenarios)
            .zip(scheduled_edges)
            .enumerate()
    {
        if rng.random::<bool>() {
            std::mem::swap(&mut invalidator_hart, &mut writer_hart);
        }
        let scope = target.has_scope_operands().then(|| {
            scope_iter
                .next()
                .expect("validated scope denominator covers every operand target")
        });
        let invalidator_scratch = choose_translation_fence_scratch(random_config, rng)?;
        let writer_scratch = choose_translation_fence_scratch(random_config, rng)?;
        let poll_budget = rng.random_range(config.poll_budget_range.0..=config.poll_budget_range.1);
        let prefix = format!(".Lriscv_cross_hart_translation_{pair_index}");
        let pte_label = format!("{prefix}_pte_metadata");
        let request_label = format!("{prefix}_request");
        let acknowledge_label = format!("{prefix}_acknowledge");
        let after_data_label = format!("{prefix}_after_data");
        let writer_wait_label = format!("{prefix}_writer_wait_request");
        let writer_go_label = format!("{prefix}_writer_go");
        let invalidator_wait_label = format!("{prefix}_invalidator_wait_ack");
        let invalidator_go_label = format!("{prefix}_invalidator_go");
        let label = |name: &str| {
            RiscvInstruction::Pseudo(PseudoInstruction::Label {
                name: name.to_string(),
            })
        };
        let jump = |name: &str| {
            RiscvInstruction::Pseudo(PseudoInstruction::Jump {
                label: name.to_string(),
            })
        };
        let lla = |register: u8, name: &str| -> Result<_, RandomGenerationError> {
            Ok(RiscvInstruction::Pseudo(
                PseudoInstruction::LoadLabelAddress {
                    rd: IntegerRegister::new(register).map_err(|error| {
                        RandomGenerationError::new(
                            "cross-hart translation-fence protocol",
                            format!("invalid address helper x{register}: {error}"),
                        )
                    })?,
                    label: name.to_string(),
                },
            ))
        };
        let bnez = |register: u8, name: &str| -> Result<_, RandomGenerationError> {
            Ok(RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero {
                rs: IntegerRegister::new(register).map_err(|error| {
                    RandomGenerationError::new(
                        "cross-hart translation-fence protocol",
                        format!("invalid branch helper x{register}: {error}"),
                    )
                })?,
                label: name.to_string(),
            }))
        };
        let decode = |assembly: &str| -> Result<RiscvInstruction, RandomGenerationError> {
            protocol_decode(
                assembly,
                capabilities.xlen,
                "cross-hart translation-fence protocol",
            )
        };
        let (target_assembly, address_register, identifier_register) =
            translation_fence_opcode(target, scope, invalidator_scratch)?;
        let mut invalidator_pre = vec![
            jump(&after_data_label),
            RiscvInstruction::Pseudo(PseudoInstruction::Align { bytes: 4096 }),
            label(&pte_label),
            RiscvInstruction::Pseudo(PseudoInstruction::ZeroFill {
                bytes: u32::from(pte_width_bytes),
            }),
            label(&request_label),
            RiscvInstruction::Pseudo(PseudoInstruction::ZeroFill { bytes: 4 }),
            label(&acknowledge_label),
            RiscvInstruction::Pseudo(PseudoInstruction::ZeroFill { bytes: 4 }),
            label(&after_data_label),
            lla(invalidator_scratch.handshake_base, &request_label)?,
            protocol_li(
                invalidator_scratch.signal,
                1,
                LoadImmediatePurpose::Generic,
                capabilities.xlen,
            )?,
            decode(&format!(
                "sw x{}, 0(x{})",
                invalidator_scratch.signal, invalidator_scratch.handshake_base
            ))?,
            decode("fence rw, rw")?,
        ];
        if scenario == CrossHartTranslationFenceScenario::RemotePteWriteBeforeInvalidation {
            invalidator_pre.extend([
                lla(invalidator_scratch.handshake_base, &acknowledge_label)?,
                protocol_li(
                    invalidator_scratch.counter,
                    u64::from(poll_budget),
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                label(&invalidator_wait_label),
                decode(&format!(
                    "lw x{}, 0(x{})",
                    invalidator_scratch.loaded, invalidator_scratch.handshake_base
                ))?,
                bnez(invalidator_scratch.loaded, &invalidator_go_label)?,
                decode(&format!(
                    "addi x{}, x{}, -1",
                    invalidator_scratch.counter, invalidator_scratch.counter
                ))?,
                bnez(invalidator_scratch.counter, &invalidator_wait_label)?,
                label(&invalidator_go_label),
                decode("fence rw, rw")?,
            ]);
        }
        if address_register.is_some() {
            invalidator_pre.push(lla(invalidator_scratch.address, &pte_label)?);
        }
        if identifier_register.is_some() {
            invalidator_pre.push(protocol_li(
                invalidator_scratch.identifier,
                1,
                LoadImmediatePurpose::Generic,
                capabilities.xlen,
            )?);
        }
        let mut invalidator_post = Vec::new();
        let svinval_sequence_bracketed = append_svinval_bracket(
            target,
            capabilities.xlen,
            &mut invalidator_pre,
            &mut invalidator_post,
        )?;
        let invalidator = InstructionSequence {
            pre_instructions: invalidator_pre,
            instruction: decode(&target_assembly)?,
            post_instructions: invalidator_post,
        };

        let pte_value = 0xc7u64 | (((pair_index as u64 + 1) & 0x003f_ffff) << 10);
        let store_mnemonic = match capabilities.xlen {
            XLen::X32 => "sw",
            XLen::X64 => "sd",
        };
        let writer = InstructionSequence {
            pre_instructions: vec![
                lla(writer_scratch.pte_base, &pte_label)?,
                protocol_li(
                    writer_scratch.data,
                    pte_value,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                lla(writer_scratch.handshake_base, &request_label)?,
                protocol_li(
                    writer_scratch.counter,
                    u64::from(poll_budget),
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                label(&writer_wait_label),
                decode(&format!(
                    "lw x{}, 0(x{})",
                    writer_scratch.loaded, writer_scratch.handshake_base
                ))?,
                bnez(writer_scratch.loaded, &writer_go_label)?,
                decode(&format!(
                    "addi x{}, x{}, -1",
                    writer_scratch.counter, writer_scratch.counter
                ))?,
                bnez(writer_scratch.counter, &writer_wait_label)?,
                label(&writer_go_label),
            ],
            instruction: decode(&format!(
                "{store_mnemonic} x{}, 0(x{})",
                writer_scratch.data, writer_scratch.pte_base
            ))?,
            post_instructions: vec![
                decode("fence rw, rw")?,
                lla(writer_scratch.handshake_base, &acknowledge_label)?,
                protocol_li(
                    writer_scratch.signal,
                    1,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                decode(&format!(
                    "sw x{}, 0(x{})",
                    writer_scratch.signal, writer_scratch.handshake_base
                ))?,
            ],
        };

        let invalidator_slot = candidate.harts[invalidator_hart].len();
        let writer_slot = candidate.harts[writer_hart].len();
        candidate.harts[invalidator_hart].push(invalidator);
        candidate.harts[writer_hart].push(writer);
        candidate.plan.protected_sequence_indices[invalidator_hart].insert(invalidator_slot);
        candidate.plan.protected_sequence_indices[writer_hart].insert(writer_slot);
        candidate.plan.coupled_slots.push(MultihartCoupledSlot {
            hart_a_id: invalidator_hart as u32,
            hart_a_slot: invalidator_slot,
            hart_b_id: writer_hart as u32,
            hart_b_slot: writer_slot,
            interaction_kind: MultihartInteractionKind::TranslationInvalidation,
            address_topology: None,
            memory_scenario: None,
            hart_a_memory_class: None,
            hart_b_memory_class: Some(MultihartMemoryAccessClass::PlainStore),
            register_numbers_correlated: false,
            memory_addresses_related: true,
        });
        candidate.plan.cross_hart_translation_fence_protocols.push(
            CrossHartTranslationFenceProtocolRecord {
                pair_index,
                scenario,
                target_kind: target,
                operand_scope: scope,
                execution_context: translation_config.execution_context,
                invalidator_hart_id: invalidator_hart as u32,
                invalidator_slot,
                original_typed_invalidation_opcode: target_assembly
                    .split_whitespace()
                    .next()
                    .expect("target assembly has a mnemonic")
                    .to_string(),
                writer_hart_id: writer_hart as u32,
                writer_slot,
                original_typed_writer_opcode: store_mnemonic.to_string(),
                pte_metadata_label: pte_label,
                pte_metadata_address_alignment: 4096,
                pte_width_bytes,
                pte_value,
                request_label,
                acknowledge_label,
                poll_budget,
                address_register,
                identifier_register,
                identifier_kind: translation_identifier_kind(target),
                identifier_value: identifier_register.map(|_| 1),
                svinval_sequence_bracketed,
                peer_write_must_precede_target: scenario
                    == CrossHartTranslationFenceScenario::RemotePteWriteBeforeInvalidation,
                local_invalidation_only: true,
                active_translation_mapping: false,
                invalidator_helper_registers: invalidator_scratch.registers(),
                writer_helper_registers: writer_scratch.registers(),
            },
        );
    }
    candidate.plan.final_slot_counts = candidate.harts.iter().map(Vec::len).collect();
    candidate.plan.generator_loops_are_bounded = true;
    *program = candidate;
    Ok(())
}

/// Append active Sv32/Sv39 valid-to-valid remap protocols.  The invalidating
/// hart first loads through a synthetic supervisor virtual alias, requests a
/// peer's original typed XLEN-wide leaf-PTE store, executes its original local
/// invalidation target, and loads the alias again.  Every poll has a local
/// countdown.  This is active translation evidence, but it remains explicitly
/// local invalidation rather than a remote-shootdown claim.
pub fn append_bounded_cross_hart_active_satp_protocols_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    capabilities: MultihartIsaCapabilities,
    rng: &mut R,
) -> Result<(), RandomGenerationError> {
    let Some(active_config) = &config.cross_hart_active_satp_config else {
        return Ok(());
    };
    config.validate()?;
    random_config.validate()?;
    config.validate_hart_count(program.harts.len() as u32)?;
    if capabilities.xlen != random_config.isa_profile.xlen {
        return Err(RandomGenerationError::new(
            "cross-hart active SATP protocol",
            "capability XLEN does not match the random-generation profile",
        ));
    }
    if !capabilities.zicsr {
        return Err(RandomGenerationError::new(
            "cross-hart active SATP protocol",
            "active SATP capsules require the exact Zicsr capability",
        ));
    }
    if !capabilities.supervisor_mode {
        return Err(RandomGenerationError::new(
            "cross-hart active SATP protocol",
            "active SATP capsules require the exact S capability",
        ));
    }
    if active_config
        .targets
        .iter()
        .any(|target| target.requires_hypervisor())
        && !capabilities.hypervisor_mode
    {
        return Err(RandomGenerationError::new(
            "cross-hart active SATP protocol",
            "active virtual-translation capsules require the exact H capability",
        ));
    }
    if active_config
        .targets
        .iter()
        .any(|target| target.requires_svinval())
        && !capabilities.svinval
    {
        return Err(RandomGenerationError::new(
            "cross-hart active SATP protocol",
            "configured split-invalidation targets require exact Svinval",
        ));
    }
    let expected_alias_offset = match capabilities.xlen {
        XLen::X32 => 4 * 1024 * 1024,
        XLen::X64 => 1024 * 1024 * 1024,
    };
    if active_config.virtual_alias_offset_bytes != expected_alias_offset {
        return Err(RandomGenerationError::new(
            "cross-hart active SATP protocol",
            format!(
                "{} requires virtual_alias_offset_bytes={expected_alias_offset}, got {}; the generator will not substitute another address-space layout",
                if capabilities.xlen == XLen::X32 {
                    "Sv32"
                } else {
                    "Sv39"
                },
                active_config.virtual_alias_offset_bytes
            ),
        ));
    }
    let (asid_width_bits, vmid_width_bits, maximum_asid, maximum_vmid) = match capabilities.xlen {
        XLen::X32 => (9, 7, 0x01ff, 0x007f),
        XLen::X64 => (16, 14, u16::MAX, 0x3fff),
    };
    if let Some(value) = active_config
        .asid_values
        .iter()
        .copied()
        .find(|value| *value > maximum_asid)
    {
        return Err(RandomGenerationError::new(
            "cross-hart active SATP protocol",
            format!(
                "ASID value {value} exceeds the {asid_width_bits}-bit {:?} active-translation contract; the generator will not clamp it",
                capabilities.xlen
            ),
        ));
    }
    if let Some(value) = active_config
        .vmid_values
        .iter()
        .copied()
        .find(|value| *value > maximum_vmid)
    {
        return Err(RandomGenerationError::new(
            "cross-hart active SATP protocol",
            format!(
                "VMID value {value} exceeds the {vmid_width_bits}-bit {:?} active-translation contract; the generator will not clamp it",
                capabilities.xlen
            ),
        ));
    }

    let mut scheduled_targets = Vec::with_capacity(active_config.pair_count);
    while scheduled_targets.len() < active_config.pair_count {
        let mut cycle = active_config.targets.clone();
        cycle.shuffle(rng);
        scheduled_targets.extend(cycle);
    }
    scheduled_targets.truncate(active_config.pair_count);
    let mut scheduled_scenarios = Vec::with_capacity(active_config.pair_count);
    while scheduled_scenarios.len() < active_config.pair_count {
        let mut cycle = active_config.scenarios.clone();
        cycle.shuffle(rng);
        scheduled_scenarios.extend(cycle);
    }
    scheduled_scenarios.truncate(active_config.pair_count);
    let mut scheduled_pte_globalities = Vec::with_capacity(active_config.pair_count);
    while scheduled_pte_globalities.len() < active_config.pair_count {
        let mut cycle = active_config.pte_globalities.clone();
        cycle.shuffle(rng);
        scheduled_pte_globalities.extend(cycle);
    }
    scheduled_pte_globalities.truncate(active_config.pair_count);
    let asid_pair_count = scheduled_targets
        .iter()
        .filter(|target| target.translation_stage().uses_asid())
        .count();
    let mut scheduled_asids = Vec::with_capacity(asid_pair_count);
    while scheduled_asids.len() < asid_pair_count {
        let mut cycle = active_config.asid_values.clone();
        cycle.shuffle(rng);
        scheduled_asids.extend(cycle);
    }
    scheduled_asids.truncate(asid_pair_count);
    let mut asid_iter = scheduled_asids.into_iter();
    let vmid_pair_count = scheduled_targets
        .iter()
        .filter(|target| target.translation_stage().uses_vmid())
        .count();
    let mut scheduled_vmids = Vec::with_capacity(vmid_pair_count);
    while scheduled_vmids.len() < vmid_pair_count {
        let mut cycle = active_config.vmid_values.clone();
        cycle.shuffle(rng);
        scheduled_vmids.extend(cycle);
    }
    scheduled_vmids.truncate(vmid_pair_count);
    let mut vmid_iter = scheduled_vmids.into_iter();
    let scheduled_identifiers = scheduled_targets
        .iter()
        .map(|target| {
            let stage = target.translation_stage();
            let asid = if stage.uses_asid() {
                asid_iter
                    .next()
                    .expect("validated ASID denominator covers every relevant active target")
            } else {
                0
            };
            let vmid = if stage.uses_vmid() {
                vmid_iter
                    .next()
                    .expect("validated VMID denominator covers every relevant active target")
            } else {
                0
            };
            (asid, vmid)
        })
        .collect::<Vec<_>>();
    let operand_target_count = scheduled_targets
        .iter()
        .filter(|target| target.has_scope_operands())
        .count();
    let mut scheduled_scopes = Vec::with_capacity(operand_target_count);
    while scheduled_scopes.len() < operand_target_count {
        let mut cycle = active_config.scopes.clone();
        cycle.shuffle(rng);
        scheduled_scopes.extend(cycle);
    }
    scheduled_scopes.truncate(operand_target_count);
    let mut scope_iter = scheduled_scopes.into_iter();

    let graph = program
        .plan
        .interaction_graph
        .unwrap_or(MultihartInteractionGraph::Ring);
    let mut edges = interaction_graph_edges(program.harts.len(), graph, rng);
    let mut scheduled_edges = Vec::with_capacity(active_config.pair_count);
    while scheduled_edges.len() < active_config.pair_count {
        edges.shuffle(rng);
        scheduled_edges.extend(edges.iter().copied());
    }
    scheduled_edges.truncate(active_config.pair_count);

    let entry_store = if capabilities.xlen == XLen::X32 {
        "sw"
    } else {
        "sd"
    };
    let observation_load = if capabilities.xlen == XLen::X32 {
        "lw"
    } else {
        "ld"
    };
    let entry_shift = if capabilities.xlen == XLen::X32 { 2 } else { 3 };
    let leaf_entry_index_mask = if capabilities.xlen == XLen::X32 {
        1023
    } else {
        511
    };
    let root_shift = if capabilities.xlen == XLen::X32 {
        22
    } else {
        30
    };
    let satp_mode = if capabilities.xlen == XLen::X32 {
        1_u64 << 31
    } else {
        8_u64 << 60
    };
    let identifier_shift = if capabilities.xlen == XLen::X32 {
        22
    } else {
        44
    };
    const PAGE_BYTES: u32 = 4096;

    let mut candidate = program.clone();
    for (
        pair_index,
        (
            (((target, scenario), pte_globality), (asid, vmid)),
            (mut invalidator_hart, mut writer_hart),
        ),
    ) in scheduled_targets
        .into_iter()
        .zip(scheduled_scenarios)
        .zip(scheduled_pte_globalities)
        .zip(scheduled_identifiers)
        .zip(scheduled_edges)
        .enumerate()
    {
        if rng.random::<bool>() {
            std::mem::swap(&mut invalidator_hart, &mut writer_hart);
        }
        let scope = target.has_scope_operands().then(|| {
            scope_iter
                .next()
                .expect("validated active scope denominator covers every operand target")
        });
        let invalidator_scratch = choose_translation_fence_scratch(random_config, rng)?;
        let writer_scratch = choose_translation_fence_scratch(random_config, rng)?;
        let translation_stage = target.translation_stage();
        let state_helper_count = if translation_stage.uses_virtualized_execution() {
            14
        } else {
            7
        };
        let (state_helpers, observation_result) = choose_active_satp_state_helpers(
            random_config,
            invalidator_scratch,
            state_helper_count,
            rng,
        )?;
        let [
            saved_mstatus,
            saved_mtvec,
            saved_medeleg,
            saved_mepc,
            saved_mcause,
            saved_mtval,
            saved_satp,
        ] = &state_helpers[..7]
        else {
            unreachable!("active translation state helper selection keeps seven base helpers")
        };
        let saved_virtual_state = translation_stage.uses_virtualized_execution().then(|| {
            (
                state_helpers[7],
                state_helpers[8],
                state_helpers[9],
                state_helpers[10],
                state_helpers[11],
                state_helpers[12],
                state_helpers[13],
            )
        });
        let target_is_g_stage = translation_stage.is_g_stage_target();
        let asid_bits = u64::from(asid) << identifier_shift;
        let vmid_bits = u64::from(vmid) << identifier_shift;
        let primary_identifier_bits = if target_is_g_stage {
            vmid_bits
        } else {
            asid_bits
        };
        let identifier_reuse_root_reassociation = scenario.reuses_identifier_with_distinct_root();
        let two_stage_translation = translation_stage.uses_two_stage_translation();
        let root_page_table_bytes = if target_is_g_stage {
            4 * PAGE_BYTES
        } else {
            PAGE_BYTES
        };
        let root_entry_index_mask = if target_is_g_stage {
            if capabilities.xlen == XLen::X32 {
                // The synthetic GPA is XLEN-wide, so Sv32x4's two extra GPA
                // bits are zero and the reachable root index remains 10 bits.
                1023
            } else {
                2047
            }
        } else {
            leaf_entry_index_mask
        };
        let secondary_root_page_table_bytes = if two_stage_translation {
            if target_is_g_stage {
                PAGE_BYTES
            } else {
                4 * PAGE_BYTES
            }
        } else {
            0
        };
        let secondary_root_entry_index_mask = if target_is_g_stage {
            leaf_entry_index_mask
        } else if capabilities.xlen == XLen::X32 {
            1023
        } else {
            2047
        };
        let invalidator_ack_poll_budget =
            rng.random_range(config.poll_budget_range.0..=config.poll_budget_range.1);
        let writer_request_poll_budget = invalidator_ack_poll_budget.saturating_mul(8).min(8_192);
        let remote_ipi = active_config.remote_shootdown_ipi.as_ref();
        let remote_ipi_mmio_address = remote_ipi
            .map(|ipi| {
                ipi.machine_software_interrupt_mmio_base_address
                    .checked_add(
                        (invalidator_hart as u64)
                            .checked_mul(u64::from(
                                ipi.machine_software_interrupt_hart_stride_bytes,
                            ))
                            .ok_or_else(|| {
                                RandomGenerationError::new(
                                    "cross-hart active SATP protocol",
                                    "remote IPI per-hart MMIO offset overflowed u64",
                                )
                            })?,
                    )
                    .ok_or_else(|| {
                        RandomGenerationError::new(
                            "cross-hart active SATP protocol",
                            "remote IPI MMIO address overflowed u64",
                        )
                    })
            })
            .transpose()?;
        if capabilities.xlen == XLen::X32
            && remote_ipi_mmio_address.is_some_and(|address| address > u64::from(u32::MAX))
        {
            return Err(RandomGenerationError::new(
                "cross-hart active SATP protocol",
                "remote IPI MMIO address exceeds RV32 address width",
            ));
        }
        let prefix = format!(".Lriscv_cross_hart_active_satp_{pair_index}");
        let old_page_label = format!("{prefix}_old_page");
        let new_page_label = format!("{prefix}_new_page");
        let root_page_table_label = format!("{prefix}_root_pt");
        let replacement_root_page_table_label =
            identifier_reuse_root_reassociation.then(|| format!("{prefix}_replacement_root_pt"));
        let secondary_root_page_table_label =
            two_stage_translation.then(|| format!("{prefix}_secondary_root_pt"));
        let intermediate_page_table_label =
            (capabilities.xlen == XLen::X64).then(|| format!("{prefix}_middle_pt"));
        let replacement_intermediate_page_table_label = (identifier_reuse_root_reassociation
            && capabilities.xlen == XLen::X64)
            .then(|| format!("{prefix}_replacement_middle_pt"));
        let leaf_page_table_label = format!("{prefix}_leaf_pt");
        let replacement_leaf_page_table_label =
            identifier_reuse_root_reassociation.then(|| format!("{prefix}_replacement_leaf_pt"));
        let request_label = format!("{prefix}_request");
        let acknowledge_label = format!("{prefix}_acknowledge");
        let after_data_label = format!("{prefix}_after_data");
        let supervisor_before_label = format!("{prefix}_supervisor_before");
        let hypervisor_before_label = format!("{prefix}_hypervisor_before");
        let machine_after_first_label = format!("{prefix}_machine_after_first");
        let first_trap_label = format!("{prefix}_first_trap");
        let target_trap_label = format!("{prefix}_target_trap");
        let target_execute_label = format!("{prefix}_target_execute");
        let supervisor_after_label = format!("{prefix}_supervisor_after");
        let hypervisor_after_label = format!("{prefix}_hypervisor_after");
        let second_trap_label = format!("{prefix}_second_trap");
        let machine_resume_label = format!("{prefix}_machine_resume");
        let writer_wait_label = format!("{prefix}_writer_wait_request");
        let writer_go_label = format!("{prefix}_writer_go");
        let writer_send_ipi_label = remote_ipi
            .is_some()
            .then(|| format!("{prefix}_writer_send_ipi"));
        let writer_after_ipi_label = remote_ipi
            .is_some()
            .then(|| format!("{prefix}_writer_after_ipi"));
        let writer_wait_completion_label = remote_ipi
            .is_some()
            .then(|| format!("{prefix}_writer_wait_completion"));
        let invalidator_wait_label = format!("{prefix}_invalidator_wait_ack");
        let invalidator_go_label = format!("{prefix}_invalidator_go");
        let remote_ipi_handler_label = remote_ipi
            .is_some()
            .then(|| format!("{prefix}_remote_ipi_handler"));
        let remote_target_acknowledge_label =
            remote_ipi.is_some().then(|| acknowledge_label.clone());
        let remote_wait_label = remote_ipi
            .is_some()
            .then(|| format!("{prefix}_remote_wait"));
        let remote_wait_loop_label = remote_ipi
            .is_some()
            .then(|| format!("{prefix}_remote_wait_loop"));
        let remote_execute_label = remote_ipi
            .is_some()
            .then(|| format!("{prefix}_remote_execute"));
        let remote_target_done_label = remote_ipi
            .is_some()
            .then(|| format!("{prefix}_remote_target_done"));
        let old_page_value = match capabilities.xlen {
            XLen::X32 => 0x1357_0000 | pair_index as u64,
            XLen::X64 => 0x1357_9bdf_0000_0000 | pair_index as u64,
        };
        let new_page_value = match capabilities.xlen {
            XLen::X32 => 0xeca8_0000 | pair_index as u64,
            XLen::X64 => 0xeca8_6420_ffff_0000 | pair_index as u64,
        };
        // G-stage permission checks always treat the effective privilege as
        // U-mode.  Consequently every valid G-stage leaf (including the
        // executable identity superpage) must carry PTE.U; leaving the host /
        // VS-stage 0xc7 flags unchanged would turn the intended load fault
        // capsule into an instruction guest-page fault before its target.
        let materialize_leaf_flags = |base_flags: u16| {
            if base_flags == 0 {
                0
            } else {
                base_flags
                    | if target_is_g_stage { 0x10 } else { 0 }
                    | pte_globality.pte_flag_bits()
            }
        };
        let initial_leaf_pte_flag_bits =
            materialize_leaf_flags(scenario.initial_leaf_pte_flag_bits());
        let replacement_leaf_pte_flag_bits =
            materialize_leaf_flags(scenario.replacement_leaf_pte_flag_bits());
        let initial_leaf_physical_page_label =
            (initial_leaf_pte_flag_bits != 0).then(|| old_page_label.clone());
        let replacement_leaf_physical_page_label =
            (replacement_leaf_pte_flag_bits != 0).then(|| {
                if scenario.replacement_reuses_initial_physical_page() {
                    old_page_label.clone()
                } else {
                    new_page_label.clone()
                }
            });
        let physical_leaf_target_changed = initial_leaf_physical_page_label.is_some()
            && replacement_leaf_physical_page_label.is_some()
            && initial_leaf_physical_page_label != replacement_leaf_physical_page_label;
        let fault_expectation = if target_is_g_stage {
            ActiveSatpLoadExpectation::LoadGuestPageFaultAndResume
        } else {
            ActiveSatpLoadExpectation::LoadPageFaultAndResume
        };
        let retire_or_fault_expectation = if target_is_g_stage {
            ActiveSatpLoadExpectation::RetireWithMappedValueOrLoadGuestPageFaultAndResume
        } else {
            ActiveSatpLoadExpectation::RetireWithMappedValueOrLoadPageFaultAndResume
        };
        let identifier_scoped_invalidation_excludes_global_mappings = pte_globality.is_global()
            && scope.is_some_and(CrossHartTranslationFenceScope::uses_identifier_operand);
        let second_load_allows_stale_global_translation = initial_leaf_pte_flag_bits != 0
            && identifier_scoped_invalidation_excludes_global_mappings
            && (initial_leaf_pte_flag_bits != replacement_leaf_pte_flag_bits
                || physical_leaf_target_changed);
        let first_load_expectation = if scenario.first_load_expects_page_fault() {
            fault_expectation
        } else {
            ActiveSatpLoadExpectation::RetireWithMappedValue
        };
        let second_load_expectation = if identifier_reuse_root_reassociation {
            // Every peer wait is bounded.  If the writer has not materialized
            // root B's leaf before the countdown expires, the private trap
            // capsule resumes the resulting stage-specific load fault.
            retire_or_fault_expectation
        } else if second_load_allows_stale_global_translation
            && (scenario.first_load_expects_page_fault()
                || scenario.second_load_expects_page_fault())
        {
            retire_or_fault_expectation
        } else if scenario.second_load_expects_page_fault() {
            fault_expectation
        } else {
            ActiveSatpLoadExpectation::RetireWithMappedValue
        };

        let register = |number: u8| {
            IntegerRegister::new(number).map_err(|error| {
                RandomGenerationError::new(
                    "cross-hart active SATP protocol",
                    format!("invalid helper x{number}: {error}"),
                )
            })
        };
        let label = |name: &str| {
            RiscvInstruction::Pseudo(PseudoInstruction::Label {
                name: name.to_string(),
            })
        };
        let jump = |name: &str| {
            RiscvInstruction::Pseudo(PseudoInstruction::Jump {
                label: name.to_string(),
            })
        };
        let lla = |rd: u8, name: &str| -> Result<_, RandomGenerationError> {
            Ok(RiscvInstruction::Pseudo(
                PseudoInstruction::LoadLabelAddress {
                    rd: register(rd)?,
                    label: name.to_string(),
                },
            ))
        };
        let decode = |assembly: &str| -> Result<_, RandomGenerationError> {
            protocol_decode(
                assembly,
                capabilities.xlen,
                "cross-hart active SATP protocol",
            )
        };
        let bnez = |register: u8, name: &str| -> Result<_, RandomGenerationError> {
            Ok(RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero {
                rs: IntegerRegister::new(register).map_err(|error| {
                    RandomGenerationError::new(
                        "cross-hart active SATP protocol",
                        format!("invalid branch helper x{register}: {error}"),
                    )
                })?,
                label: name.to_string(),
            }))
        };
        let (target_assembly, address_register, identifier_register) = translation_fence_opcode(
            target.as_translation_fence_target(),
            scope,
            invalidator_scratch,
        )?;

        let mut invalidator_pre = vec![
            jump(&after_data_label),
            RiscvInstruction::Pseudo(PseudoInstruction::Align { bytes: PAGE_BYTES }),
            label(&old_page_label),
            RiscvInstruction::Pseudo(PseudoInstruction::ZeroFill { bytes: PAGE_BYTES }),
            label(&new_page_label),
            RiscvInstruction::Pseudo(PseudoInstruction::ZeroFill { bytes: PAGE_BYTES }),
            RiscvInstruction::Pseudo(PseudoInstruction::Align {
                bytes: root_page_table_bytes,
            }),
            label(&root_page_table_label),
            RiscvInstruction::Pseudo(PseudoInstruction::ZeroFill {
                bytes: root_page_table_bytes,
            }),
        ];
        if let Some(replacement_root) = &replacement_root_page_table_label {
            invalidator_pre.extend([
                RiscvInstruction::Pseudo(PseudoInstruction::Align {
                    bytes: root_page_table_bytes,
                }),
                label(replacement_root),
                RiscvInstruction::Pseudo(PseudoInstruction::ZeroFill {
                    bytes: root_page_table_bytes,
                }),
            ]);
        }
        if let Some(secondary_root) = &secondary_root_page_table_label {
            invalidator_pre.extend([
                RiscvInstruction::Pseudo(PseudoInstruction::Align {
                    bytes: secondary_root_page_table_bytes,
                }),
                label(secondary_root),
                RiscvInstruction::Pseudo(PseudoInstruction::ZeroFill {
                    bytes: secondary_root_page_table_bytes,
                }),
            ]);
        }
        if let Some(intermediate) = &intermediate_page_table_label {
            invalidator_pre.extend([
                label(intermediate),
                RiscvInstruction::Pseudo(PseudoInstruction::ZeroFill { bytes: PAGE_BYTES }),
            ]);
        }
        if let Some(replacement_intermediate) = &replacement_intermediate_page_table_label {
            invalidator_pre.extend([
                label(replacement_intermediate),
                RiscvInstruction::Pseudo(PseudoInstruction::ZeroFill { bytes: PAGE_BYTES }),
            ]);
        }
        invalidator_pre.extend([
            label(&leaf_page_table_label),
            RiscvInstruction::Pseudo(PseudoInstruction::ZeroFill { bytes: PAGE_BYTES }),
        ]);
        if let Some(replacement_leaf) = &replacement_leaf_page_table_label {
            invalidator_pre.extend([
                label(replacement_leaf),
                RiscvInstruction::Pseudo(PseudoInstruction::ZeroFill { bytes: PAGE_BYTES }),
            ]);
        }
        invalidator_pre.extend([
            label(&request_label),
            RiscvInstruction::Pseudo(PseudoInstruction::ZeroFill { bytes: 4 }),
            label(&acknowledge_label),
            RiscvInstruction::Pseudo(PseudoInstruction::ZeroFill { bytes: 4 }),
            label(&after_data_label),
            decode(&format!("csrrci x{saved_mstatus}, mstatus, 8"))?,
            decode(&format!("csrrs x{saved_mtvec}, mtvec, x0"))?,
            decode(&format!("csrrs x{saved_medeleg}, medeleg, x0"))?,
            decode(&format!("csrrs x{saved_mepc}, mepc, x0"))?,
            decode(&format!("csrrs x{saved_mcause}, mcause, x0"))?,
            decode(&format!("csrrs x{saved_mtval}, mtval, x0"))?,
            decode(&format!("csrrs x{saved_satp}, satp, x0"))?,
            lla(invalidator_scratch.handshake_base, &old_page_label)?,
            protocol_li(
                invalidator_scratch.loaded,
                old_page_value,
                LoadImmediatePurpose::Generic,
                capabilities.xlen,
            )?,
            decode(&format!(
                "{entry_store} x{}, 0(x{})",
                invalidator_scratch.loaded, invalidator_scratch.handshake_base
            ))?,
            lla(invalidator_scratch.handshake_base, &new_page_label)?,
            protocol_li(
                invalidator_scratch.loaded,
                new_page_value,
                LoadImmediatePurpose::Generic,
                capabilities.xlen,
            )?,
            decode(&format!(
                "{entry_store} x{}, 0(x{})",
                invalidator_scratch.loaded, invalidator_scratch.handshake_base
            ))?,
        ]);
        if let Some((
            saved_hstatus,
            saved_vsatp,
            saved_hgatp,
            saved_sepc,
            saved_mtval2,
            saved_mtinst,
            saved_vsstatus,
        )) = saved_virtual_state
        {
            invalidator_pre.extend([
                decode(&format!("csrrs x{saved_hstatus}, hstatus, x0"))?,
                decode(&format!("csrrs x{saved_vsatp}, vsatp, x0"))?,
                decode(&format!("csrrs x{saved_hgatp}, hgatp, x0"))?,
                decode(&format!("csrrs x{saved_sepc}, sepc, x0"))?,
                decode(&format!("csrrs x{saved_mtval2}, mtval2, x0"))?,
                decode(&format!("csrrs x{saved_mtinst}, mtinst, x0"))?,
                decode(&format!("csrrs x{saved_vsstatus}, vsstatus, x0"))?,
                decode("csrrw x0, vsstatus, x0")?,
            ]);
        }

        // Identity-map the root region containing the executable capsule.
        invalidator_pre.extend([
            lla(invalidator_scratch.handshake_base, &root_page_table_label)?,
            lla(invalidator_scratch.loaded, &supervisor_before_label)?,
            decode(&format!(
                "srli x{}, x{}, {root_shift}",
                invalidator_scratch.data, invalidator_scratch.loaded
            ))?,
            decode(&format!(
                "andi x{}, x{}, {root_entry_index_mask}",
                invalidator_scratch.data, invalidator_scratch.data
            ))?,
            decode(&format!(
                "slli x{}, x{}, {entry_shift}",
                invalidator_scratch.data, invalidator_scratch.data
            ))?,
            decode(&format!(
                "add x{}, x{}, x{}",
                invalidator_scratch.handshake_base,
                invalidator_scratch.handshake_base,
                invalidator_scratch.data
            ))?,
            decode(&format!(
                "srli x{}, x{}, {root_shift}",
                invalidator_scratch.data, invalidator_scratch.loaded
            ))?,
            decode(&format!(
                "slli x{}, x{}, {}",
                invalidator_scratch.data,
                invalidator_scratch.data,
                root_shift - 2
            ))?,
            decode(&format!(
                "ori x{}, x{}, {}",
                invalidator_scratch.data,
                invalidator_scratch.data,
                if target_is_g_stage { 0xdf } else { 0xcf }
            ))?,
            decode(&format!(
                "{entry_store} x{}, 0(x{})",
                invalidator_scratch.data, invalidator_scratch.handshake_base
            ))?,
        ]);
        if let Some(replacement_root) = &replacement_root_page_table_label {
            // Root B must keep the capsule executable after reassociation.  It
            // is built independently from root A; sharing a root entry would
            // turn the scenario back into an in-place leaf-PTE transition.
            invalidator_pre.extend([
                lla(invalidator_scratch.handshake_base, replacement_root)?,
                lla(invalidator_scratch.loaded, &supervisor_before_label)?,
                decode(&format!(
                    "srli x{}, x{}, {root_shift}",
                    invalidator_scratch.data, invalidator_scratch.loaded
                ))?,
                decode(&format!(
                    "andi x{}, x{}, {root_entry_index_mask}",
                    invalidator_scratch.data, invalidator_scratch.data
                ))?,
                decode(&format!(
                    "slli x{}, x{}, {entry_shift}",
                    invalidator_scratch.data, invalidator_scratch.data
                ))?,
                decode(&format!(
                    "add x{}, x{}, x{}",
                    invalidator_scratch.handshake_base,
                    invalidator_scratch.handshake_base,
                    invalidator_scratch.data
                ))?,
                decode(&format!(
                    "srli x{}, x{}, {root_shift}",
                    invalidator_scratch.data, invalidator_scratch.loaded
                ))?,
                decode(&format!(
                    "slli x{}, x{}, {}",
                    invalidator_scratch.data,
                    invalidator_scratch.data,
                    root_shift - 2
                ))?,
                decode(&format!(
                    "ori x{}, x{}, {}",
                    invalidator_scratch.data,
                    invalidator_scratch.data,
                    if target_is_g_stage { 0xdf } else { 0xcf }
                ))?,
                decode(&format!(
                    "{entry_store} x{}, 0(x{})",
                    invalidator_scratch.data, invalidator_scratch.handshake_base
                ))?,
            ]);
        }
        if let Some(secondary_root) = &secondary_root_page_table_label {
            // The non-targeted stage remains active and must translate the
            // guest executable capsule.  It receives its own correctly sized
            // and aligned root rather than sharing the primary-stage root.
            invalidator_pre.extend([
                lla(invalidator_scratch.handshake_base, secondary_root)?,
                lla(invalidator_scratch.loaded, &supervisor_before_label)?,
                decode(&format!(
                    "srli x{}, x{}, {root_shift}",
                    invalidator_scratch.data, invalidator_scratch.loaded
                ))?,
                decode(&format!(
                    "andi x{}, x{}, {secondary_root_entry_index_mask}",
                    invalidator_scratch.data, invalidator_scratch.data
                ))?,
                decode(&format!(
                    "slli x{}, x{}, {entry_shift}",
                    invalidator_scratch.data, invalidator_scratch.data
                ))?,
                decode(&format!(
                    "add x{}, x{}, x{}",
                    invalidator_scratch.handshake_base,
                    invalidator_scratch.handshake_base,
                    invalidator_scratch.data
                ))?,
                decode(&format!(
                    "srli x{}, x{}, {root_shift}",
                    invalidator_scratch.data, invalidator_scratch.loaded
                ))?,
                decode(&format!(
                    "slli x{}, x{}, {}",
                    invalidator_scratch.data,
                    invalidator_scratch.data,
                    root_shift - 2
                ))?,
                decode(&format!(
                    "ori x{}, x{}, {}",
                    invalidator_scratch.data,
                    invalidator_scratch.data,
                    if target_is_g_stage { 0xcf } else { 0xdf }
                ))?,
                decode(&format!(
                    "{entry_store} x{}, 0(x{})",
                    invalidator_scratch.data, invalidator_scratch.handshake_base
                ))?,
            ]);
        }

        // Construct an alias root path and valid leaf PTE for the old page.
        invalidator_pre.extend([
            lla(invalidator_scratch.pte_base, &old_page_label)?,
            protocol_li(
                invalidator_scratch.data,
                active_config.virtual_alias_offset_bytes,
                LoadImmediatePurpose::Generic,
                capabilities.xlen,
            )?,
            decode(&format!(
                "add x{}, x{}, x{}",
                invalidator_scratch.pte_base,
                invalidator_scratch.pte_base,
                invalidator_scratch.data
            ))?,
            lla(invalidator_scratch.handshake_base, &root_page_table_label)?,
            decode(&format!(
                "srli x{}, x{}, {root_shift}",
                invalidator_scratch.loaded, invalidator_scratch.pte_base
            ))?,
            decode(&format!(
                "andi x{}, x{}, {root_entry_index_mask}",
                invalidator_scratch.loaded, invalidator_scratch.loaded
            ))?,
            decode(&format!(
                "slli x{}, x{}, {entry_shift}",
                invalidator_scratch.loaded, invalidator_scratch.loaded
            ))?,
            decode(&format!(
                "add x{}, x{}, x{}",
                invalidator_scratch.handshake_base,
                invalidator_scratch.handshake_base,
                invalidator_scratch.loaded
            ))?,
            lla(
                invalidator_scratch.data,
                intermediate_page_table_label
                    .as_deref()
                    .unwrap_or(&leaf_page_table_label),
            )?,
            decode(&format!(
                "srli x{}, x{}, 2",
                invalidator_scratch.data, invalidator_scratch.data
            ))?,
            decode(&format!(
                "ori x{}, x{}, 1",
                invalidator_scratch.data, invalidator_scratch.data
            ))?,
            decode(&format!(
                "{entry_store} x{}, 0(x{})",
                invalidator_scratch.data, invalidator_scratch.handshake_base
            ))?,
        ]);
        if let Some(intermediate) = &intermediate_page_table_label {
            invalidator_pre.extend([
                lla(invalidator_scratch.handshake_base, intermediate)?,
                decode(&format!(
                    "srli x{}, x{}, 21",
                    invalidator_scratch.loaded, invalidator_scratch.pte_base
                ))?,
                decode(&format!(
                    "andi x{}, x{}, 511",
                    invalidator_scratch.loaded, invalidator_scratch.loaded
                ))?,
                decode(&format!(
                    "slli x{}, x{}, 3",
                    invalidator_scratch.loaded, invalidator_scratch.loaded
                ))?,
                decode(&format!(
                    "add x{}, x{}, x{}",
                    invalidator_scratch.handshake_base,
                    invalidator_scratch.handshake_base,
                    invalidator_scratch.loaded
                ))?,
                lla(invalidator_scratch.data, &leaf_page_table_label)?,
                decode(&format!(
                    "srli x{}, x{}, 2",
                    invalidator_scratch.data, invalidator_scratch.data
                ))?,
                decode(&format!(
                    "ori x{}, x{}, 1",
                    invalidator_scratch.data, invalidator_scratch.data
                ))?,
                decode(&format!(
                    "sd x{}, 0(x{})",
                    invalidator_scratch.data, invalidator_scratch.handshake_base
                ))?,
            ]);
        }
        invalidator_pre.extend([
            lla(invalidator_scratch.handshake_base, &leaf_page_table_label)?,
            decode(&format!(
                "srli x{}, x{}, 12",
                invalidator_scratch.loaded, invalidator_scratch.pte_base
            ))?,
            decode(&format!(
                "andi x{}, x{}, {leaf_entry_index_mask}",
                invalidator_scratch.loaded, invalidator_scratch.loaded
            ))?,
            decode(&format!(
                "slli x{}, x{}, {entry_shift}",
                invalidator_scratch.loaded, invalidator_scratch.loaded
            ))?,
            decode(&format!(
                "add x{}, x{}, x{}",
                invalidator_scratch.handshake_base,
                invalidator_scratch.handshake_base,
                invalidator_scratch.loaded
            ))?,
        ]);
        if initial_leaf_pte_flag_bits == 0 {
            invalidator_pre.push(protocol_li(
                invalidator_scratch.data,
                0,
                LoadImmediatePurpose::Generic,
                capabilities.xlen,
            )?);
        } else {
            invalidator_pre.extend([
                lla(invalidator_scratch.data, &old_page_label)?,
                decode(&format!(
                    "srli x{}, x{}, 2",
                    invalidator_scratch.data, invalidator_scratch.data
                ))?,
                decode(&format!(
                    "ori x{}, x{}, {initial_leaf_pte_flag_bits}",
                    invalidator_scratch.data, invalidator_scratch.data
                ))?,
            ]);
        }
        invalidator_pre.push(decode(&format!(
            "{entry_store} x{}, 0(x{})",
            invalidator_scratch.data, invalidator_scratch.handshake_base
        ))?);
        if let (Some(replacement_root), Some(replacement_leaf)) = (
            replacement_root_page_table_label.as_deref(),
            replacement_leaf_page_table_label.as_deref(),
        ) {
            // Root B uses the exact same virtual alias as root A but has an
            // independent root/middle/leaf path.  Its leaf remains zero here:
            // the peer's one original typed SW/SD is the sole operation that
            // materializes the new mapping before root B is installed.
            invalidator_pre.extend([
                lla(invalidator_scratch.handshake_base, replacement_root)?,
                decode(&format!(
                    "srli x{}, x{}, {root_shift}",
                    invalidator_scratch.loaded, invalidator_scratch.pte_base
                ))?,
                decode(&format!(
                    "andi x{}, x{}, {root_entry_index_mask}",
                    invalidator_scratch.loaded, invalidator_scratch.loaded
                ))?,
                decode(&format!(
                    "slli x{}, x{}, {entry_shift}",
                    invalidator_scratch.loaded, invalidator_scratch.loaded
                ))?,
                decode(&format!(
                    "add x{}, x{}, x{}",
                    invalidator_scratch.handshake_base,
                    invalidator_scratch.handshake_base,
                    invalidator_scratch.loaded
                ))?,
                lla(
                    invalidator_scratch.data,
                    replacement_intermediate_page_table_label
                        .as_deref()
                        .unwrap_or(replacement_leaf),
                )?,
                decode(&format!(
                    "srli x{}, x{}, 2",
                    invalidator_scratch.data, invalidator_scratch.data
                ))?,
                decode(&format!(
                    "ori x{}, x{}, 1",
                    invalidator_scratch.data, invalidator_scratch.data
                ))?,
                decode(&format!(
                    "{entry_store} x{}, 0(x{})",
                    invalidator_scratch.data, invalidator_scratch.handshake_base
                ))?,
            ]);
            if let Some(replacement_intermediate) = &replacement_intermediate_page_table_label {
                invalidator_pre.extend([
                    lla(invalidator_scratch.handshake_base, replacement_intermediate)?,
                    decode(&format!(
                        "srli x{}, x{}, 21",
                        invalidator_scratch.loaded, invalidator_scratch.pte_base
                    ))?,
                    decode(&format!(
                        "andi x{}, x{}, 511",
                        invalidator_scratch.loaded, invalidator_scratch.loaded
                    ))?,
                    decode(&format!(
                        "slli x{}, x{}, 3",
                        invalidator_scratch.loaded, invalidator_scratch.loaded
                    ))?,
                    decode(&format!(
                        "add x{}, x{}, x{}",
                        invalidator_scratch.handshake_base,
                        invalidator_scratch.handshake_base,
                        invalidator_scratch.loaded
                    ))?,
                    lla(invalidator_scratch.data, replacement_leaf)?,
                    decode(&format!(
                        "srli x{}, x{}, 2",
                        invalidator_scratch.data, invalidator_scratch.data
                    ))?,
                    decode(&format!(
                        "ori x{}, x{}, 1",
                        invalidator_scratch.data, invalidator_scratch.data
                    ))?,
                    decode(&format!(
                        "sd x{}, 0(x{})",
                        invalidator_scratch.data, invalidator_scratch.handshake_base
                    ))?,
                ]);
            }
        }
        if translation_stage == CrossHartActiveTranslationStage::TwoStageGStage {
            // VSATP is Bare only in the single-stage G family.  With both
            // stages active, map the guest virtual alias to the same GPA via
            // a VS-stage identity superpage; the primary G-stage leaf remains
            // the only peer-modified PTE.
            let secondary_root = secondary_root_page_table_label
                .as_deref()
                .expect("two-stage G target has a VS-stage root");
            invalidator_pre.extend([
                lla(invalidator_scratch.handshake_base, secondary_root)?,
                decode(&format!(
                    "srli x{}, x{}, {root_shift}",
                    invalidator_scratch.loaded, invalidator_scratch.pte_base
                ))?,
                decode(&format!(
                    "andi x{}, x{}, {secondary_root_entry_index_mask}",
                    invalidator_scratch.loaded, invalidator_scratch.loaded
                ))?,
                decode(&format!(
                    "slli x{}, x{}, {entry_shift}",
                    invalidator_scratch.loaded, invalidator_scratch.loaded
                ))?,
                decode(&format!(
                    "add x{}, x{}, x{}",
                    invalidator_scratch.handshake_base,
                    invalidator_scratch.handshake_base,
                    invalidator_scratch.loaded
                ))?,
                decode(&format!(
                    "srli x{}, x{}, {root_shift}",
                    invalidator_scratch.data, invalidator_scratch.pte_base
                ))?,
                decode(&format!(
                    "slli x{}, x{}, {}",
                    invalidator_scratch.data,
                    invalidator_scratch.data,
                    root_shift - 2
                ))?,
                decode(&format!(
                    "ori x{}, x{}, 207",
                    invalidator_scratch.data, invalidator_scratch.data
                ))?,
                decode(&format!(
                    "{entry_store} x{}, 0(x{})",
                    invalidator_scratch.data, invalidator_scratch.handshake_base
                ))?,
            ]);
        }
        invalidator_pre.extend([
            lla(invalidator_scratch.data, &first_trap_label)?,
            decode(&format!("csrrw x0, mtvec, x{}", invalidator_scratch.data))?,
            decode("csrrw x0, medeleg, x0")?,
            lla(invalidator_scratch.data, &root_page_table_label)?,
            decode(&format!(
                "srli x{}, x{}, 12",
                invalidator_scratch.data, invalidator_scratch.data
            ))?,
            protocol_li(
                invalidator_scratch.loaded,
                satp_mode | primary_identifier_bits,
                LoadImmediatePurpose::CsrValue,
                capabilities.xlen,
            )?,
            decode(&format!(
                "or x{}, x{}, x{}",
                invalidator_scratch.data, invalidator_scratch.data, invalidator_scratch.loaded
            ))?,
        ]);
        match translation_stage {
            CrossHartActiveTranslationStage::HostSatp => {
                invalidator_pre.extend([
                    decode(&format!("csrrw x0, satp, x{}", invalidator_scratch.data))?,
                    decode("sfence.vma x0, x0")?,
                    lla(invalidator_scratch.data, &supervisor_before_label)?,
                    decode(&format!("csrrw x0, mepc, x{}", invalidator_scratch.data))?,
                    protocol_li(
                        invalidator_scratch.data,
                        0x800,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!("csrrw x0, mstatus, x{}", invalidator_scratch.data))?,
                    decode("mret")?,
                    decode("ebreak")?,
                ]);
            }
            CrossHartActiveTranslationStage::VsStage => {
                invalidator_pre.extend([
                    decode("csrrw x0, satp, x0")?,
                    decode("sfence.vma x0, x0")?,
                    decode("csrrw x0, hgatp, x0")?,
                    decode("hfence.gvma x0, x0")?,
                    decode(&format!("csrrw x0, vsatp, x{}", invalidator_scratch.data))?,
                    decode("hfence.vvma x0, x0")?,
                    lla(invalidator_scratch.data, &hypervisor_before_label)?,
                    decode(&format!("csrrw x0, mepc, x{}", invalidator_scratch.data))?,
                    protocol_li(
                        invalidator_scratch.data,
                        0x900,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!("csrrw x0, mstatus, x{}", invalidator_scratch.data))?,
                    decode("mret")?,
                    decode("ebreak")?,
                    RiscvInstruction::Pseudo(PseudoInstruction::Align { bytes: 4 }),
                    label(&hypervisor_before_label),
                    protocol_li(
                        invalidator_scratch.data,
                        0x180,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!("csrrw x0, hstatus, x{}", invalidator_scratch.data))?,
                    lla(invalidator_scratch.data, &supervisor_before_label)?,
                    decode(&format!("csrrw x0, sepc, x{}", invalidator_scratch.data))?,
                    decode("sret")?,
                    decode("ebreak")?,
                ]);
            }
            CrossHartActiveTranslationStage::GStage => {
                invalidator_pre.extend([
                    decode("csrrw x0, satp, x0")?,
                    decode("sfence.vma x0, x0")?,
                    decode("csrrw x0, vsatp, x0")?,
                    decode("hfence.vvma x0, x0")?,
                    decode(&format!("csrrw x0, hgatp, x{}", invalidator_scratch.data))?,
                    decode("hfence.gvma x0, x0")?,
                    lla(invalidator_scratch.data, &hypervisor_before_label)?,
                    decode(&format!("csrrw x0, mepc, x{}", invalidator_scratch.data))?,
                    protocol_li(
                        invalidator_scratch.data,
                        0x900,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!("csrrw x0, mstatus, x{}", invalidator_scratch.data))?,
                    decode("mret")?,
                    decode("ebreak")?,
                    RiscvInstruction::Pseudo(PseudoInstruction::Align { bytes: 4 }),
                    label(&hypervisor_before_label),
                    protocol_li(
                        invalidator_scratch.data,
                        0x180,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!("csrrw x0, hstatus, x{}", invalidator_scratch.data))?,
                    lla(invalidator_scratch.data, &supervisor_before_label)?,
                    decode(&format!("csrrw x0, sepc, x{}", invalidator_scratch.data))?,
                    decode("sret")?,
                    decode("ebreak")?,
                ]);
            }
            CrossHartActiveTranslationStage::TwoStageVsStage => {
                let secondary_root = secondary_root_page_table_label
                    .as_deref()
                    .expect("two-stage VS target has a G-stage root");
                invalidator_pre.extend([
                    decode("csrrw x0, satp, x0")?,
                    decode("sfence.vma x0, x0")?,
                    decode(&format!("csrrw x0, vsatp, x{}", invalidator_scratch.data))?,
                    decode("hfence.vvma x0, x0")?,
                    lla(invalidator_scratch.data, secondary_root)?,
                    decode(&format!(
                        "srli x{}, x{}, 12",
                        invalidator_scratch.data, invalidator_scratch.data
                    ))?,
                    protocol_li(
                        invalidator_scratch.loaded,
                        satp_mode | vmid_bits,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!(
                        "or x{}, x{}, x{}",
                        invalidator_scratch.data,
                        invalidator_scratch.data,
                        invalidator_scratch.loaded
                    ))?,
                    decode(&format!("csrrw x0, hgatp, x{}", invalidator_scratch.data))?,
                    decode("hfence.gvma x0, x0")?,
                    lla(invalidator_scratch.data, &hypervisor_before_label)?,
                    decode(&format!("csrrw x0, mepc, x{}", invalidator_scratch.data))?,
                    protocol_li(
                        invalidator_scratch.data,
                        0x900,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!("csrrw x0, mstatus, x{}", invalidator_scratch.data))?,
                    decode("mret")?,
                    decode("ebreak")?,
                    RiscvInstruction::Pseudo(PseudoInstruction::Align { bytes: 4 }),
                    label(&hypervisor_before_label),
                    protocol_li(
                        invalidator_scratch.data,
                        0x180,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!("csrrw x0, hstatus, x{}", invalidator_scratch.data))?,
                    lla(invalidator_scratch.data, &supervisor_before_label)?,
                    decode(&format!("csrrw x0, sepc, x{}", invalidator_scratch.data))?,
                    decode("sret")?,
                    decode("ebreak")?,
                ]);
            }
            CrossHartActiveTranslationStage::TwoStageGStage => {
                let secondary_root = secondary_root_page_table_label
                    .as_deref()
                    .expect("two-stage G target has a VS-stage root");
                invalidator_pre.extend([
                    decode("csrrw x0, satp, x0")?,
                    decode("sfence.vma x0, x0")?,
                    decode(&format!("csrrw x0, hgatp, x{}", invalidator_scratch.data))?,
                    decode("hfence.gvma x0, x0")?,
                    lla(invalidator_scratch.data, secondary_root)?,
                    decode(&format!(
                        "srli x{}, x{}, 12",
                        invalidator_scratch.data, invalidator_scratch.data
                    ))?,
                    protocol_li(
                        invalidator_scratch.loaded,
                        satp_mode | asid_bits,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!(
                        "or x{}, x{}, x{}",
                        invalidator_scratch.data,
                        invalidator_scratch.data,
                        invalidator_scratch.loaded
                    ))?,
                    decode(&format!("csrrw x0, vsatp, x{}", invalidator_scratch.data))?,
                    decode("hfence.vvma x0, x0")?,
                    lla(invalidator_scratch.data, &hypervisor_before_label)?,
                    decode(&format!("csrrw x0, mepc, x{}", invalidator_scratch.data))?,
                    protocol_li(
                        invalidator_scratch.data,
                        0x900,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!("csrrw x0, mstatus, x{}", invalidator_scratch.data))?,
                    decode("mret")?,
                    decode("ebreak")?,
                    RiscvInstruction::Pseudo(PseudoInstruction::Align { bytes: 4 }),
                    label(&hypervisor_before_label),
                    protocol_li(
                        invalidator_scratch.data,
                        0x180,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!("csrrw x0, hstatus, x{}", invalidator_scratch.data))?,
                    lla(invalidator_scratch.data, &supervisor_before_label)?,
                    decode(&format!("csrrw x0, sepc, x{}", invalidator_scratch.data))?,
                    decode("sret")?,
                    decode("ebreak")?,
                ]);
            }
        }
        invalidator_pre.extend([
            RiscvInstruction::Pseudo(PseudoInstruction::Align { bytes: 4 }),
            label(&supervisor_before_label),
            decode(&format!(
                "{observation_load} x{observation_result}, 0(x{})",
                invalidator_scratch.pte_base
            ))?,
            decode("ecall")?,
            decode("ebreak")?,
            RiscvInstruction::Pseudo(PseudoInstruction::Align { bytes: 4 }),
            label(&first_trap_label),
            lla(invalidator_scratch.data, &machine_after_first_label)?,
            decode(&format!("csrrw x0, mepc, x{}", invalidator_scratch.data))?,
            protocol_li(
                invalidator_scratch.data,
                0x1800,
                LoadImmediatePurpose::CsrValue,
                capabilities.xlen,
            )?,
            decode(&format!("csrrw x0, mstatus, x{}", invalidator_scratch.data))?,
            decode("mret")?,
            label(&machine_after_first_label),
        ]);
        if address_register.is_some() {
            invalidator_pre.push(if target_is_g_stage {
                decode(&format!(
                    "srli x{}, x{}, 2",
                    invalidator_scratch.address, invalidator_scratch.pte_base
                ))?
            } else {
                decode(&format!(
                    "addi x{}, x{}, 0",
                    invalidator_scratch.address, invalidator_scratch.pte_base
                ))?
            });
        }
        if identifier_register.is_some() {
            invalidator_pre.push(protocol_li(
                invalidator_scratch.identifier,
                u64::from(if target_is_g_stage { vmid } else { asid }),
                LoadImmediatePurpose::Generic,
                capabilities.xlen,
            )?);
        }
        if let (Some(remote_handler), Some(remote_wait), Some(remote_mmio_address)) = (
            remote_ipi_handler_label.as_deref(),
            remote_wait_label.as_deref(),
            remote_ipi_mmio_address,
        ) {
            // Clear a stale platform request before enabling MSIE, install the
            // interrupt entry, publish the peer request, then jump over the
            // handler into a bounded wait.  The interrupt handler only records
            // delivery and returns: the original invalidation target runs in
            // the normal M-mode continuation, so a target illegal-instruction
            // trap cannot overwrite the outer interrupt's mepc/mstatus state.
            // Both delivery and timeout converge on one target label.
            invalidator_pre.extend([
                protocol_li(
                    invalidator_scratch.handshake_base,
                    remote_mmio_address,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                protocol_li(
                    invalidator_scratch.loaded,
                    0,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                decode(&format!(
                    "sw x{}, 0(x{})",
                    invalidator_scratch.loaded, invalidator_scratch.handshake_base
                ))?,
                protocol_li(
                    invalidator_scratch.signal,
                    0,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                protocol_li(
                    invalidator_scratch.counter,
                    0,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                lla(invalidator_scratch.data, remote_handler)?,
                decode(&format!("csrrw x0, mtvec, x{}", invalidator_scratch.data))?,
                protocol_li(
                    invalidator_scratch.data,
                    8,
                    LoadImmediatePurpose::CsrValue,
                    capabilities.xlen,
                )?,
                decode(&format!("csrrs x0, mie, x{}", invalidator_scratch.data))?,
                decode(&format!("csrrs x0, mstatus, x{}", invalidator_scratch.data))?,
                lla(invalidator_scratch.handshake_base, &request_label)?,
                protocol_li(
                    invalidator_scratch.loaded,
                    1,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                decode(&format!(
                    "sw x{}, 0(x{})",
                    invalidator_scratch.loaded, invalidator_scratch.handshake_base
                ))?,
                decode("fence rw, rw")?,
                jump(remote_wait),
                RiscvInstruction::Pseudo(PseudoInstruction::Align { bytes: 4 }),
                label(remote_handler),
                protocol_li(
                    invalidator_scratch.handshake_base,
                    remote_mmio_address,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                protocol_li(
                    invalidator_scratch.loaded,
                    0,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                decode(&format!(
                    "sw x{}, 0(x{})",
                    invalidator_scratch.loaded, invalidator_scratch.handshake_base
                ))?,
                protocol_li(
                    invalidator_scratch.signal,
                    1,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                decode("mret")?,
                RiscvInstruction::Pseudo(PseudoInstruction::Align { bytes: 4 }),
                label(&target_trap_label),
                decode(&format!("csrrs x{}, mepc, x0", invalidator_scratch.data))?,
                decode(&format!(
                    "addi x{}, x{}, 4",
                    invalidator_scratch.data, invalidator_scratch.data
                ))?,
                decode(&format!("csrrw x0, mepc, x{}", invalidator_scratch.data))?,
                decode("mret")?,
                label(&target_execute_label),
            ]);
        } else {
            invalidator_pre.extend([
                lla(invalidator_scratch.handshake_base, &request_label)?,
                protocol_li(
                    invalidator_scratch.signal,
                    1,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                decode(&format!(
                    "sw x{}, 0(x{})",
                    invalidator_scratch.signal, invalidator_scratch.handshake_base
                ))?,
                decode("fence rw, rw")?,
                lla(invalidator_scratch.handshake_base, &acknowledge_label)?,
                protocol_li(
                    invalidator_scratch.counter,
                    u64::from(invalidator_ack_poll_budget),
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                label(&invalidator_wait_label),
                decode(&format!(
                    "lw x{}, 0(x{})",
                    invalidator_scratch.loaded, invalidator_scratch.handshake_base
                ))?,
                bnez(invalidator_scratch.loaded, &invalidator_go_label)?,
                decode(&format!(
                    "addi x{}, x{}, -1",
                    invalidator_scratch.counter, invalidator_scratch.counter
                ))?,
                bnez(invalidator_scratch.counter, &invalidator_wait_label)?,
                label(&invalidator_go_label),
                decode("fence rw, rw")?,
            ]);
            if let Some(replacement_root) = &replacement_root_page_table_label {
                let root_csr = match translation_stage {
                    CrossHartActiveTranslationStage::HostSatp => "satp",
                    CrossHartActiveTranslationStage::VsStage
                    | CrossHartActiveTranslationStage::TwoStageVsStage => "vsatp",
                    CrossHartActiveTranslationStage::GStage
                    | CrossHartActiveTranslationStage::TwoStageGStage => "hgatp",
                };
                // Recycle the exact same ASID/VMID while changing only the
                // targeted stage's root.  No full invalidation is inserted
                // between this CSR write and the requested original target.
                invalidator_pre.extend([
                    lla(invalidator_scratch.data, replacement_root)?,
                    decode(&format!(
                        "srli x{}, x{}, 12",
                        invalidator_scratch.data, invalidator_scratch.data
                    ))?,
                    protocol_li(
                        invalidator_scratch.loaded,
                        satp_mode | primary_identifier_bits,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!(
                        "or x{}, x{}, x{}",
                        invalidator_scratch.data,
                        invalidator_scratch.data,
                        invalidator_scratch.loaded
                    ))?,
                    decode(&format!(
                        "csrrw x0, {root_csr}, x{}",
                        invalidator_scratch.data
                    ))?,
                ]);
            }
            invalidator_pre.extend([
                lla(invalidator_scratch.data, &target_trap_label)?,
                decode(&format!("csrrw x0, mtvec, x{}", invalidator_scratch.data))?,
                jump(&target_execute_label),
                RiscvInstruction::Pseudo(PseudoInstruction::Align { bytes: 4 }),
                label(&target_trap_label),
                decode(&format!("csrrs x{}, mepc, x0", invalidator_scratch.data))?,
                decode(&format!(
                    "addi x{}, x{}, 4",
                    invalidator_scratch.data, invalidator_scratch.data
                ))?,
                decode(&format!("csrrw x0, mepc, x{}", invalidator_scratch.data))?,
                decode("mret")?,
                label(&target_execute_label),
            ]);
        }

        let mut invalidator_post = Vec::new();
        let svinval_sequence_bracketed = append_svinval_bracket(
            target.as_translation_fence_target(),
            capabilities.xlen,
            &mut invalidator_pre,
            &mut invalidator_post,
        )?;
        if let (
            Some(remote_wait),
            Some(remote_wait_loop),
            Some(remote_execute),
            Some(remote_target_done),
            Some(remote_mmio_address),
        ) = (
            remote_wait_label.as_deref(),
            remote_wait_loop_label.as_deref(),
            remote_execute_label.as_deref(),
            remote_target_done_label.as_deref(),
            remote_ipi_mmio_address,
        ) {
            invalidator_post.extend([
                bnez(invalidator_scratch.counter, remote_target_done)?,
                label(remote_wait),
                protocol_li(
                    invalidator_scratch.counter,
                    u64::from(writer_request_poll_budget),
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                label(remote_wait_loop),
                bnez(invalidator_scratch.signal, remote_execute)?,
                decode(&format!(
                    "addi x{}, x{}, -1",
                    invalidator_scratch.counter, invalidator_scratch.counter
                ))?,
                bnez(invalidator_scratch.counter, remote_wait_loop)?,
                label(remote_execute),
                protocol_li(
                    invalidator_scratch.data,
                    8,
                    LoadImmediatePurpose::CsrValue,
                    capabilities.xlen,
                )?,
                decode(&format!("csrrc x0, mie, x{}", invalidator_scratch.data))?,
                decode(&format!("csrrc x0, mstatus, x{}", invalidator_scratch.data))?,
                protocol_li(
                    invalidator_scratch.handshake_base,
                    remote_mmio_address,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                protocol_li(
                    invalidator_scratch.loaded,
                    0,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                decode(&format!(
                    "sw x{}, 0(x{})",
                    invalidator_scratch.loaded, invalidator_scratch.handshake_base
                ))?,
                protocol_li(
                    invalidator_scratch.counter,
                    1,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                lla(invalidator_scratch.data, &target_trap_label)?,
                decode(&format!("csrrw x0, mtvec, x{}", invalidator_scratch.data))?,
                jump(&target_execute_label),
                label(remote_target_done),
            ]);
        }
        if let Some(remote_mmio_address) = remote_ipi_mmio_address {
            invalidator_post.extend([
                lla(invalidator_scratch.handshake_base, &acknowledge_label)?,
                protocol_li(
                    invalidator_scratch.loaded,
                    1,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                decode(&format!(
                    "sw x{}, 0(x{})",
                    invalidator_scratch.loaded, invalidator_scratch.handshake_base
                ))?,
                decode("fence rw, rw")?,
                protocol_li(
                    invalidator_scratch.data,
                    8,
                    LoadImmediatePurpose::CsrValue,
                    capabilities.xlen,
                )?,
                decode(&format!("csrrc x0, mie, x{}", invalidator_scratch.data))?,
                decode(&format!("csrrc x0, mstatus, x{}", invalidator_scratch.data))?,
                protocol_li(
                    invalidator_scratch.handshake_base,
                    remote_mmio_address,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                protocol_li(
                    invalidator_scratch.loaded,
                    0,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                decode(&format!(
                    "sw x{}, 0(x{})",
                    invalidator_scratch.loaded, invalidator_scratch.handshake_base
                ))?,
            ]);
        }
        invalidator_post.extend([
            lla(invalidator_scratch.data, &second_trap_label)?,
            decode(&format!("csrrw x0, mtvec, x{}", invalidator_scratch.data))?,
        ]);
        match translation_stage {
            CrossHartActiveTranslationStage::HostSatp => {
                invalidator_post.extend([
                    lla(invalidator_scratch.data, &supervisor_after_label)?,
                    decode(&format!("csrrw x0, mepc, x{}", invalidator_scratch.data))?,
                    protocol_li(
                        invalidator_scratch.data,
                        0x800,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!("csrrw x0, mstatus, x{}", invalidator_scratch.data))?,
                    decode("mret")?,
                    decode("ebreak")?,
                ]);
            }
            CrossHartActiveTranslationStage::VsStage
            | CrossHartActiveTranslationStage::GStage
            | CrossHartActiveTranslationStage::TwoStageVsStage
            | CrossHartActiveTranslationStage::TwoStageGStage => {
                invalidator_post.extend([
                    lla(invalidator_scratch.data, &hypervisor_after_label)?,
                    decode(&format!("csrrw x0, mepc, x{}", invalidator_scratch.data))?,
                    protocol_li(
                        invalidator_scratch.data,
                        0x900,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!("csrrw x0, mstatus, x{}", invalidator_scratch.data))?,
                    decode("mret")?,
                    decode("ebreak")?,
                    RiscvInstruction::Pseudo(PseudoInstruction::Align { bytes: 4 }),
                    label(&hypervisor_after_label),
                    protocol_li(
                        invalidator_scratch.data,
                        0x180,
                        LoadImmediatePurpose::CsrValue,
                        capabilities.xlen,
                    )?,
                    decode(&format!("csrrw x0, hstatus, x{}", invalidator_scratch.data))?,
                    lla(invalidator_scratch.data, &supervisor_after_label)?,
                    decode(&format!("csrrw x0, sepc, x{}", invalidator_scratch.data))?,
                    decode("sret")?,
                    decode("ebreak")?,
                ]);
            }
        }
        invalidator_post.extend([
            RiscvInstruction::Pseudo(PseudoInstruction::Align { bytes: 4 }),
            label(&supervisor_after_label),
            decode(&format!(
                "{observation_load} x{observation_result}, 0(x{})",
                invalidator_scratch.pte_base
            ))?,
            decode("ecall")?,
            decode("ebreak")?,
            RiscvInstruction::Pseudo(PseudoInstruction::Align { bytes: 4 }),
            label(&second_trap_label),
            lla(invalidator_scratch.data, &machine_resume_label)?,
            decode(&format!("csrrw x0, mepc, x{}", invalidator_scratch.data))?,
            protocol_li(
                invalidator_scratch.data,
                0x1800,
                LoadImmediatePurpose::CsrValue,
                capabilities.xlen,
            )?,
            decode(&format!("csrrw x0, mstatus, x{}", invalidator_scratch.data))?,
            decode("mret")?,
            label(&machine_resume_label),
        ]);
        if let Some((
            saved_hstatus,
            saved_vsatp,
            saved_hgatp,
            saved_sepc,
            saved_mtval2,
            saved_mtinst,
            saved_vsstatus,
        )) = saved_virtual_state
        {
            invalidator_post.extend([
                decode(&format!("csrrw x0, vsatp, x{saved_vsatp}"))?,
                decode("hfence.vvma x0, x0")?,
                decode(&format!("csrrw x0, hgatp, x{saved_hgatp}"))?,
                decode("hfence.gvma x0, x0")?,
                decode(&format!("csrrw x0, mtinst, x{saved_mtinst}"))?,
                decode(&format!("csrrw x0, mtval2, x{saved_mtval2}"))?,
                decode(&format!("csrrw x0, sepc, x{saved_sepc}"))?,
                decode(&format!("csrrw x0, hstatus, x{saved_hstatus}"))?,
                decode(&format!("csrrw x0, vsstatus, x{saved_vsstatus}"))?,
            ]);
        }
        invalidator_post.extend([
            decode(&format!("csrrw x0, satp, x{saved_satp}"))?,
            decode("sfence.vma x0, x0")?,
            decode(&format!("csrrw x0, mtval, x{saved_mtval}"))?,
            decode(&format!("csrrw x0, mcause, x{saved_mcause}"))?,
            decode(&format!("csrrw x0, mepc, x{saved_mepc}"))?,
            decode(&format!("csrrw x0, medeleg, x{saved_medeleg}"))?,
            decode(&format!("csrrw x0, mtvec, x{saved_mtvec}"))?,
            decode(&format!("csrrw x0, mstatus, x{saved_mstatus}"))?,
        ]);
        let invalidator = InstructionSequence {
            pre_instructions: invalidator_pre,
            instruction: decode(&target_assembly)?,
            post_instructions: invalidator_post,
        };

        let mut writer_pre = vec![
            lla(writer_scratch.handshake_base, &request_label)?,
            protocol_li(
                writer_scratch.counter,
                u64::from(writer_request_poll_budget),
                LoadImmediatePurpose::Generic,
                capabilities.xlen,
            )?,
            label(&writer_wait_label),
            decode(&format!(
                "lw x{}, 0(x{})",
                writer_scratch.loaded, writer_scratch.handshake_base
            ))?,
            bnez(writer_scratch.loaded, &writer_go_label)?,
            decode(&format!(
                "addi x{}, x{}, -1",
                writer_scratch.counter, writer_scratch.counter
            ))?,
            bnez(writer_scratch.counter, &writer_wait_label)?,
            label(&writer_go_label),
            decode(&format!(
                "addi x{}, x{}, 0",
                writer_scratch.signal, writer_scratch.loaded
            ))?,
            lla(
                writer_scratch.pte_base,
                replacement_leaf_page_table_label
                    .as_deref()
                    .unwrap_or(&leaf_page_table_label),
            )?,
            lla(writer_scratch.loaded, &old_page_label)?,
            protocol_li(
                writer_scratch.data,
                active_config.virtual_alias_offset_bytes,
                LoadImmediatePurpose::Generic,
                capabilities.xlen,
            )?,
            decode(&format!(
                "add x{}, x{}, x{}",
                writer_scratch.loaded, writer_scratch.loaded, writer_scratch.data
            ))?,
            decode(&format!(
                "srli x{}, x{}, 12",
                writer_scratch.loaded, writer_scratch.loaded
            ))?,
            decode(&format!(
                "andi x{}, x{}, {leaf_entry_index_mask}",
                writer_scratch.loaded, writer_scratch.loaded
            ))?,
            decode(&format!(
                "slli x{}, x{}, {entry_shift}",
                writer_scratch.loaded, writer_scratch.loaded
            ))?,
            decode(&format!(
                "add x{}, x{}, x{}",
                writer_scratch.pte_base, writer_scratch.pte_base, writer_scratch.loaded
            ))?,
        ];
        if replacement_leaf_pte_flag_bits == 0 {
            writer_pre.push(protocol_li(
                writer_scratch.data,
                0,
                LoadImmediatePurpose::Generic,
                capabilities.xlen,
            )?);
        } else {
            let replacement_page_label = replacement_leaf_physical_page_label
                .as_deref()
                .expect("nonzero replacement leaf flags have a physical page label");
            writer_pre.extend([
                lla(writer_scratch.data, replacement_page_label)?,
                decode(&format!(
                    "srli x{}, x{}, 2",
                    writer_scratch.data, writer_scratch.data
                ))?,
                decode(&format!(
                    "ori x{}, x{}, {replacement_leaf_pte_flag_bits}",
                    writer_scratch.data, writer_scratch.data
                ))?,
            ]);
        }
        let mut writer_post = vec![decode("fence rw, rw")?];
        if let (
            Some(remote_mmio_address),
            Some(send_ipi),
            Some(wait_completion),
            Some(after_ipi),
            Some(ipi),
        ) = (
            remote_ipi_mmio_address,
            writer_send_ipi_label.as_deref(),
            writer_wait_completion_label.as_deref(),
            writer_after_ipi_label.as_deref(),
            remote_ipi,
        ) {
            writer_post.extend([
                bnez(writer_scratch.signal, send_ipi)?,
                jump(after_ipi),
                label(send_ipi),
                protocol_li(
                    writer_scratch.handshake_base,
                    remote_mmio_address,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                protocol_li(
                    writer_scratch.data,
                    u64::from(ipi.machine_software_interrupt_value),
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                decode(&format!(
                    "sw x{}, 0(x{})",
                    writer_scratch.data, writer_scratch.handshake_base
                ))?,
                lla(writer_scratch.handshake_base, &acknowledge_label)?,
                protocol_li(
                    writer_scratch.counter,
                    u64::from(invalidator_ack_poll_budget),
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                label(wait_completion),
                decode(&format!(
                    "lw x{}, 0(x{})",
                    writer_scratch.loaded, writer_scratch.handshake_base
                ))?,
                bnez(writer_scratch.loaded, after_ipi)?,
                decode(&format!(
                    "addi x{}, x{}, -1",
                    writer_scratch.counter, writer_scratch.counter
                ))?,
                bnez(writer_scratch.counter, wait_completion)?,
                label(after_ipi),
            ]);
        } else {
            writer_post.extend([
                lla(writer_scratch.handshake_base, &acknowledge_label)?,
                protocol_li(
                    writer_scratch.signal,
                    1,
                    LoadImmediatePurpose::Generic,
                    capabilities.xlen,
                )?,
                decode(&format!(
                    "sw x{}, 0(x{})",
                    writer_scratch.signal, writer_scratch.handshake_base
                ))?,
            ]);
        }
        let writer = InstructionSequence {
            pre_instructions: writer_pre,
            instruction: decode(&format!(
                "{entry_store} x{}, 0(x{})",
                writer_scratch.data, writer_scratch.pte_base
            ))?,
            post_instructions: writer_post,
        };

        let invalidator_slot = candidate.harts[invalidator_hart].len();
        let writer_slot = candidate.harts[writer_hart].len();
        candidate.harts[invalidator_hart].push(invalidator);
        candidate.harts[writer_hart].push(writer);
        candidate.plan.protected_sequence_indices[invalidator_hart].insert(invalidator_slot);
        candidate.plan.protected_sequence_indices[writer_hart].insert(writer_slot);
        candidate.plan.coupled_slots.push(MultihartCoupledSlot {
            hart_a_id: invalidator_hart as u32,
            hart_a_slot: invalidator_slot,
            hart_b_id: writer_hart as u32,
            hart_b_slot: writer_slot,
            interaction_kind: MultihartInteractionKind::TranslationInvalidation,
            address_topology: None,
            memory_scenario: None,
            hart_a_memory_class: Some(MultihartMemoryAccessClass::PlainLoad),
            hart_b_memory_class: Some(MultihartMemoryAccessClass::PlainStore),
            register_numbers_correlated: false,
            memory_addresses_related: true,
        });
        let scalar_translation_mode = if capabilities.xlen == XLen::X32 {
            "Sv32"
        } else {
            "Sv39"
        };
        let g_translation_mode = if capabilities.xlen == XLen::X32 {
            "Sv32x4"
        } else {
            "Sv39x4"
        };
        let vs_stage_translation_mode = match translation_stage {
            CrossHartActiveTranslationStage::VsStage
            | CrossHartActiveTranslationStage::TwoStageVsStage
            | CrossHartActiveTranslationStage::TwoStageGStage => {
                Some(scalar_translation_mode.to_string())
            }
            CrossHartActiveTranslationStage::HostSatp | CrossHartActiveTranslationStage::GStage => {
                None
            }
        };
        let g_stage_translation_mode = match translation_stage {
            CrossHartActiveTranslationStage::GStage
            | CrossHartActiveTranslationStage::TwoStageVsStage
            | CrossHartActiveTranslationStage::TwoStageGStage => {
                Some(g_translation_mode.to_string())
            }
            CrossHartActiveTranslationStage::HostSatp
            | CrossHartActiveTranslationStage::VsStage => None,
        };
        let (vs_root_page_table_label, vs_root_page_table_bytes) = match translation_stage {
            CrossHartActiveTranslationStage::VsStage
            | CrossHartActiveTranslationStage::TwoStageVsStage => {
                (Some(root_page_table_label.clone()), PAGE_BYTES)
            }
            CrossHartActiveTranslationStage::TwoStageGStage => (
                secondary_root_page_table_label.clone(),
                secondary_root_page_table_bytes,
            ),
            CrossHartActiveTranslationStage::HostSatp | CrossHartActiveTranslationStage::GStage => {
                (None, 0)
            }
        };
        let (g_root_page_table_label, g_root_page_table_bytes) = match translation_stage {
            CrossHartActiveTranslationStage::GStage
            | CrossHartActiveTranslationStage::TwoStageGStage => {
                (Some(root_page_table_label.clone()), 4 * PAGE_BYTES)
            }
            CrossHartActiveTranslationStage::TwoStageVsStage => (
                secondary_root_page_table_label.clone(),
                secondary_root_page_table_bytes,
            ),
            CrossHartActiveTranslationStage::HostSatp
            | CrossHartActiveTranslationStage::VsStage => (None, 0),
        };
        candidate
            .plan
            .cross_hart_active_satp_protocols
            .push(CrossHartActiveSatpProtocolRecord {
                pair_index,
                scenario,
                pte_globality,
                target_kind: target,
                translation_stage,
                operand_scope: scope,
                xlen: capabilities.xlen,
                invalidator_hart_id: invalidator_hart as u32,
                invalidator_slot,
                original_typed_invalidation_opcode: target_assembly
                    .split_whitespace()
                    .next()
                    .expect("active target assembly has a mnemonic")
                    .to_string(),
                writer_hart_id: writer_hart as u32,
                writer_slot,
                original_typed_writer_opcode: entry_store.to_string(),
                translation_mode: if target_is_g_stage {
                    g_translation_mode.to_string()
                } else {
                    scalar_translation_mode.to_string()
                },
                two_stage_translation,
                vs_stage_translation_mode,
                g_stage_translation_mode,
                asid,
                vmid,
                asid_width_bits,
                vmid_width_bits,
                target_identifier_value: identifier_register
                    .map(|_| if target_is_g_stage { vmid } else { asid }),
                target_identifier_zero_value_uses_nonzero_register: identifier_register.is_some()
                    && if target_is_g_stage {
                        vmid == 0
                    } else {
                        asid == 0
                    },
                virtual_alias_offset_bytes: active_config.virtual_alias_offset_bytes,
                old_page_label,
                new_page_label,
                root_page_table_label: root_page_table_label.clone(),
                root_page_table_bytes,
                identifier_reuse_root_reassociation,
                replacement_root_page_table_label: replacement_root_page_table_label.clone(),
                replacement_root_page_table_bytes: if identifier_reuse_root_reassociation {
                    root_page_table_bytes
                } else {
                    0
                },
                replacement_intermediate_page_table_label:
                    replacement_intermediate_page_table_label.clone(),
                replacement_leaf_page_table_label: replacement_leaf_page_table_label.clone(),
                recycled_identifier_value: identifier_reuse_root_reassociation
                    .then_some(if target_is_g_stage { vmid } else { asid }),
                root_reassociation_precedes_original_target: identifier_reuse_root_reassociation,
                same_virtual_alias_across_roots: identifier_reuse_root_reassociation,
                distinct_root_page_tables: identifier_reuse_root_reassociation
                    && replacement_root_page_table_label
                        .as_ref()
                        .is_some_and(|replacement| replacement != &root_page_table_label),
                vs_root_page_table_label,
                vs_root_page_table_bytes,
                g_root_page_table_label,
                g_root_page_table_bytes,
                intermediate_page_table_label,
                leaf_page_table_label,
                leaf_pte_entry_offset_bytes: None,
                leaf_pte_index_derived_from_virtual_alias_at_runtime: true,
                old_page_value,
                new_page_value,
                old_leaf_pte_value: None,
                new_leaf_pte_value: None,
                leaf_pte_flag_bits: replacement_leaf_pte_flag_bits,
                initial_leaf_pte_flag_bits,
                replacement_leaf_pte_flag_bits,
                permission_transition: scenario.is_permission_transition(),
                initial_leaf_physical_page_label,
                replacement_leaf_physical_page_label,
                physical_leaf_target_changed,
                initial_leaf_pte_global: scenario.initial_leaf_pte_flag_bits() != 0
                    && pte_globality.is_global(),
                replacement_leaf_pte_global: scenario.replacement_leaf_pte_flag_bits() != 0
                    && pte_globality.is_global(),
                identifier_scoped_invalidation_excludes_global_mappings,
                second_load_allows_stale_global_translation,
                first_load_expectation,
                second_load_expectation,
                request_label,
                acknowledge_label,
                invalidator_ack_poll_budget,
                writer_request_poll_budget,
                address_register,
                identifier_register,
                guest_physical_address_operand_shift: if target_is_g_stage { 2 } else { 0 },
                old_result_register: observation_result,
                new_result_register: observation_result,
                observation_results_are_record_only: true,
                svinval_sequence_bracketed,
                first_load_precedes_peer_request: true,
                peer_store_requested_before_target: true,
                active_translation_mapping: true,
                virtualized_execution: translation_stage.uses_virtualized_execution(),
                hgatp_bare_during_observation: translation_stage
                    == CrossHartActiveTranslationStage::VsStage,
                vsatp_bare_during_observation: translation_stage
                    == CrossHartActiveTranslationStage::GStage,
                remote_ipi_mmio_address,
                remote_ipi_value: remote_ipi.map(|ipi| ipi.machine_software_interrupt_value),
                remote_ipi_handler_label,
                remote_ipi_target_acknowledge_label: remote_target_acknowledge_label,
                remote_ipi_poll_budget: remote_ipi.map(|_| writer_request_poll_budget),
                remote_ipi_writer_completion_wait_label: writer_wait_completion_label,
                remote_ipi_completion_poll_budget: remote_ipi.map(|_| invalidator_ack_poll_budget),
                remote_ipi_bounded_direct_fallback: remote_ipi.is_some(),
                local_invalidation_only: remote_ipi.is_none(),
                remote_shootdown: remote_ipi.is_some(),
                active_supervisor_load_count: 2,
                machine_csr_state_restored: true,
                generator_waits_are_bounded: true,
                invalidator_helper_registers: invalidator_scratch.registers(),
                writer_helper_registers: writer_scratch.registers(),
                invalidator_state_helper_registers: state_helpers,
            });
    }
    candidate.plan.final_slot_counts = candidate.harts.iter().map(Vec::len).collect();
    candidate.plan.generator_loops_are_bounded = true;
    *program = candidate;
    Ok(())
}

fn relocate_sequence_to_effective_address(
    sequence: &InstructionSequence<RiscvInstruction>,
    effective_address: u64,
) -> Option<InstructionSequence<RiscvInstruction>> {
    let memory = sequence.instruction.memory_operands().into_iter().next()?;
    let offset = memory.offset_value.unwrap_or(0);
    let base_register = PhysicalRegisterKey::from(memory.base_register?.register);
    let base = if offset >= 0 {
        effective_address.checked_sub(offset as u64)?
    } else {
        effective_address.checked_add(offset.unsigned_abs())?
    };
    let mut relocated = sequence.clone();
    set_base_immediate(&mut relocated, base_register, base);
    first_effective_address(&relocated)
        .is_some_and(|(observed, _, _)| observed == effective_address)
        .then_some(relocated)
}

/// Attach bounded external-store wake pressure to original WRS.STO targets.
/// WRS.NTO remains in its supervisor-TW trap capsule because a missing writer
/// must never manufacture an unbounded generator-owned wait.
pub fn append_bounded_cross_hart_zawrs_protocols_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    capabilities: MultihartIsaCapabilities,
    rng: &mut R,
) -> Result<(), RandomGenerationError> {
    let Some(zawrs_config) = &config.cross_hart_zawrs_config else {
        return Ok(());
    };
    config.validate()?;
    random_config.validate()?;
    if !capabilities.zawrs {
        return Err(RandomGenerationError::new(
            "cross-hart Zawrs protocol",
            "every configured Zawrs scenario requires the explicit Zawrs capability",
        ));
    }
    if zawrs_config
        .scenarios
        .iter()
        .any(|scenario| scenario.establishes_reservation())
        && !capabilities.zalrsc
    {
        return Err(RandomGenerationError::new(
            "cross-hart Zawrs protocol",
            "a configured reservation-bearing Zawrs scenario requires the explicit Zalrsc capability",
        ));
    }
    let mut candidate = program.clone();
    let mut reserved = candidate.plan.protected_sequence_indices.clone();
    let mut scheduled = Vec::with_capacity(zawrs_config.pair_count);
    while scheduled.len() < zawrs_config.pair_count {
        let mut cycle = zawrs_config.scenarios.clone();
        cycle.shuffle(rng);
        let remaining = zawrs_config.pair_count - scheduled.len();
        scheduled.extend(cycle.into_iter().take(remaining));
    }

    for (pair_index, scenario) in scheduled.into_iter().enumerate() {
        let protected = &reserved;
        let mut waits = candidate
            .harts
            .iter()
            .enumerate()
            .flat_map(|(hart_id, hart)| {
                hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                    (!protected[hart_id].contains(&slot)
                        && sequence_concurrency_class(sequence)
                            == Some(MemoryConcurrencyClass::ReservationWait)
                        && sequence
                            .instruction
                            .sequence_privileged_wait_setup()
                            .is_none())
                    .then_some((hart_id, slot))
                })
            })
            .collect::<Vec<_>>();
        let mut writers = candidate
            .harts
            .iter()
            .enumerate()
            .flat_map(|(hart_id, hart)| {
                hart.iter().enumerate().filter_map(move |(slot, sequence)| {
                    (!protected[hart_id].contains(&slot)
                        && sequence_concurrency_class(sequence)
                            == Some(MemoryConcurrencyClass::PlainStore)
                        && first_effective_address(sequence)
                            .is_some_and(|(_, width, _)| width == 4))
                    .then_some((hart_id, slot))
                })
            })
            .collect::<Vec<_>>();
        waits.shuffle(rng);
        writers.shuffle(rng);
        let Some((victim_hart, wait_slot, writer_hart, writer_slot)) = waits
            .iter()
            .flat_map(|(victim_hart, wait_slot)| {
                writers
                    .iter()
                    .filter_map(move |(writer_hart, writer_slot)| {
                        (*victim_hart != *writer_hart).then_some((
                            *victim_hart,
                            *wait_slot,
                            *writer_hart,
                            *writer_slot,
                        ))
                    })
            })
            .next()
        else {
            return Err(RandomGenerationError::new(
                "cross-hart Zawrs protocol",
                format!(
                    "cannot realize Zawrs pair {}/{} without reusing a protected slot or replacing the requested WRS.STO/plain-store targets",
                    pair_index + 1,
                    zawrs_config.pair_count
                ),
            ));
        };

        let mut addresses = protocol_flag_addresses(
            u64::MAX,
            1,
            random_config.memory_access_config.memory_base_address_range,
        )
        .into_iter()
        .filter(|address| *address % 4 == 0)
        .collect::<Vec<_>>();
        addresses.shuffle(rng);
        let Some(reservation_address) = addresses.first().copied() else {
            return Err(RandomGenerationError::new(
                "cross-hart Zawrs protocol",
                "memory range contains no naturally aligned LR.W reservation address",
            ));
        };
        let (ready_address, acknowledge_address) = if scenario.uses_ready_handshake() {
            let mut handshake_addresses = protocol_flag_addresses(
                reservation_address,
                4,
                random_config.memory_access_config.memory_base_address_range,
            );
            handshake_addresses.shuffle(rng);
            if handshake_addresses.len() < 2 {
                return Err(RandomGenerationError::new(
                    "cross-hart Zawrs protocol",
                    "ExternalStoreAfterReady needs two aligned handshake words outside the reservation word",
                ));
            }
            (Some(handshake_addresses[0]), Some(handshake_addresses[1]))
        } else {
            (None, None)
        };
        let Some(relocated_writer) = relocate_sequence_to_effective_address(
            &candidate.harts[writer_hart][writer_slot],
            reservation_address,
        ) else {
            return Err(RandomGenerationError::new(
                "cross-hart Zawrs protocol",
                "selected writer cannot be relocated to the reservation address",
            ));
        };
        candidate.harts[writer_hart][writer_slot] = relocated_writer;
        let victim_scratch = choose_rendezvous_scratch(
            &candidate.harts[victim_hart][wait_slot],
            random_config,
            rng,
        )?;
        let writer_scratch = choose_rendezvous_scratch(
            &candidate.harts[writer_hart][writer_slot],
            random_config,
            rng,
        )?;
        let budget = rng.random_range(config.poll_budget_range.0..=config.poll_budget_range.1);
        let label_nonce = rng.random::<u64>();
        let delay_label = format!(".Lriscv_zawrs_{label_nonce:016x}_{pair_index}_delay");
        let writer_ready_label =
            format!(".Lriscv_zawrs_{label_nonce:016x}_{pair_index}_writer_ready");
        let victim_ack_loop =
            format!(".Lriscv_zawrs_{label_nonce:016x}_{pair_index}_victim_ack_loop");
        let victim_ack_done =
            format!(".Lriscv_zawrs_{label_nonce:016x}_{pair_index}_victim_ack_done");
        let branch_not_zero = |register: u8, label: String| {
            Ok::<_, RandomGenerationError>(RiscvInstruction::Pseudo(
                PseudoInstruction::BranchNotZero {
                    rs: IntegerRegister::new(register).map_err(|error| {
                        RandomGenerationError::new(
                            "cross-hart Zawrs protocol",
                            format!("invalid branch helper x{register}: {error}"),
                        )
                    })?,
                    label,
                },
            ))
        };
        let label = |name: String| RiscvInstruction::Pseudo(PseudoInstruction::Label { name });
        let original_wait_opcode = candidate.harts[victim_hart][wait_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart Zawrs protocol",
                    "selected wait has no original typed opcode",
                )
            })?
            .to_string();
        let original_writer_opcode = candidate.harts[writer_hart][writer_slot]
            .instruction
            .sequence_catalog_instruction_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "cross-hart Zawrs protocol",
                    "selected writer has no original typed opcode",
                )
            })?
            .to_string();

        let mut victim_prefix = Vec::new();
        if scenario.establishes_reservation() {
            victim_prefix.extend([
                protocol_li(
                    victim_scratch.address,
                    reservation_address,
                    LoadImmediatePurpose::BaseAddress,
                    random_config.isa_profile.xlen,
                )?,
                protocol_decode(
                    &format!("lr.w x0, (x{})", victim_scratch.address),
                    random_config.isa_profile.xlen,
                    "cross-hart Zawrs protocol",
                )?,
            ]);
        }
        if scenario.invalidates_reservation_before_wait() {
            victim_prefix.push(protocol_decode(
                &format!("sc.w x0, x0, (x{})", victim_scratch.address),
                random_config.isa_profile.xlen,
                "cross-hart Zawrs protocol",
            )?);
        }
        if let Some(ready_address) = ready_address {
            victim_prefix.extend([
                protocol_li(
                    victim_scratch.address,
                    ready_address,
                    LoadImmediatePurpose::BaseAddress,
                    random_config.isa_profile.xlen,
                )?,
                protocol_li(
                    victim_scratch.signal,
                    1,
                    LoadImmediatePurpose::Generic,
                    random_config.isa_profile.xlen,
                )?,
                protocol_decode(
                    &format!(
                        "sw x{}, 0(x{})",
                        victim_scratch.signal, victim_scratch.address
                    ),
                    random_config.isa_profile.xlen,
                    "cross-hart Zawrs protocol",
                )?,
                protocol_decode(
                    "fence rw, rw",
                    random_config.isa_profile.xlen,
                    "cross-hart Zawrs protocol",
                )?,
            ]);
        }
        candidate.harts[victim_hart][wait_slot]
            .pre_instructions
            .splice(0..0, victim_prefix);
        let writer_prefix = if let Some(ready_address) = ready_address {
            vec![
                protocol_li(
                    writer_scratch.address,
                    ready_address,
                    LoadImmediatePurpose::BaseAddress,
                    random_config.isa_profile.xlen,
                )?,
                protocol_li(
                    writer_scratch.counter,
                    u64::from(budget),
                    LoadImmediatePurpose::Generic,
                    random_config.isa_profile.xlen,
                )?,
                label(delay_label.clone()),
                protocol_decode(
                    &format!(
                        "lw x{}, 0(x{})",
                        writer_scratch.loaded, writer_scratch.address
                    ),
                    random_config.isa_profile.xlen,
                    "cross-hart Zawrs protocol",
                )?,
                branch_not_zero(writer_scratch.loaded, writer_ready_label.clone())?,
                protocol_decode(
                    &format!(
                        "addi x{}, x{}, -1",
                        writer_scratch.counter, writer_scratch.counter
                    ),
                    random_config.isa_profile.xlen,
                    "cross-hart Zawrs protocol",
                )?,
                branch_not_zero(writer_scratch.counter, delay_label.clone())?,
                label(writer_ready_label),
                protocol_decode(
                    "fence rw, rw",
                    random_config.isa_profile.xlen,
                    "cross-hart Zawrs protocol",
                )?,
            ]
        } else {
            vec![
                protocol_li(
                    writer_scratch.counter,
                    u64::from(budget),
                    LoadImmediatePurpose::Generic,
                    random_config.isa_profile.xlen,
                )?,
                label(delay_label.clone()),
                protocol_decode(
                    &format!(
                        "addi x{}, x{}, -1",
                        writer_scratch.counter, writer_scratch.counter
                    ),
                    random_config.isa_profile.xlen,
                    "cross-hart Zawrs protocol",
                )?,
                branch_not_zero(writer_scratch.counter, delay_label)?,
            ]
        };
        candidate.harts[writer_hart][writer_slot]
            .pre_instructions
            .splice(0..0, writer_prefix);
        if let Some(acknowledge_address) = acknowledge_address {
            candidate.harts[writer_hart][writer_slot]
                .post_instructions
                .extend([
                    protocol_decode(
                        "fence rw, rw",
                        random_config.isa_profile.xlen,
                        "cross-hart Zawrs protocol",
                    )?,
                    protocol_li(
                        writer_scratch.address,
                        acknowledge_address,
                        LoadImmediatePurpose::BaseAddress,
                        random_config.isa_profile.xlen,
                    )?,
                    protocol_li(
                        writer_scratch.signal,
                        1,
                        LoadImmediatePurpose::Generic,
                        random_config.isa_profile.xlen,
                    )?,
                    protocol_decode(
                        &format!(
                            "sw x{}, 0(x{})",
                            writer_scratch.signal, writer_scratch.address
                        ),
                        random_config.isa_profile.xlen,
                        "cross-hart Zawrs protocol",
                    )?,
                ]);
            candidate.harts[victim_hart][wait_slot]
                .post_instructions
                .extend([
                    protocol_li(
                        victim_scratch.address,
                        acknowledge_address,
                        LoadImmediatePurpose::BaseAddress,
                        random_config.isa_profile.xlen,
                    )?,
                    protocol_li(
                        victim_scratch.counter,
                        u64::from(budget),
                        LoadImmediatePurpose::Generic,
                        random_config.isa_profile.xlen,
                    )?,
                    label(victim_ack_loop.clone()),
                    protocol_decode(
                        &format!(
                            "lw x{}, 0(x{})",
                            victim_scratch.loaded, victim_scratch.address
                        ),
                        random_config.isa_profile.xlen,
                        "cross-hart Zawrs protocol",
                    )?,
                    branch_not_zero(victim_scratch.loaded, victim_ack_done.clone())?,
                    protocol_decode(
                        &format!(
                            "addi x{}, x{}, -1",
                            victim_scratch.counter, victim_scratch.counter
                        ),
                        random_config.isa_profile.xlen,
                        "cross-hart Zawrs protocol",
                    )?,
                    branch_not_zero(victim_scratch.counter, victim_ack_loop)?,
                    label(victim_ack_done),
                ]);
        }

        reserved[victim_hart].insert(wait_slot);
        reserved[writer_hart].insert(writer_slot);
        candidate.plan.protected_sequence_indices[victim_hart].insert(wait_slot);
        candidate.plan.protected_sequence_indices[writer_hart].insert(writer_slot);
        candidate.plan.shared_base_address_sequence_indices[victim_hart].insert(wait_slot);
        candidate.plan.shared_base_address_sequence_indices[writer_hart].insert(writer_slot);
        candidate
            .plan
            .cross_hart_zawrs_protocols
            .push(CrossHartZawrsProtocolRecord {
                pair_index,
                scenario,
                victim_hart_id: victim_hart as u32,
                wait_slot,
                original_typed_wait_opcode: original_wait_opcode,
                writer_hart_id: writer_hart as u32,
                writer_slot,
                original_typed_writer_opcode: original_writer_opcode,
                reservation_address,
                delay_budget: if scenario.uses_ready_handshake() {
                    0
                } else {
                    budget
                },
                victim_address_register: victim_scratch.address,
                writer_delay_register: writer_scratch.counter,
                reservation_state_before_wait: if !scenario.establishes_reservation() {
                    CrossHartZawrsReservationState::NotEstablished
                } else if scenario.invalidates_reservation_before_wait() {
                    CrossHartZawrsReservationState::InvalidatedBeforeWait
                } else {
                    CrossHartZawrsReservationState::EstablishedBeforeWait
                },
                ready_address,
                acknowledge_address,
                handshake_poll_budget: if scenario.uses_ready_handshake() {
                    budget
                } else {
                    0
                },
                writer_access_width_bytes: 4,
                victim_helper_registers: victim_scratch.registers(),
                writer_helper_registers: writer_scratch.registers(),
                continuation_policy: if scenario.establishes_reservation()
                    && !scenario.invalidates_reservation_before_wait()
                {
                    CrossHartZawrsContinuationPolicy::ShortTimeoutSpuriousOrExternalStore
                } else {
                    CrossHartZawrsContinuationPolicy::ShortTimeoutOrSpuriousReturn
                },
            });
    }
    candidate.plan.generator_loops_are_bounded = true;
    *program = candidate;
    Ok(())
}

/// Append bounded cross-hart LR/SC invalidation capsules to a generated
/// program.  Every configured scenario is cycled before repetition; every
/// poll and SC retry has a local countdown and a finite continuation path.
pub fn append_bounded_cross_hart_lr_sc_protocols_with_rng<R: rand::Rng>(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    capabilities: MultihartIsaCapabilities,
    rng: &mut R,
) -> Result<(), RandomGenerationError> {
    config.validate()?;
    random_config.validate()?;
    if config.cross_hart_lr_sc_pair_count == 0 {
        return Ok(());
    }
    validate_protocol_capabilities(config, capabilities)?;
    config.validate_hart_count(program.harts.len() as u32)?;
    if capabilities.xlen == XLen::X32 && config.poll_budget_range.1 > i32::MAX as u32 {
        return Err(RandomGenerationError::new(
            "cross-hart LR/SC protocol",
            format!(
                "RV32 poll budget maximum {} exceeds i32::MAX",
                config.poll_budget_range.1
            ),
        ));
    }
    let scratch = choose_protocol_scratch(random_config, rng)?;
    let mut scheduled = Vec::with_capacity(config.cross_hart_lr_sc_pair_count);
    while scheduled.len() < config.cross_hart_lr_sc_pair_count {
        let mut cycle = config.cross_hart_lr_sc_scenarios.clone();
        cycle.shuffle(rng);
        let remaining = config.cross_hart_lr_sc_pair_count - scheduled.len();
        scheduled.extend(cycle.into_iter().take(remaining));
    }
    let graph = program
        .plan
        .interaction_graph
        .unwrap_or(MultihartInteractionGraph::Ring);
    let mut protocol_edges = interaction_graph_edges(program.harts.len(), graph, rng);
    let mut assigned_edges = Vec::with_capacity(config.cross_hart_lr_sc_pair_count);
    while assigned_edges.len() < config.cross_hart_lr_sc_pair_count {
        protocol_edges.shuffle(rng);
        let remaining = config.cross_hart_lr_sc_pair_count - assigned_edges.len();
        assigned_edges.extend(protocol_edges.iter().copied().take(remaining));
    }

    const ORDERINGS: [&str; 4] = ["", ".aq", ".rl", ".aqrl"];
    for (pair_index, (scenario, (mut victim_hart, mut aggressor_hart))) in
        scheduled.into_iter().zip(assigned_edges).enumerate()
    {
        if rng.random::<bool>() {
            std::mem::swap(&mut victim_hart, &mut aggressor_hart);
        }
        let victim_width = match capabilities.xlen {
            XLen::X32 => ProtocolWidth::Word,
            XLen::X64 if rng.random::<bool>() => ProtocolWidth::Word,
            XLen::X64 => ProtocolWidth::Doubleword,
        };
        if capabilities.xlen == XLen::X32 && scenario.uses_mixed_width_writer() {
            return Err(RandomGenerationError::new(
                "cross-hart LR/SC protocol",
                format!("{scenario:?} is an RV64-only mixed-width scenario"),
            ));
        }
        let writer_width = if scenario.uses_mixed_width_writer() {
            match victim_width {
                ProtocolWidth::Word => ProtocolWidth::Doubleword,
                ProtocolWidth::Doubleword => ProtocolWidth::Word,
            }
        } else {
            victim_width
        };
        let ordering = |rng: &mut R| ORDERINGS[rng.random_range(0..ORDERINGS.len())];
        let poll_budget = rng.random_range(config.poll_budget_range.0..=config.poll_budget_range.1);
        let data_value = match capabilities.xlen {
            XLen::X32 => i64::from(rng.random::<i32>()),
            XLen::X64 => rng.random::<i64>(),
        };
        let (victim, aggressor) = build_bounded_lr_sc_protocol(
            pair_index,
            scenario,
            victim_width,
            writer_width,
            config.lr_sc_reservation_set_strategy,
            [ordering(rng), ordering(rng), ordering(rng), ordering(rng)],
            data_value,
            scratch,
            poll_budget,
            capabilities.xlen,
        )?;
        let victim_slot = program.harts[victim_hart].len();
        let aggressor_slot = program.harts[aggressor_hart].len();
        let victim_mnemonic = victim.instruction.to_string();
        let aggressor_mnemonic = aggressor.instruction.to_string();
        program.harts[victim_hart].push(victim);
        program.harts[aggressor_hart].push(aggressor);
        program.plan.coupled_slots.push(MultihartCoupledSlot {
            hart_a_id: victim_hart as u32,
            hart_a_slot: victim_slot,
            hart_b_id: aggressor_hart as u32,
            hart_b_slot: aggressor_slot,
            interaction_kind: MultihartInteractionKind::ReservationInvalidation,
            address_topology: Some(
                if scenario.writes_different_address_within_reservation_set() {
                    MultihartAddressTopology::SameCacheLine
                } else {
                    MultihartAddressTopology::SameAddress
                },
            ),
            memory_scenario: None,
            hart_a_memory_class: None,
            hart_b_memory_class: None,
            register_numbers_correlated: true,
            memory_addresses_related: true,
        });
        program.plan.protected_sequence_indices[victim_hart].insert(victim_slot);
        program.plan.protected_sequence_indices[aggressor_hart].insert(aggressor_slot);
        program
            .plan
            .cross_hart_lr_sc_protocols
            .push(CrossHartLrScProtocolRecord {
                pair_index,
                scenario,
                reservation_set_strategy: config.lr_sc_reservation_set_strategy,
                writer_address_offset: if scenario.writes_different_address_within_reservation_set()
                {
                    victim_width.bytes()
                } else {
                    0
                },
                victim_hart_id: victim_hart as u32,
                victim_slot,
                aggressor_hart_id: aggressor_hart as u32,
                aggressor_slot,
                access_width_bytes: victim_width.bytes(),
                victim_access_width_bytes: victim_width.bytes(),
                writer_access_width_bytes: writer_width.bytes(),
                victim_mnemonic,
                aggressor_mnemonic,
                poll_budget,
                writer_interference_count: u32::from(scenario.has_reservation_set_writer()),
                writer_stops_before_victim_retry: scenario.writer_stops_before_victim_retry(),
                victim_retry_budget: if scenario.uses_finite_victim_retry() {
                    poll_budget
                } else {
                    0
                },
                request_label: format!(".Lriscv_cross_hart_lr_sc_{pair_index}_request"),
                acknowledge_label: format!(".Lriscv_cross_hart_lr_sc_{pair_index}_acknowledge"),
                writer_done_label: format!(".Lriscv_cross_hart_lr_sc_{pair_index}_writer_done"),
                victim_helper_registers: scratch.registers(),
                aggressor_helper_registers: scratch.registers(),
                expected_sc_policy: if scenario.uses_finite_victim_retry() {
                    CrossHartScPolicy::FiniteRetryRecordOnly
                } else {
                    CrossHartScPolicy::SingleAttemptRecordOnly
                },
            });
    }
    program.plan.final_slot_counts = program.harts.iter().map(Vec::len).collect();
    program.plan.generator_loops_are_bounded = true;
    Ok(())
}

fn validate_protocol_capabilities(
    config: &MultihartSequenceConfig,
    capabilities: MultihartIsaCapabilities,
) -> Result<(), RandomGenerationError> {
    if !capabilities.zalrsc {
        return Err(RandomGenerationError::new(
            "cross-hart LR/SC protocol",
            "Zalrsc was not present in the exact enabled extension set",
        ));
    }
    if config
        .cross_hart_lr_sc_scenarios
        .iter()
        .any(|scenario| scenario.uses_amo_writer())
        && !capabilities.zaamo
    {
        return Err(RandomGenerationError::new(
            "cross-hart LR/SC protocol",
            "an AMO writer was requested but Zaamo was not present in the exact enabled extension set",
        ));
    }
    if capabilities.xlen == XLen::X32
        && config
            .cross_hart_lr_sc_scenarios
            .iter()
            .any(|scenario| scenario.uses_mixed_width_writer())
    {
        return Err(RandomGenerationError::new(
            "cross-hart LR/SC protocol",
            "mixed-width overlapping LR/SC interference scenarios require RV64",
        ));
    }
    match config.lr_sc_reservation_set_strategy {
        Some(LrScReservationSetStrategy::NaturallyAligned64Bytes)
            if !(capabilities.za64rs && capabilities.za128rs) =>
        {
            Err(RandomGenerationError::new(
                "cross-hart LR/SC protocol",
                "64-byte reservation shape requires exact Za64rs + Za128rs capabilities",
            ))
        }
        Some(LrScReservationSetStrategy::NaturallyAligned128Bytes)
            if !capabilities.za128rs || capabilities.za64rs =>
        {
            Err(RandomGenerationError::new(
                "cross-hart LR/SC protocol",
                "128-byte reservation shape requires Za128rs and conflicts with Za64rs",
            ))
        }
        Some(LrScReservationSetStrategy::Unknown) => Err(RandomGenerationError::new(
            "cross-hart LR/SC protocol",
            "Unknown reservation-set strategy cannot authorize a protocol",
        )),
        _ => Ok(()),
    }
}

fn choose_protocol_scratch<R: rand::Rng>(
    config: &RandomConfig,
    rng: &mut R,
) -> Result<ProtocolScratch, RandomGenerationError> {
    let mut bases = (config
        .memory_access_config
        .memory_base_register_number_range
        .0
        ..=config
            .memory_access_config
            .memory_base_register_number_range
            .1)
        .filter(|register| *register != 0)
        .collect::<Vec<_>>();
    bases.shuffle(rng);
    if bases.len() < 2 {
        return Err(RandomGenerationError::new(
            "cross-hart LR/SC protocol",
            format!(
                "requires two configured nonzero memory-base registers, found {}",
                bases.len()
            ),
        ));
    }
    let mut ordinary = (config
        .register_operand_config
        .integer_register_number_range
        .0
        ..=config
            .register_operand_config
            .integer_register_number_range
            .1)
        .filter(|register| *register != 0 && config.integer_register_is_comparable(*register))
        .filter(|register| !bases[..2].contains(register))
        .collect::<Vec<_>>();
    ordinary.shuffle(rng);
    if ordinary.len() < 5 {
        return Err(RandomGenerationError::new(
            "cross-hart LR/SC protocol",
            format!(
                "requires five comparable helper registers distinct from bases, found {}",
                ordinary.len()
            ),
        ));
    }
    Ok(ProtocolScratch {
        target_base: bases[0],
        handshake_base: bases[1],
        data: ordinary[0],
        status: ordinary[1],
        wait_value: ordinary[2],
        signal_value: ordinary[3],
        counter: ordinary[4],
    })
}

#[allow(clippy::too_many_arguments)]
fn build_bounded_lr_sc_protocol(
    pair_index: usize,
    scenario: CrossHartLrScScenario,
    victim_width: ProtocolWidth,
    writer_width: ProtocolWidth,
    reservation_strategy: Option<LrScReservationSetStrategy>,
    orderings: [&str; 4],
    data_value: i64,
    scratch: ProtocolScratch,
    poll_budget: u32,
    xlen: XLen,
) -> Result<
    (
        InstructionSequence<RiscvInstruction>,
        InstructionSequence<RiscvInstruction>,
    ),
    RandomGenerationError,
> {
    let context = match xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let failure = |message| RandomGenerationError::new("cross-hart LR/SC protocol", message);
    let register = |number| {
        IntegerRegister::new(number)
            .map_err(|error| failure(format!("invalid helper x{number}: {error}")))
    };
    let decode = |assembly: &str| {
        RiscvInstruction::decode_asm_with_context(assembly, context)
            .map_err(|error| failure(format!("cannot decode `{assembly}`: {error}")))
    };
    let pseudo = |instruction| RiscvInstruction::Pseudo(instruction);
    let label = |name: &str| {
        pseudo(PseudoInstruction::Label {
            name: name.to_string(),
        })
    };
    let jump = |target: &str| {
        pseudo(PseudoInstruction::Jump {
            label: target.to_string(),
        })
    };
    let bnez = |rs: u8, target: &str| -> Result<RiscvInstruction, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::BranchNotZero {
            rs: register(rs)?,
            label: target.to_string(),
        }))
    };
    let lla = |rd: u8, target: &str| -> Result<RiscvInstruction, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::LoadLabelAddress {
            rd: register(rd)?,
            label: target.to_string(),
        }))
    };
    let li = |rd: u8, value: i64| -> Result<RiscvInstruction, RandomGenerationError> {
        Ok(pseudo(PseudoInstruction::LoadImmediate {
            rd: register(rd)?,
            immediate: match xlen {
                XLen::X32 => XLenImmediate::X32(value as i32),
                XLen::X64 => XLenImmediate::X64(value),
            },
            purpose: LoadImmediatePurpose::Generic,
        }))
    };
    let prefix = format!(".Lriscv_cross_hart_lr_sc_{pair_index}");
    let target = format!("{prefix}_target");
    let writer = if scenario.writes_different_address_within_reservation_set() {
        format!("{prefix}_writer")
    } else {
        target.clone()
    };
    let request = format!("{prefix}_request");
    let acknowledge = format!("{prefix}_acknowledge");
    let after_data = format!("{prefix}_after_data");
    let victim_wait = format!("{prefix}_victim_wait_ack");
    let victim_continue = format!("{prefix}_victim_continue");
    let aggressor_wait = format!("{prefix}_aggressor_wait_request");
    let aggressor_write = format!("{prefix}_aggressor_write");
    let aggressor_retry = format!("{prefix}_aggressor_sc_retry");
    let aggressor_failed = format!("{prefix}_aggressor_sc_failed");
    let writer_done = format!("{prefix}_writer_done");
    let victim_retry_setup = format!("{prefix}_victim_retry_setup");
    let victim_retry = format!("{prefix}_victim_retry");
    let victim_retry_failed = format!("{prefix}_victim_retry_failed");
    let victim_retry_done = format!("{prefix}_victim_retry_done");
    let region_bytes = match reservation_strategy {
        Some(LrScReservationSetStrategy::NaturallyAligned64Bytes) => 64,
        Some(LrScReservationSetStrategy::NaturallyAligned128Bytes) => 128,
        _ => victim_width.bytes().max(writer_width.bytes()),
    };

    let mut victim_pre = vec![
        jump(&after_data),
        pseudo(PseudoInstruction::Align {
            bytes: u32::from(region_bytes.max(8)),
        }),
        label(&target),
    ];
    if scenario.writes_different_address_within_reservation_set() {
        victim_pre.extend([
            pseudo(PseudoInstruction::ZeroFill {
                bytes: u32::from(victim_width.bytes().max(writer_width.bytes())),
            }),
            label(&writer),
            pseudo(PseudoInstruction::ZeroFill {
                bytes: u32::from(region_bytes - victim_width.bytes().max(writer_width.bytes())),
            }),
        ]);
    } else {
        victim_pre.push(pseudo(PseudoInstruction::ZeroFill {
            bytes: u32::from(region_bytes),
        }));
    }
    victim_pre.extend([
        label(&request),
        pseudo(PseudoInstruction::ZeroFill { bytes: 4 }),
        label(&acknowledge),
        pseudo(PseudoInstruction::ZeroFill { bytes: 4 }),
        label(&after_data),
        lla(scratch.target_base, &target)?,
        li(scratch.data, data_value)?,
        decode(&format!(
            "lr.{}{} x0, (x{})",
            victim_width.suffix(),
            orderings[0],
            scratch.target_base
        ))?,
        decode("fence rw, rw")?,
        lla(scratch.handshake_base, &request)?,
        li(scratch.signal_value, 1)?,
        decode(&format!(
            "sw x{}, 0(x{})",
            scratch.signal_value, scratch.handshake_base
        ))?,
        li(scratch.counter, i64::from(poll_budget))?,
        label(&victim_wait),
        lla(scratch.handshake_base, &acknowledge)?,
        decode(&format!(
            "lw x{}, 0(x{})",
            scratch.wait_value, scratch.handshake_base
        ))?,
        bnez(scratch.wait_value, &victim_continue)?,
        decode(&format!(
            "addi x{}, x{}, -1",
            scratch.counter, scratch.counter
        ))?,
        bnez(scratch.counter, &victim_wait)?,
        label(&victim_continue),
        decode("fence rw, rw")?,
    ]);
    let mut victim = InstructionSequence {
        pre_instructions: victim_pre,
        instruction: decode(&format!(
            "sc.{}{} x{}, x{}, (x{})",
            victim_width.suffix(),
            orderings[1],
            scratch.status,
            scratch.data,
            scratch.target_base
        ))?,
        post_instructions: Vec::new(),
    };
    if scenario.uses_finite_victim_retry() {
        victim.post_instructions.extend([
            bnez(scratch.status, &victim_retry_setup)?,
            jump(&victim_retry_done),
            label(&victim_retry_setup),
            li(scratch.counter, i64::from(poll_budget))?,
            label(&victim_retry),
            decode(&format!(
                "lr.{}{} x0, (x{})",
                victim_width.suffix(),
                orderings[0],
                scratch.target_base
            ))?,
            decode(&format!(
                "sc.{}{} x{}, x{}, (x{})",
                victim_width.suffix(),
                orderings[1],
                scratch.status,
                scratch.data,
                scratch.target_base
            ))?,
            bnez(scratch.status, &victim_retry_failed)?,
            jump(&victim_retry_done),
            label(&victim_retry_failed),
            decode(&format!(
                "addi x{}, x{}, -1",
                scratch.counter, scratch.counter
            ))?,
            bnez(scratch.counter, &victim_retry)?,
            label(&victim_retry_done),
        ]);
    }

    let mut aggressor_pre = vec![
        lla(scratch.target_base, &writer)?,
        lla(scratch.handshake_base, &request)?,
        li(scratch.data, !data_value)?,
        li(scratch.counter, i64::from(poll_budget))?,
        label(&aggressor_wait),
        decode(&format!(
            "lw x{}, 0(x{})",
            scratch.wait_value, scratch.handshake_base
        ))?,
        bnez(scratch.wait_value, &aggressor_write)?,
        decode(&format!(
            "addi x{}, x{}, -1",
            scratch.counter, scratch.counter
        ))?,
        bnez(scratch.counter, &aggressor_wait)?,
        label(&aggressor_write),
    ];
    let main_assembly = match protocol_writer(scenario) {
        ProtocolWriter::None => "fence rw, rw".to_string(),
        ProtocolWriter::Store => format!(
            "s{} x{}, 0(x{})",
            writer_width.suffix(),
            scratch.data,
            scratch.target_base
        ),
        ProtocolWriter::Amo => format!(
            "amoswap.{} x0, x{}, (x{})",
            writer_width.suffix(),
            scratch.data,
            scratch.target_base
        ),
        ProtocolWriter::StoreConditional => {
            aggressor_pre.extend([
                li(scratch.counter, i64::from(poll_budget))?,
                label(&aggressor_retry),
                decode(&format!(
                    "lr.{}{} x0, (x{})",
                    writer_width.suffix(),
                    orderings[2],
                    scratch.target_base
                ))?,
            ]);
            format!(
                "sc.{}{} x{}, x{}, (x{})",
                writer_width.suffix(),
                orderings[3],
                scratch.status,
                scratch.data,
                scratch.target_base
            )
        }
    };
    let mut aggressor_post = Vec::new();
    if protocol_writer(scenario) == ProtocolWriter::StoreConditional {
        aggressor_post.extend([
            bnez(scratch.status, &aggressor_failed)?,
            jump(&writer_done),
            label(&aggressor_failed),
            decode(&format!(
                "addi x{}, x{}, -1",
                scratch.counter, scratch.counter
            ))?,
            bnez(scratch.counter, &aggressor_retry)?,
        ]);
    }
    aggressor_post.extend([
        label(&writer_done),
        decode("fence rw, rw")?,
        lla(scratch.handshake_base, &acknowledge)?,
        li(scratch.signal_value, 1)?,
        decode(&format!(
            "sw x{}, 0(x{})",
            scratch.signal_value, scratch.handshake_base
        ))?,
        decode("fence rw, rw")?,
    ]);
    let aggressor = InstructionSequence {
        pre_instructions: aggressor_pre,
        instruction: decode(&main_assembly)?,
        post_instructions: aggressor_post,
    };
    Ok((victim, aggressor))
}

fn sequence_is_atomic_memory_target<T>(sequence: &InstructionSequence<T>) -> bool
where
    T: InstructionSequenceHints + RuntimeOperandAccess,
{
    if sequence.instruction.sequence_lr_sc_operation().is_some() {
        return true;
    }
    sequence_memory_access_class(sequence).is_some_and(class_is_atomic_access)
}

fn sequence_memory_access_class<T>(
    sequence: &InstructionSequence<T>,
) -> Option<MultihartMemoryAccessClass>
where
    T: InstructionSequenceHints + RuntimeOperandAccess,
{
    let has_fixed_memory = sequence
        .instruction
        .memory_operands()
        .into_iter()
        .any(|operand| {
            matches!(
                operand.access,
                RuntimeMemoryAccess::Fixed { .. } | RuntimeMemoryAccess::Prefetch
            )
        });
    if !has_fixed_memory {
        return None;
    }
    let class = sequence
        .instruction
        .sequence_catalog_instruction_name()
        .and_then(lookup_instruction_metadata)
        .and_then(|metadata| metadata.concurrency_semantics())
        .map(|semantics| semantics.class);
    Some(match class {
        Some(MemoryConcurrencyClass::PlainLoad) => MultihartMemoryAccessClass::PlainLoad,
        Some(MemoryConcurrencyClass::PlainStore) => MultihartMemoryAccessClass::PlainStore,
        Some(MemoryConcurrencyClass::AtomicRmw) => MultihartMemoryAccessClass::AtomicRmw,
        Some(MemoryConcurrencyClass::CompareAndSwap) => MultihartMemoryAccessClass::CompareAndSwap,
        Some(MemoryConcurrencyClass::AcquireLoad) => MultihartMemoryAccessClass::AcquireLoad,
        Some(MemoryConcurrencyClass::ReleaseStore) => MultihartMemoryAccessClass::ReleaseStore,
        Some(MemoryConcurrencyClass::PrefetchHint) => MultihartMemoryAccessClass::PrefetchHint,
        _ => MultihartMemoryAccessClass::OtherFixedMemory,
    })
}

fn class_is_atomic_rmw(class: MultihartMemoryAccessClass) -> bool {
    matches!(
        class,
        MultihartMemoryAccessClass::AtomicRmw | MultihartMemoryAccessClass::CompareAndSwap
    )
}

fn class_is_atomic_access(class: MultihartMemoryAccessClass) -> bool {
    class_is_atomic_rmw(class)
        || matches!(
            class,
            MultihartMemoryAccessClass::AcquireLoad | MultihartMemoryAccessClass::ReleaseStore
        )
}

fn pair_matches_memory_scenario(
    left: MultihartMemoryAccessClass,
    right: MultihartMemoryAccessClass,
    scenario: MultihartMemoryInteractionScenario,
) -> bool {
    use MultihartMemoryAccessClass as Class;
    use MultihartMemoryInteractionScenario as Scenario;
    let either = |a, b| (left == a && right == b) || (left == b && right == a);
    match scenario {
        Scenario::PlainLoadLoad => left == Class::PlainLoad && right == Class::PlainLoad,
        Scenario::PlainStoreStore => left == Class::PlainStore && right == Class::PlainStore,
        Scenario::PlainLoadStore => either(Class::PlainLoad, Class::PlainStore),
        Scenario::AtomicAtomic => class_is_atomic_rmw(left) && class_is_atomic_rmw(right),
        Scenario::AtomicWithPlainLoad => {
            (class_is_atomic_rmw(left) && right == Class::PlainLoad)
                || (class_is_atomic_rmw(right) && left == Class::PlainLoad)
        }
        Scenario::AtomicWithPlainStore => {
            (class_is_atomic_rmw(left) && right == Class::PlainStore)
                || (class_is_atomic_rmw(right) && left == Class::PlainStore)
        }
        Scenario::CasWithPlainLoad => either(Class::CompareAndSwap, Class::PlainLoad),
        Scenario::CasWithPlainStore => either(Class::CompareAndSwap, Class::PlainStore),
        Scenario::AcquireRelease => either(Class::AcquireLoad, Class::ReleaseStore),
        Scenario::PrefetchWithStore => {
            (left == Class::PrefetchHint
                && matches!(right, Class::PlainStore | Class::ReleaseStore))
                || (right == Class::PrefetchHint
                    && matches!(left, Class::PlainStore | Class::ReleaseStore))
        }
        Scenario::AnyMemory => true,
    }
}

fn classify_memory_scenario(
    left: MultihartMemoryAccessClass,
    right: MultihartMemoryAccessClass,
) -> MultihartMemoryInteractionScenario {
    for scenario in [
        MultihartMemoryInteractionScenario::AcquireRelease,
        MultihartMemoryInteractionScenario::AtomicAtomic,
        MultihartMemoryInteractionScenario::CasWithPlainLoad,
        MultihartMemoryInteractionScenario::CasWithPlainStore,
        MultihartMemoryInteractionScenario::AtomicWithPlainLoad,
        MultihartMemoryInteractionScenario::AtomicWithPlainStore,
        MultihartMemoryInteractionScenario::PrefetchWithStore,
        MultihartMemoryInteractionScenario::PlainLoadLoad,
        MultihartMemoryInteractionScenario::PlainStoreStore,
        MultihartMemoryInteractionScenario::PlainLoadStore,
    ] {
        if pair_matches_memory_scenario(left, right, scenario) {
            return scenario;
        }
    }
    MultihartMemoryInteractionScenario::AnyMemory
}

fn scenario_has_writer_pressure(scenario: MultihartMemoryInteractionScenario) -> bool {
    matches!(
        scenario,
        MultihartMemoryInteractionScenario::PlainStoreStore
            | MultihartMemoryInteractionScenario::AtomicAtomic
            | MultihartMemoryInteractionScenario::CasWithPlainStore
            | MultihartMemoryInteractionScenario::AtomicWithPlainStore
    )
}

fn hotspot_role_matches(role: HotspotRole, class: MultihartMemoryAccessClass) -> bool {
    use MultihartMemoryAccessClass as Class;
    match role {
        HotspotRole::PlainWriter => class == Class::PlainStore,
        HotspotRole::AtomicWriter => class_is_atomic_rmw(class),
        HotspotRole::AmoWriter => class == Class::AtomicRmw,
        HotspotRole::CasWriter => class == Class::CompareAndSwap,
        HotspotRole::Publisher => matches!(class, Class::PlainStore | Class::ReleaseStore),
        HotspotRole::Reader => matches!(class, Class::PlainLoad | Class::AcquireLoad),
        HotspotRole::AnyMemory => true,
    }
}

fn hotspot_role_patterns(
    scenario: MultihartHotspotScenario,
    participant_count: usize,
) -> Vec<Vec<HotspotRole>> {
    match scenario {
        MultihartHotspotScenario::ManyPlainWriters
        | MultihartHotspotScenario::MixedWidthPlainWriters => {
            vec![vec![HotspotRole::PlainWriter; participant_count]]
        }
        MultihartHotspotScenario::ManyAtomicWriters => {
            vec![vec![HotspotRole::AtomicWriter; participant_count]]
        }
        MultihartHotspotScenario::ManyCasWriters => {
            vec![vec![HotspotRole::CasWriter; participant_count]]
        }
        MultihartHotspotScenario::AmoOperationMix => {
            vec![vec![HotspotRole::AmoWriter; participant_count]]
        }
        MultihartHotspotScenario::CasOutcomePressure => {
            vec![vec![HotspotRole::CasWriter; participant_count]]
        }
        MultihartHotspotScenario::MixedAtomicAndCasWriters => (1..participant_count)
            .map(|cas_count| {
                std::iter::repeat_n(HotspotRole::CasWriter, cas_count)
                    .chain(std::iter::repeat_n(
                        HotspotRole::AtomicWriter,
                        participant_count - cas_count,
                    ))
                    .collect()
            })
            .collect(),
        MultihartHotspotScenario::MixedAtomicAndPlainWriters
        | MultihartHotspotScenario::MixedWidthAtomicAndPlainWriters => (1..participant_count)
            .map(|atomic_count| {
                std::iter::repeat_n(HotspotRole::AtomicWriter, atomic_count)
                    .chain(std::iter::repeat_n(
                        HotspotRole::PlainWriter,
                        participant_count - atomic_count,
                    ))
                    .collect()
            })
            .collect(),
        MultihartHotspotScenario::OnePublisherManyReaders => vec![
            std::iter::once(HotspotRole::Publisher)
                .chain(std::iter::repeat_n(
                    HotspotRole::Reader,
                    participant_count - 1,
                ))
                .collect(),
        ],
        MultihartHotspotScenario::ManyPlainReaders => {
            vec![vec![HotspotRole::Reader; participant_count]]
        }
        MultihartHotspotScenario::MixedWidthPlainReaders => {
            vec![vec![HotspotRole::Reader; participant_count]]
        }
        MultihartHotspotScenario::ReleaseSequence => {
            if participant_count < 3 {
                Vec::new()
            } else {
                vec![
                    std::iter::once(HotspotRole::Publisher)
                        .chain(std::iter::once(HotspotRole::AtomicWriter))
                        .chain(std::iter::repeat_n(
                            HotspotRole::Reader,
                            participant_count - 2,
                        ))
                        .collect(),
                ]
            }
        }
        MultihartHotspotScenario::ReleaseSequenceRelay => {
            if participant_count < 4 {
                Vec::new()
            } else {
                vec![
                    std::iter::once(HotspotRole::Publisher)
                        .chain(std::iter::repeat_n(
                            HotspotRole::AtomicWriter,
                            participant_count - 2,
                        ))
                        .chain(std::iter::once(HotspotRole::Reader))
                        .collect(),
                ]
            }
        }
        MultihartHotspotScenario::AnyMemory => {
            vec![vec![HotspotRole::AnyMemory; participant_count]]
        }
    }
}

fn classify_hotspot_scenario(classes: &[MultihartMemoryAccessClass]) -> MultihartHotspotScenario {
    use MultihartMemoryAccessClass as Class;
    if classes.iter().all(|class| *class == Class::PlainStore) {
        return MultihartHotspotScenario::ManyPlainWriters;
    }
    if classes
        .iter()
        .all(|class| matches!(class, Class::PlainLoad | Class::AcquireLoad))
    {
        return MultihartHotspotScenario::ManyPlainReaders;
    }
    if classes.iter().copied().all(class_is_atomic_rmw) {
        let has_cas = classes.iter().any(|class| *class == Class::CompareAndSwap);
        let has_ordinary_rmw = classes.iter().any(|class| *class == Class::AtomicRmw);
        if has_cas && has_ordinary_rmw {
            return MultihartHotspotScenario::MixedAtomicAndCasWriters;
        }
        if has_cas {
            return MultihartHotspotScenario::ManyCasWriters;
        }
        return MultihartHotspotScenario::ManyAtomicWriters;
    }
    let publisher_count = classes
        .iter()
        .filter(|class| matches!(class, Class::PlainStore | Class::ReleaseStore))
        .count();
    let atomic_count = classes
        .iter()
        .filter(|class| class_is_atomic_rmw(**class))
        .count();
    let reader_count = classes
        .iter()
        .filter(|class| matches!(class, Class::PlainLoad | Class::AcquireLoad))
        .count();
    if publisher_count == 1
        && atomic_count >= 1
        && reader_count >= 1
        && publisher_count + atomic_count + reader_count == classes.len()
    {
        if atomic_count >= 2 {
            return MultihartHotspotScenario::ReleaseSequenceRelay;
        }
        return MultihartHotspotScenario::ReleaseSequence;
    }
    if classes
        .iter()
        .all(|class| *class == Class::PlainStore || class_is_atomic_rmw(*class))
        && classes.iter().any(|class| *class == Class::PlainStore)
        && classes.iter().copied().any(class_is_atomic_rmw)
    {
        return MultihartHotspotScenario::MixedAtomicAndPlainWriters;
    }
    if publisher_count == 1
        && classes.iter().all(|class| {
            matches!(
                class,
                Class::PlainStore | Class::ReleaseStore | Class::PlainLoad | Class::AcquireLoad
            )
        })
    {
        return MultihartHotspotScenario::OnePublisherManyReaders;
    }
    MultihartHotspotScenario::AnyMemory
}

fn fixed_footprints_overlap<T>(
    left: &InstructionSequence<T>,
    right: &InstructionSequence<T>,
) -> bool
where
    T: RuntimeOperandAccess + InstructionSequenceItem,
{
    let Some((left_start, left_width, _)) = first_effective_address(left) else {
        return true;
    };
    let Some((right_start, right_width, _)) = first_effective_address(right) else {
        return true;
    };
    let Some(left_end) = left_start.checked_add(u64::from(left_width).saturating_sub(1)) else {
        return true;
    };
    let Some(right_end) = right_start.checked_add(u64::from(right_width).saturating_sub(1)) else {
        return true;
    };
    left_start <= right_end && right_start <= left_end
}

fn hotspot_member_candidates<T>(
    anchor: &InstructionSequence<T>,
    target: &InstructionSequence<T>,
    topology: MultihartHotspotTopology,
    members: &[SelectedHotspotMember<T>],
    random_config: &RandomConfig,
    constraints: InstructionStreamGenerationConstraints,
) -> Vec<InstructionSequence<T>>
where
    T: Clone + RuntimeOperandAccess + InstructionSequenceHints + InstructionSequenceItem,
{
    if topology == MultihartHotspotTopology::SameAddress {
        return attempt_memory_topology(
            anchor,
            target,
            MultihartAddressTopology::SameAddress,
            random_config,
            constraints,
        )
        .map(|(rewritten, _)| vec![rewritten])
        .unwrap_or_default();
    }

    if topology == MultihartHotspotTopology::PartialOverlap {
        let Some((anchor_effective, anchor_width, _)) = first_effective_address(anchor) else {
            return Vec::new();
        };
        let Some((_, target_width, target_offset)) = first_effective_address(target) else {
            return Vec::new();
        };
        let Some(target_register) = target
            .instruction
            .memory_operands()
            .into_iter()
            .next()
            .and_then(|memory| memory.base_register)
            .map(|base| PhysicalRegisterKey::from(base.register))
        else {
            return Vec::new();
        };
        let alignment = u64::from(
            required_sequence_alignment(target, constraints)
                .unwrap_or(1)
                .max(1),
        );
        let align_up = |value: u64| {
            let remainder = value % alignment;
            if remainder == 0 {
                Some(value)
            } else {
                value.checked_add(alignment - remainder)
            }
        };
        let Some(source_end) =
            anchor_effective.checked_add(u64::from(anchor_width).saturating_sub(1))
        else {
            return Vec::new();
        };
        let first = anchor_effective.saturating_sub(u64::from(target_width).saturating_sub(1));
        let last = source_end;
        let range = random_config.memory_access_config.memory_base_address_range;
        let mut effective = align_up(first.max(range.0)).unwrap_or(first);
        let mut candidates = Vec::new();
        while effective <= last && effective <= range.1 {
            let target_end = effective.checked_add(u64::from(target_width).saturating_sub(1));
            let target_base = if target_offset >= 0 {
                effective.checked_sub(target_offset as u64)
            } else {
                effective.checked_add(target_offset.unsigned_abs())
            };
            if let (Some(target_end), Some(target_base)) = (target_end, target_base) {
                let mut rewritten = target.clone();
                set_base_immediate(&mut rewritten, target_register, target_base);
                let duplicate = members.iter().any(|member| {
                    first_effective_address(&member.sequence)
                        .is_some_and(|(existing, _, _)| existing == effective)
                });
                if !duplicate
                    && effective != anchor_effective
                    && target_end <= range.1
                    && effective <= source_end
                    && target_end >= anchor_effective
                    && first_effective_address(&rewritten).is_some_and(|(observed, width, _)| {
                        observed == effective
                            && width == target_width
                            && address_topology_holds(
                                anchor_effective,
                                anchor_width,
                                observed,
                                width,
                                MultihartAddressTopology::PartialOverlap,
                                None,
                            )
                    })
                {
                    candidates.push(rewritten);
                }
            }
            let Some(next) = effective.checked_add(alignment) else {
                break;
            };
            effective = next;
        }
        // The interval test above intentionally keeps every legal start so
        // later N-way members can choose different partial-overlap lanes;
        // unlike pair selection, picking only the highest-overlap candidate
        // would make narrow anchors impossible to realize for four harts.
        return candidates;
    }

    if topology == MultihartHotspotTopology::DifferentCacheLine {
        let Some(block_size) = random_config
            .memory_access_config
            .cache_block_size_bytes
            .map(u64::from)
        else {
            return Vec::new();
        };
        let Some((anchor_effective, anchor_width, _)) = first_effective_address(anchor) else {
            return Vec::new();
        };
        let Some((_, target_width, target_offset)) = first_effective_address(target) else {
            return Vec::new();
        };
        let Some(target_register) = target
            .instruction
            .memory_operands()
            .into_iter()
            .next()
            .and_then(|memory| memory.base_register)
            .map(|base| PhysicalRegisterKey::from(base.register))
        else {
            return Vec::new();
        };
        let alignment = u64::from(
            required_sequence_alignment(target, constraints)
                .unwrap_or(1)
                .max(1),
        );
        let align_up = |value: u64| {
            let remainder = value % alignment;
            if remainder == 0 {
                Some(value)
            } else {
                value.checked_add(alignment - remainder)
            }
        };
        let range = random_config.memory_access_config.memory_base_address_range;
        let source_block = anchor_effective & !(block_size - 1);
        let first_block = range.0 & !(block_size - 1);
        let last_block = range.1 & !(block_size - 1);
        let mut block = first_block;
        let mut candidates = Vec::new();
        while block <= last_block {
            let block_end = match block.checked_add(block_size.saturating_sub(1)) {
                Some(end) => end,
                None => break,
            };
            if block != source_block {
                let minimum = block.max(range.0);
                if let Some(effective) = align_up(minimum) {
                    let target_end =
                        effective.checked_add(u64::from(target_width).saturating_sub(1));
                    let target_base = if target_offset >= 0 {
                        effective.checked_sub(target_offset as u64)
                    } else {
                        effective.checked_add(target_offset.unsigned_abs())
                    };
                    if let (Some(target_end), Some(target_base)) = (target_end, target_base) {
                        let mut rewritten = target.clone();
                        set_base_immediate(&mut rewritten, target_register, target_base);
                        let duplicate = members.iter().any(|member| {
                            first_effective_address(&member.sequence).is_some_and(
                                |(existing, _, _)| existing & !(block_size - 1) == block,
                            )
                        });
                        if !duplicate
                            && target_end <= block_end
                            && first_effective_address(&rewritten).is_some_and(
                                |(observed, width, _)| {
                                    observed == effective
                                        && width == target_width
                                        && address_topology_holds(
                                            anchor_effective,
                                            anchor_width,
                                            observed,
                                            width,
                                            MultihartAddressTopology::DifferentCacheLine,
                                            Some(block_size as u32),
                                        )
                                },
                            )
                        {
                            candidates.push(rewritten);
                        }
                    }
                }
            }
            let Some(next) = block.checked_add(block_size) else {
                break;
            };
            block = next;
        }
        return candidates;
    }

    let Some(block_size) = random_config
        .memory_access_config
        .cache_block_size_bytes
        .map(u64::from)
    else {
        return Vec::new();
    };
    let Some((anchor_effective, anchor_width, _)) = first_effective_address(anchor) else {
        return Vec::new();
    };
    let Some((_, target_width, target_offset)) = first_effective_address(target) else {
        return Vec::new();
    };
    let block_start = anchor_effective & !(block_size - 1);
    let Some(block_end) = block_start.checked_add(block_size - 1) else {
        return Vec::new();
    };
    if anchor_effective
        .checked_add(u64::from(anchor_width).saturating_sub(1))
        .is_none_or(|end| end > block_end)
    {
        return Vec::new();
    }
    let range = random_config.memory_access_config.memory_base_address_range;
    let minimum = block_start.max(range.0);
    let maximum = block_end.min(range.1);
    let alignment = u64::from(
        required_sequence_alignment(target, constraints)
            .unwrap_or(1)
            .max(1),
    );
    let Some(target_register) = target
        .instruction
        .memory_operands()
        .into_iter()
        .next()
        .and_then(|memory| memory.base_register)
        .map(|base| PhysicalRegisterKey::from(base.register))
    else {
        return Vec::new();
    };
    let align_up = |value: u64| {
        let remainder = value % alignment;
        if remainder == 0 {
            value
        } else {
            value.saturating_add(alignment - remainder)
        }
    };
    let mut effective = align_up(minimum);
    let mut candidates = Vec::new();
    while effective <= maximum {
        let Some(end) = effective.checked_add(u64::from(target_width).saturating_sub(1)) else {
            break;
        };
        if end > maximum {
            break;
        }
        let target_base = if target_offset >= 0 {
            effective.checked_sub(target_offset as u64)
        } else {
            effective.checked_add(target_offset.unsigned_abs())
        };
        if let Some(target_base) = target_base {
            let mut rewritten = target.clone();
            set_base_immediate(&mut rewritten, target_register, target_base);
            if first_effective_address(&rewritten).is_some_and(|(observed, width, _)| {
                observed == effective
                    && width == target_width
                    && address_topology_holds(
                        anchor_effective,
                        anchor_width,
                        observed,
                        width,
                        MultihartAddressTopology::SameCacheLine,
                        Some(block_size as u32),
                    )
                    && members
                        .iter()
                        .all(|member| !fixed_footprints_overlap(&member.sequence, &rewritten))
            }) {
                candidates.push(rewritten);
            }
        }
        let Some(next) = effective.checked_add(alignment) else {
            break;
        };
        effective = next;
    }
    candidates
}

#[allow(clippy::too_many_arguments)]
fn fill_hotspot_members<T, R>(
    role_index: usize,
    roles: &[HotspotRole],
    scenario: MultihartHotspotScenario,
    topology: MultihartHotspotTopology,
    anchor: &InstructionSequence<T>,
    harts: &[Vec<InstructionSequence<T>>],
    used: &[HashSet<usize>],
    selected_harts: &mut HashSet<usize>,
    members: &mut Vec<SelectedHotspotMember<T>>,
    random_config: &RandomConfig,
    constraints: InstructionStreamGenerationConstraints,
    rng: &mut R,
) -> bool
where
    T: Clone + RuntimeOperandAccess + InstructionSequenceHints + InstructionSequenceItem,
    R: rand::Rng,
{
    if role_index == roles.len() {
        let distinct_widths = members
            .iter()
            .map(|member| member.access_width_bytes)
            .collect::<BTreeSet<_>>()
            .len();
        if matches!(
            scenario,
            MultihartHotspotScenario::MixedWidthPlainWriters
                | MultihartHotspotScenario::MixedWidthPlainReaders
                | MultihartHotspotScenario::MixedWidthAtomicAndPlainWriters
        ) && distinct_widths < 2
        {
            return false;
        }
        let distinct_opcodes = members
            .iter()
            .map(|member| member.original_typed_opcode.as_str())
            .collect::<BTreeSet<_>>()
            .len();
        return match scenario {
            MultihartHotspotScenario::AmoOperationMix => {
                members
                    .iter()
                    .all(|member| member.memory_class == MultihartMemoryAccessClass::AtomicRmw)
                    && distinct_opcodes >= 2
            }
            MultihartHotspotScenario::CasOutcomePressure => {
                members
                    .iter()
                    .all(|member| member.memory_class == MultihartMemoryAccessClass::CompareAndSwap)
                    && distinct_opcodes >= 2
            }
            MultihartHotspotScenario::ReleaseSequenceRelay => {
                members
                    .iter()
                    .filter(|member| class_is_atomic_rmw(member.memory_class))
                    .count()
                    >= 2
            }
            _ => true,
        };
    }
    let role = roles[role_index];
    let mut candidates = harts
        .iter()
        .enumerate()
        .filter(|(hart_id, _)| !selected_harts.contains(hart_id))
        .flat_map(|(hart_id, stream)| {
            stream
                .iter()
                .enumerate()
                .filter(move |(slot, _)| !used[hart_id].contains(slot))
                .filter_map(move |(slot, sequence)| {
                    let class = sequence_memory_access_class(sequence)?;
                    (sequence_is_generic_memory_interaction_candidate(sequence)
                        && hotspot_role_matches(role, class))
                    .then_some((hart_id, slot, class))
                })
        })
        .collect::<Vec<_>>();
    candidates.shuffle(rng);
    for (hart_id, slot, memory_class) in candidates {
        let mut rewritten_candidates = hotspot_member_candidates(
            anchor,
            &harts[hart_id][slot],
            topology,
            members,
            random_config,
            constraints,
        );
        rewritten_candidates.shuffle(rng);
        if rewritten_candidates.is_empty() {
            continue;
        }
        let Some(opcode) = harts[hart_id][slot]
            .instruction
            .sequence_catalog_instruction_name()
            .map(str::to_owned)
        else {
            continue;
        };
        for rewritten in rewritten_candidates {
            let Some((effective_address, access_width_bytes, _)) =
                first_effective_address(&rewritten)
            else {
                continue;
            };
            selected_harts.insert(hart_id);
            members.push(SelectedHotspotMember {
                hart_id,
                original_slot: slot,
                sequence: rewritten,
                memory_class,
                original_typed_opcode: opcode.clone(),
                effective_address,
                access_width_bytes,
            });
            if fill_hotspot_members(
                role_index + 1,
                roles,
                scenario,
                topology,
                anchor,
                harts,
                used,
                selected_harts,
                members,
                random_config,
                constraints,
                rng,
            ) {
                return true;
            }
            members.pop();
            selected_harts.remove(&hart_id);
        }
    }
    false
}

fn select_hotspot_groups<T, R>(
    harts: &[Vec<InstructionSequence<T>>],
    used: &mut [HashSet<usize>],
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    constraints: InstructionStreamGenerationConstraints,
    rng: &mut R,
) -> Result<Vec<SelectedHotspotGroup<T>>, RandomGenerationError>
where
    T: Clone + RuntimeOperandAccess + InstructionSequenceHints + InstructionSequenceItem,
    R: rand::Rng,
{
    let Some(hotspot_config) = &config.hotspot_config else {
        return Ok(Vec::new());
    };
    if hotspot_config.participant_hart_count_range.1 > harts.len() as u32 {
        return Err(RandomGenerationError::new(
            "multihart hotspot",
            format!(
                "participant_hart_count_range {:?} exceeds the requested {}-hart program; the domain is not clamped",
                hotspot_config.participant_hart_count_range,
                harts.len()
            ),
        ));
    }

    let mut selected_groups = Vec::with_capacity(hotspot_config.group_count);
    for group_index in 0..hotspot_config.group_count {
        let mut participant_counts = (hotspot_config.participant_hart_count_range.0
            ..=hotspot_config.participant_hart_count_range.1)
            .map(|count| count as usize)
            .collect::<Vec<_>>();
        participant_counts.shuffle(rng);
        let mut scenario_domain = hotspot_config
            .scenarios
            .iter()
            .copied()
            .filter(|scenario| *scenario != MultihartHotspotScenario::AnyMemory)
            .collect::<Vec<_>>();
        scenario_domain.shuffle(rng);
        if hotspot_config
            .scenarios
            .contains(&MultihartHotspotScenario::AnyMemory)
        {
            scenario_domain.push(MultihartHotspotScenario::AnyMemory);
        }
        let mut topology_domain = hotspot_config.topologies.clone();
        topology_domain.shuffle(rng);

        let mut realized = None;
        'search: for topology in topology_domain.iter().copied() {
            for participant_count in participant_counts.iter().copied() {
                for requested_scenario in scenario_domain.iter().copied() {
                    if matches!(
                        requested_scenario,
                        MultihartHotspotScenario::MixedWidthPlainWriters
                            | MultihartHotspotScenario::MixedWidthPlainReaders
                            | MultihartHotspotScenario::MixedWidthAtomicAndPlainWriters
                    ) && !matches!(
                        topology,
                        MultihartHotspotTopology::SameAddress
                            | MultihartHotspotTopology::PartialOverlap
                    ) {
                        continue;
                    }
                    let mut patterns = hotspot_role_patterns(requested_scenario, participant_count);
                    patterns.shuffle(rng);
                    for mut roles in patterns {
                        roles.shuffle(rng);
                        let mut distinct_anchor_roles = roles.clone();
                        distinct_anchor_roles.sort_by_key(|role| *role as u8);
                        distinct_anchor_roles.dedup();
                        for anchor_role in distinct_anchor_roles {
                            let mut anchors = Vec::new();
                            for (hart_id, stream) in harts.iter().enumerate() {
                                for (slot, sequence) in stream.iter().enumerate() {
                                    if used[hart_id].contains(&slot) {
                                        continue;
                                    }
                                    let Some(class) = sequence_memory_access_class(sequence) else {
                                        continue;
                                    };
                                    if sequence_is_generic_memory_interaction_candidate(sequence)
                                        && hotspot_role_matches(anchor_role, class)
                                    {
                                        anchors.push((hart_id, slot, class));
                                    }
                                }
                            }
                            anchors.shuffle(rng);
                            for (anchor_hart, anchor_slot, anchor_class) in anchors {
                                let Some(opcode) = harts[anchor_hart][anchor_slot]
                                    .instruction
                                    .sequence_catalog_instruction_name()
                                    .map(str::to_owned)
                                else {
                                    continue;
                                };
                                let Some(anchor_role_index) =
                                    roles.iter().position(|role| *role == anchor_role)
                                else {
                                    continue;
                                };
                                let mut remaining_roles = roles.clone();
                                remaining_roles.remove(anchor_role_index);
                                let anchor = harts[anchor_hart][anchor_slot].clone();
                                let Some((effective_address, access_width_bytes, _)) =
                                    first_effective_address(&anchor)
                                else {
                                    continue;
                                };
                                let mut members = vec![SelectedHotspotMember {
                                    hart_id: anchor_hart,
                                    original_slot: anchor_slot,
                                    sequence: anchor.clone(),
                                    memory_class: anchor_class,
                                    original_typed_opcode: opcode,
                                    effective_address,
                                    access_width_bytes,
                                }];
                                let mut selected_harts = HashSet::from([anchor_hart]);
                                if fill_hotspot_members(
                                    0,
                                    &remaining_roles,
                                    requested_scenario,
                                    topology,
                                    &anchor,
                                    harts,
                                    used,
                                    &mut selected_harts,
                                    &mut members,
                                    random_config,
                                    constraints,
                                    rng,
                                ) {
                                    let classes = members
                                        .iter()
                                        .map(|member| member.memory_class)
                                        .collect::<Vec<_>>();
                                    realized = Some(SelectedHotspotGroup {
                                        group_index,
                                        scenario: if requested_scenario
                                            == MultihartHotspotScenario::AnyMemory
                                        {
                                            classify_hotspot_scenario(&classes)
                                        } else {
                                            requested_scenario
                                        },
                                        topology,
                                        effective_address,
                                        members,
                                    });
                                    break 'search;
                                }
                            }
                        }
                    }
                }
            }
        }
        let Some(group) = realized else {
            return Err(RandomGenerationError::new(
                "multihart hotspot",
                format!(
                    "cannot realize hotspot group {}/{} with participant domain {:?}, scenario domain {:?}, and topology domain {:?}; no hart count was clamped, no target slot was reused, and no unconfigured scenario or topology was substituted",
                    group_index + 1,
                    hotspot_config.group_count,
                    participant_counts,
                    scenario_domain,
                    topology_domain,
                ),
            ));
        };
        for member in &group.members {
            used[member.hart_id].insert(member.original_slot);
        }
        selected_groups.push(group);
    }
    Ok(selected_groups)
}

fn required_sequence_alignment<T>(
    sequence: &InstructionSequence<T>,
    constraints: InstructionStreamGenerationConstraints,
) -> Option<u16>
where
    T: InstructionSequenceHints + RuntimeOperandAccess,
{
    let configured = constraints.required_memory_alignment_bytes;
    let natural_atomic = sequence_is_atomic_memory_target(sequence).then(|| {
        sequence
            .instruction
            .memory_operands()
            .into_iter()
            .filter_map(|operand| match operand.access {
                RuntimeMemoryAccess::Fixed { bytes } => Some(bytes),
                RuntimeMemoryAccess::Prefetch
                | RuntimeMemoryAccess::Vector
                | RuntimeMemoryAccess::CacheBlock => None,
            })
            .max()
            .unwrap_or(1)
    });
    configured.into_iter().chain(natural_atomic).max()
}

fn align_relocatable_sequence_target<T>(
    sequence: &mut InstructionSequence<T>,
    random_config: &RandomConfig,
    alignment: u16,
) -> Result<(), RandomGenerationError>
where
    T: InstructionSequenceItem + RuntimeOperandAccess,
{
    if alignment <= 1 {
        return Ok(());
    }
    let Some(operand) = sequence.instruction.memory_operands().into_iter().next() else {
        return Ok(());
    };
    if operand.fixed_base.is_some() {
        return Ok(());
    }
    let Some(base_register) = operand.base_register.as_ref() else {
        return Ok(());
    };
    let offset = i128::from(operand.offset_value.unwrap_or(0));
    let alignment = i128::from(alignment);
    let footprint = match operand.access {
        RuntimeMemoryAccess::Fixed { bytes } => i128::from(bytes),
        RuntimeMemoryAccess::Prefetch
        | RuntimeMemoryAccess::Vector
        | RuntimeMemoryAccess::CacheBlock => 1,
    };
    let mut found = false;
    for component in &mut sequence.pre_instructions {
        let Some(PseudoInstruction::LoadImmediate {
            rd,
            immediate,
            purpose: LoadImmediatePurpose::BaseAddress,
        }) = component.as_pseudo_instruction_mut()
        else {
            continue;
        };
        if base_register.register.bank != RegisterBank::Integer
            || rd.get() != base_register.register.physical_number
        {
            continue;
        }
        found = true;
        let effective = i128::from(immediate.as_i64()) + offset;
        let aligned_effective = effective.div_euclid(alignment) * alignment;
        let range = random_config.memory_access_config.memory_base_address_range;
        let last = aligned_effective + footprint - 1;
        if aligned_effective < i128::from(range.0) || last > i128::from(range.1) {
            return Err(RandomGenerationError::new(
                "instruction stream alignment",
                format!(
                    "aligning effective address {effective} to {alignment} bytes produces footprint {aligned_effective}..={last} outside configured memory range {}..={}",
                    range.0, range.1
                ),
            ));
        }
        let aligned_base = aligned_effective - offset;
        *immediate = match immediate {
            XLenImmediate::X32(_) => {
                XLenImmediate::X32(i32::try_from(aligned_base).map_err(|_| {
                    RandomGenerationError::new(
                        "instruction stream alignment",
                        format!("aligned RV32 base {aligned_base} is not representable as i32"),
                    )
                })?)
            }
            XLenImmediate::X64(_) => {
                XLenImmediate::X64(i64::try_from(aligned_base).map_err(|_| {
                    RandomGenerationError::new(
                        "instruction stream alignment",
                        format!("aligned RV64 base {aligned_base} is not representable as i64"),
                    )
                })?)
            }
        };
    }
    if !found {
        return Err(RandomGenerationError::new(
            "instruction stream alignment",
            format!(
                "memory target uses x{} but has no matching typed BaseAddress setup",
                base_register.register.physical_number
            ),
        ));
    }
    Ok(())
}

/// Apply execution-target alignment requirements to complete typed streams
/// before multi-hart address relationships are selected.  Invalid constraints
/// or an unrepresentable aligned address return a structured error; the
/// function never clamps an operand or swaps the target instruction.
pub fn apply_instruction_stream_generation_constraints<T>(
    sequences: &mut [InstructionSequence<T>],
    random_config: &RandomConfig,
    constraints: InstructionStreamGenerationConstraints,
) -> Result<(), RandomGenerationError>
where
    T: InstructionSequenceHints + InstructionSequenceItem + RuntimeOperandAccess,
{
    constraints.validate()?;
    for sequence in sequences {
        if let Some(alignment) = required_sequence_alignment(sequence, constraints) {
            align_relocatable_sequence_target(sequence, random_config, alignment)?;
        }
    }
    Ok(())
}

/// Generate N complete streams from the same exact extension plan and then
/// apply the configured multi-hart relationships.  No extension is inserted,
/// no target is dropped, and a requested relationship that cannot be realized
/// is reported by the returned plan rather than replaced by a different
/// opcode.  Configuration-domain errors fail before instruction sampling.
pub fn generate_multihart_sequences_with_rng_filtered<E, R, F>(
    rng: &mut R,
    hart_count: u32,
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
    generate_multihart_sequences_with_rng_filtered_and_constraints(
        rng,
        hart_count,
        generation_plan,
        random_config,
        multihart_config,
        InstructionStreamGenerationConstraints::default(),
        candidate_filter,
    )
}

/// Generate every typed hart stream, enforce caller-supplied execution
/// constraints on each complete stream, and only then select cross-hart
/// address/register relationships.  This ordering prevents a downstream
/// harness alignment rewrite from silently destroying an already planned
/// same-address or cache-line topology.
pub fn generate_multihart_sequences_with_rng_filtered_and_constraints<E, R, F>(
    rng: &mut R,
    hart_count: u32,
    generation_plan: &GenerationPlan<E>,
    random_config: &RandomConfig,
    multihart_config: &MultihartSequenceConfig,
    constraints: InstructionStreamGenerationConstraints,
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
    multihart_config.validate_hart_count(hart_count)?;
    constraints.validate()?;
    let mut harts = Vec::with_capacity(hart_count as usize);
    for _ in 0..hart_count {
        let mut stream = generate_sequences_with_rng_filtered(
            rng,
            generation_plan,
            random_config,
            candidate_filter,
        )?;
        apply_instruction_stream_generation_constraints(&mut stream, random_config, constraints)?;
        harts.push(stream);
    }
    build_multihart_instruction_program_with_rng_and_constraints(
        harts,
        random_config,
        multihart_config,
        constraints,
        rng,
    )
}

/// High-level N-hart generation entrypoint used by execution harnesses.  It
/// owns both base stream generation and all configured cross-hart LR/SC
/// capsules, so a harness only has to validate capabilities, place the typed
/// result into its template, assemble it, and execute it.
pub fn generate_multihart_instruction_program_with_rng_filtered<E, R, F>(
    rng: &mut R,
    hart_count: u32,
    generation_plan: &GenerationPlan<E>,
    random_config: &RandomConfig,
    multihart_config: &MultihartSequenceConfig,
    constraints: InstructionStreamGenerationConstraints,
    capabilities: MultihartIsaCapabilities,
    candidate_filter: &F,
) -> Result<MultihartInstructionProgram<RiscvInstruction>, RandomGenerationError>
where
    E: ExtensionSequenceSource<Instruction = RiscvInstruction>,
    R: rand::Rng,
    F: Fn(&str) -> bool,
{
    let mut program = generate_multihart_sequences_with_rng_filtered_and_constraints(
        rng,
        hart_count,
        generation_plan,
        random_config,
        multihart_config,
        constraints,
        candidate_filter,
    )?;
    append_bounded_cross_hart_non_temporal_hint_protocols_with_rng(
        &mut program,
        random_config,
        multihart_config,
        rng,
    )?;
    append_bounded_cross_hart_instruction_fetch_protocols_with_rng(
        &mut program,
        random_config,
        multihart_config,
        rng,
    )?;
    append_bounded_cross_hart_table_jump_protocols_with_rng(
        &mut program,
        random_config,
        multihart_config,
        capabilities,
        rng,
    )?;
    append_bounded_hotspot_rendezvous_with_rng(&mut program, random_config, multihart_config, rng)?;
    append_bounded_coupled_target_rendezvous_with_rng(
        &mut program,
        random_config,
        multihart_config,
        rng,
    )?;
    append_bounded_cross_hart_cmo_protocols_with_rng(
        &mut program,
        random_config,
        multihart_config,
        rng,
    )?;
    append_bounded_cross_hart_vector_memory_protocols_with_rng(
        &mut program,
        random_config,
        multihart_config,
        rng,
    )?;
    append_bounded_cross_hart_stack_frame_protocols_with_rng(
        &mut program,
        random_config,
        multihart_config,
        rng,
    )?;
    append_bounded_cross_hart_shadow_stack_protocols_with_rng(
        &mut program,
        random_config,
        multihart_config,
        capabilities,
        rng,
    )?;
    append_bounded_cross_hart_fence_protocols_with_rng(
        &mut program,
        random_config,
        multihart_config,
        rng,
    )?;
    append_bounded_cross_hart_translation_fence_protocols_with_rng(
        &mut program,
        random_config,
        multihart_config,
        capabilities,
        rng,
    )?;
    append_bounded_cross_hart_active_satp_protocols_with_rng(
        &mut program,
        random_config,
        multihart_config,
        capabilities,
        rng,
    )?;
    append_bounded_cross_hart_zawrs_protocols_with_rng(
        &mut program,
        random_config,
        multihart_config,
        capabilities,
        rng,
    )?;
    append_bounded_cross_hart_lr_sc_protocols_with_rng(
        &mut program,
        random_config,
        multihart_config,
        capabilities,
        rng,
    )?;
    crate::dependency::apply_multihart_register_dependencies_with_rng(
        &mut program,
        random_config,
        rng,
    )
    .map_err(|error| {
        RandomGenerationError::new("multihart register dependency plan", error.to_string())
    })?;
    materialize_multihart_schedule(&mut program)?;
    Ok(program)
}

/// Materialize the finite schedule selected in [`MultihartSequencePlan`] as
/// pseudo `nop` instructions around the already generated typed streams.
///
/// The schedule is deliberately materialized only after all target coupling,
/// protocol capsules, and register-dependency rewriting have completed.  A
/// `nop` is a pseudo instruction and therefore does not replace, duplicate,
/// or change the trace identity of any original typed target.  This makes the
/// schedule useful to a real Spike run instead of leaving it as metadata that
/// no execution harness consumes.  Generic `build_multihart...` callers keep
/// their original streams; the high-level RiscvInstruction entrypoint calls
/// this function because it can provide the concrete pseudo instruction type.
pub fn materialize_multihart_schedule(
    program: &mut MultihartInstructionProgram<RiscvInstruction>,
) -> Result<(), RandomGenerationError> {
    program
        .plan
        .validate_execution_contracts()
        .map_err(|error| RandomGenerationError::new("multihart schedule", error))?;

    if program.plan.schedule.points.is_empty() {
        return Ok(());
    }
    if program.harts.len() != program.plan.hart_count as usize {
        return Err(RandomGenerationError::new(
            "multihart schedule",
            format!(
                "program has {} hart streams but plan declares {}",
                program.harts.len(),
                program.plan.hart_count
            ),
        ));
    }

    let mut points_by_hart = vec![Vec::<&MultihartSchedulePoint>::new(); program.harts.len()];
    for point in &program.plan.schedule.points {
        let hart = point.hart_id as usize;
        let Some(points) = points_by_hart.get_mut(hart) else {
            return Err(RandomGenerationError::new(
                "multihart schedule",
                format!("schedule point names unavailable hart {}", point.hart_id),
            ));
        };
        points.push(point);
    }

    for (hart_id, stream) in program.harts.iter_mut().enumerate() {
        let points = &points_by_hart[hart_id];
        let total_delay = points.iter().try_fold(0_u64, |total, point| {
            total.checked_add(u64::from(point.delay_count))
        });
        let Some(total_delay) = total_delay else {
            return Err(RandomGenerationError::new(
                "multihart schedule",
                format!("hart {hart_id} schedule delay overflowed"),
            ));
        };
        if total_delay == 0 {
            continue;
        }
        if stream.is_empty() {
            return Err(RandomGenerationError::new(
                "multihart schedule",
                format!(
                    "hart {hart_id} has nonzero schedule delay but no sequence to materialize it"
                ),
            ));
        }

        let mut pre_counts = vec![0_u32; stream.len()];
        let mut post_last = 0_u32;
        for point in points {
            if point.delay_count == 0 {
                continue;
            }
            match point.phase {
                MultihartSchedulePhase::Launch
                | MultihartSchedulePhase::PreTarget
                | MultihartSchedulePhase::Poll
                | MultihartSchedulePhase::Retry => {
                    pre_counts[0] =
                        pre_counts[0]
                            .checked_add(point.delay_count)
                            .ok_or_else(|| {
                                RandomGenerationError::new(
                                    "multihart schedule",
                                    format!("hart {hart_id} pre-target delay overflowed"),
                                )
                            })?;
                }
                MultihartSchedulePhase::BetweenTargets => {
                    let target_index = usize::try_from(point.epoch)
                        .unwrap_or(usize::MAX)
                        .saturating_add(1)
                        .min(stream.len().saturating_sub(1));
                    if stream.len() == 1 {
                        post_last = post_last.checked_add(point.delay_count).ok_or_else(|| {
                            RandomGenerationError::new(
                                "multihart schedule",
                                format!("hart {hart_id} between-target delay overflowed"),
                            )
                        })?;
                    } else {
                        pre_counts[target_index] = pre_counts[target_index]
                            .checked_add(point.delay_count)
                            .ok_or_else(|| {
                                RandomGenerationError::new(
                                    "multihart schedule",
                                    format!("hart {hart_id} between-target delay overflowed"),
                                )
                            })?;
                    }
                }
                MultihartSchedulePhase::PostTarget | MultihartSchedulePhase::Completion => {
                    post_last = post_last.checked_add(point.delay_count).ok_or_else(|| {
                        RandomGenerationError::new(
                            "multihart schedule",
                            format!("hart {hart_id} post-target delay overflowed"),
                        )
                    })?;
                }
            }
        }

        for (slot, sequence) in stream.iter_mut().enumerate() {
            let count = usize::try_from(pre_counts[slot]).map_err(|_| {
                RandomGenerationError::new(
                    "multihart schedule",
                    format!("hart {hart_id} pre-target nop count does not fit usize"),
                )
            })?;
            if count != 0 {
                let mut nops = Vec::with_capacity(count);
                nops.resize(count, RiscvInstruction::Pseudo(PseudoInstruction::Nop));
                nops.append(&mut sequence.pre_instructions);
                sequence.pre_instructions = nops;
            }
        }
        if post_last != 0 {
            let count = usize::try_from(post_last).map_err(|_| {
                RandomGenerationError::new(
                    "multihart schedule",
                    format!("hart {hart_id} post-target nop count does not fit usize"),
                )
            })?;
            let nops = std::iter::repeat_n(RiscvInstruction::Pseudo(PseudoInstruction::Nop), count);
            stream
                .last_mut()
                .expect("nonempty stream checked above")
                .post_instructions
                .extend(nops);
        }
    }
    Ok(())
}

/// Relate and schedule N already generated typed streams.  This entrypoint
/// is useful when a caller must perform implementation capability filtering
/// immediately after target generation, before any cross-hart rewrite.
pub fn build_multihart_instruction_program_with_rng<T, R>(
    harts: Vec<Vec<InstructionSequence<T>>>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    rng: &mut R,
) -> Result<MultihartInstructionProgram<T>, RandomGenerationError>
where
    T: Clone + RuntimeOperandAccess + InstructionSequenceHints + InstructionSequenceItem,
    R: rand::Rng,
{
    build_multihart_instruction_program_with_rng_and_constraints(
        harts,
        random_config,
        config,
        InstructionStreamGenerationConstraints::default(),
        rng,
    )
}

/// Relate and schedule already constrained typed streams while preserving the
/// caller's exact alignment contract during every cross-hart relocation.
pub fn build_multihart_instruction_program_with_rng_and_constraints<T, R>(
    harts: Vec<Vec<InstructionSequence<T>>>,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    constraints: InstructionStreamGenerationConstraints,
    rng: &mut R,
) -> Result<MultihartInstructionProgram<T>, RandomGenerationError>
where
    T: Clone + RuntimeOperandAccess + InstructionSequenceHints + InstructionSequenceItem,
    R: rand::Rng,
{
    random_config.validate()?;
    config.validate()?;
    constraints.validate()?;
    let hart_count = u32::try_from(harts.len()).map_err(|_| {
        RandomGenerationError::new("multihart program", "hart count does not fit u32")
    })?;
    config.validate_hart_count(hart_count)?;
    let schedule = realize_multihart_schedule(hart_count, &config.schedule_perturbation, rng)?;
    let original_slot_counts = harts.iter().map(Vec::len).collect::<Vec<_>>();
    let interaction_graph =
        config.interaction_graphs[rng.random_range(0..config.interaction_graphs.len())];
    if interaction_graph.requires_even_hart_count() && harts.len() % 2 != 0 {
        return Err(RandomGenerationError::new(
            "multihart interaction graph",
            format!(
                "{interaction_graph:?} requires an even hart count, got {}; the configured domain is not clamped",
                harts.len()
            ),
        ));
    }
    let edges = interaction_graph_edges(harts.len(), interaction_graph, rng);
    let mut used = vec![HashSet::new(); harts.len()];
    let hotspots =
        select_hotspot_groups(&harts, &mut used, random_config, config, constraints, rng)?;
    let hotspot_member_count = hotspots
        .iter()
        .map(|group| group.members.len())
        .sum::<usize>();
    let mut eligible_memory_remaining = 0usize;
    for (hart_id, stream) in harts.iter().enumerate() {
        for (slot, sequence) in stream.iter().enumerate() {
            if !used[hart_id].contains(&slot)
                && sequence_is_generic_memory_interaction_candidate(sequence)
            {
                eligible_memory_remaining += 1;
            }
        }
    }
    let target_interaction_count =
        ratio_count(eligible_memory_remaining / 2, config.interaction_slot_ratio);
    let remaining_sequence_total = harts
        .iter()
        .map(Vec::len)
        .sum::<usize>()
        .saturating_sub(hotspot_member_count);
    let target_correlated_count = ratio_count(
        remaining_sequence_total / 2,
        config.correlated_register_slot_ratio,
    );
    let mut shared_requests = vec![false; target_interaction_count];
    for request in shared_requests.iter_mut().take(ratio_count(
        target_interaction_count,
        config.shared_address_ratio,
    )) {
        *request = true;
    }
    shared_requests.shuffle(rng);
    let mut pairs = Vec::with_capacity(target_interaction_count + target_correlated_count);
    let mut edge_cursor = 0usize;
    for request_shared in shared_requests {
        let mut selected = None;
        let mut last_selection_error = None;
        for offset in 0..edges.len() {
            let edge_index = (edge_cursor + offset) % edges.len();
            let (hart_a, hart_b) = edges[edge_index];
            let (used_a, used_b) = two_mut(&mut used, hart_a, hart_b);
            let mut one_pair_config = config.clone();
            one_pair_config.shared_address_ratio = if request_shared { 1.0 } else { 0.0 };
            match select_memory_pairs(
                hart_a,
                hart_b,
                &harts[hart_a],
                &harts[hart_b],
                1,
                random_config,
                &one_pair_config,
                constraints,
                used_a,
                used_b,
                rng,
            ) {
                Ok(mut candidate) => {
                    selected = candidate.pop();
                    if selected.is_some() {
                        edge_cursor = (edge_index + 1) % edges.len();
                        break;
                    }
                }
                Err(error) => last_selection_error = Some(error),
            }
        }
        pairs.push(selected.ok_or_else(|| {
            let detail = last_selection_error
                .as_ref()
                .map(|error| format!("; last typed-pair rejection: {error}"))
                .unwrap_or_default();
            RandomGenerationError::new(
                "multihart interaction graph",
                format!(
                    "cannot realize requested {} memory pair {}/{} across {interaction_graph:?}; no target was dropped{detail}",
                    if request_shared { "shared" } else { "non-shared" },
                    pairs.len() + 1,
                    target_interaction_count,
                ),
            )
        })?);
    }
    for _ in 0..target_correlated_count {
        let mut selected = None;
        for offset in 0..edges.len() {
            let edge_index = (edge_cursor + offset) % edges.len();
            let (hart_a, hart_b) = edges[edge_index];
            let (used_a, used_b) = two_mut(&mut used, hart_a, hart_b);
            let mut candidate = select_correlated_register_pairs(
                hart_a,
                hart_b,
                &harts[hart_a],
                &harts[hart_b],
                1,
                random_config,
                config,
                used_a,
                used_b,
                rng,
            );
            selected = candidate.pop();
            if selected.is_some() {
                edge_cursor = (edge_index + 1) % edges.len();
                break;
            }
        }
        pairs.push(selected.ok_or_else(|| {
            RandomGenerationError::new(
                "multihart interaction graph",
                format!(
                    "cannot realize requested hart-local register correlation {}/{} across {interaction_graph:?}; no target was dropped",
                    pairs.len() + 1 - target_interaction_count,
                    target_correlated_count,
                ),
            )
        })?);
    }

    let scheduled = schedule_blocks(
        harts,
        pairs,
        hotspots,
        config.independent_block_len_range,
        config.interaction_block_len_range,
        rng,
    );

    // Keep the address-space assumptions explicit in the serialized plan.  A
    // cache-line topology is still rejected earlier when no cache-block size
    // was supplied; this contract records the value that made that decision
    // possible and never invents a VA-to-PA identity mapping.
    let memory_layout_contract = MultihartMemoryLayoutContract {
        cache_block_size_bytes: random_config.memory_access_config.cache_block_size_bytes,
        ..MultihartMemoryLayoutContract::default()
    };
    memory_layout_contract.validate().map_err(|error| {
        RandomGenerationError::new("multihart memory layout contract", error.to_string())
    })?;
    let memory_objects = scheduled
        .hotspot_groups
        .iter()
        .map(|group| {
            let size_bytes = if matches!(group.topology, MultihartHotspotTopology::SameCacheLine) {
                memory_layout_contract
                    .cache_block_size_bytes
                    .map(u64::from)
                    .unwrap_or(1)
            } else {
                // For SameAddress and PartialOverlap, the object must cover
                // the complete union of all fixed footprints.  Using only
                // the maximum width is insufficient when a partial-overlap
                // member starts at a different address.
                let first = group
                    .members
                    .iter()
                    .map(|member| member.effective_address)
                    .min()
                    .unwrap_or(group.effective_address);
                let last = group
                    .members
                    .iter()
                    .map(|member| {
                        member
                            .effective_address
                            .saturating_add(u64::from(member.access_width_bytes.max(1)))
                    })
                    .max()
                    .unwrap_or(first.saturating_add(1));
                last.saturating_sub(first).max(1)
            };
            let alignment_bytes = if size_bytes.is_power_of_two() {
                size_bytes.min(u64::from(u32::MAX)) as u32
            } else {
                1
            };
            MultihartMemoryObject {
                object_id: format!("multihart.hotspot.{}", group.group_index),
                virtual_address: Some(
                    group
                        .members
                        .iter()
                        .map(|member| member.effective_address)
                        .min()
                        .unwrap_or(group.effective_address),
                ),
                physical_address: None,
                size_bytes,
                alignment_bytes,
                pma: MultihartPmaDomain::CacheableCoherentMainMemory,
                ownership: MultihartMemoryOwnership::Shared,
                owner_hart: None,
                alias_relation: MultihartAliasRelation::NoAlias,
                readable: true,
                writable: true,
                executable: false,
                cacheable: true,
                coherent: true,
            }
        })
        .collect::<Vec<_>>();
    for object in &memory_objects {
        memory_layout_contract
            .validate_object(object)
            .map_err(|error| {
                RandomGenerationError::new("multihart memory object", error.to_string())
            })?;
    }
    let lifecycle = build_multihart_lifecycle_plan(
        hart_count,
        config.poll_budget_range.1,
        schedule.completion_owner_hart,
    )?;

    let mut plan = MultihartSequencePlan {
        hart_count,
        schedule,
        interaction_graph: Some(interaction_graph),
        interaction_graph_edges: edges
            .iter()
            .map(|&(left, right)| (left as u32, right as u32))
            .collect(),
        original_slot_counts,
        final_slot_counts: scheduled.harts.iter().map(Vec::len).collect(),
        target_interaction_count,
        target_hotspot_group_count: scheduled.hotspot_groups.len(),
        realized_shared_memory_count: 0,
        realized_partial_overlap_count: 0,
        realized_false_sharing_count: 0,
        realized_disjoint_control_count: 0,
        realized_correlated_register_count: 0,
        realized_memory_scenario_counts: std::collections::BTreeMap::new(),
        realized_hotspot_scenario_counts: std::collections::BTreeMap::new(),
        realized_hotspot_topology_counts: std::collections::BTreeMap::new(),
        coupled_slots: scheduled.coupled_slots,
        hotspot_groups: scheduled.hotspot_groups,
        coupled_target_rendezvous: Vec::new(),
        hotspot_rendezvous: Vec::new(),
        cross_hart_non_temporal_hint_protocols: Vec::new(),
        cross_hart_instruction_fetch_protocols: Vec::new(),
        cross_hart_table_jump_protocols: Vec::new(),
        cross_hart_shadow_stack_protocols: Vec::new(),
        cross_hart_fence_protocols: Vec::new(),
        cross_hart_translation_fence_protocols: Vec::new(),
        cross_hart_active_satp_protocols: Vec::new(),
        cross_hart_zawrs_protocols: Vec::new(),
        cross_hart_cmo_protocols: Vec::new(),
        cross_hart_vector_memory_protocols: Vec::new(),
        cross_hart_stack_frame_protocols: Vec::new(),
        cross_hart_lr_sc_protocols: Vec::new(),
        register_dependency_plans: Vec::new(),
        shared_base_address_sequence_indices: vec![BTreeSet::new(); hart_count as usize],
        protected_sequence_indices: vec![BTreeSet::new(); hart_count as usize],
        generator_loops_are_bounded: true,
        memory_layout_contract,
        memory_objects,
        lifecycle: Some(lifecycle),
    };
    for coupled in &plan.coupled_slots {
        let hart_a = coupled.hart_a_id as usize;
        let hart_b = coupled.hart_b_id as usize;
        plan.protected_sequence_indices[hart_a].insert(coupled.hart_a_slot);
        plan.protected_sequence_indices[hart_b].insert(coupled.hart_b_slot);
        if coupled.interaction_kind == MultihartInteractionKind::CorrelatedHartLocalRegisters {
            plan.realized_correlated_register_count += 1;
        }
        if let Some(scenario) = coupled.memory_scenario {
            *plan
                .realized_memory_scenario_counts
                .entry(scenario)
                .or_insert(0) += 1;
        }
        match coupled.address_topology {
            Some(MultihartAddressTopology::SameAddress) => {
                plan.realized_shared_memory_count += 1;
                plan.shared_base_address_sequence_indices[hart_a].insert(coupled.hart_a_slot);
                plan.shared_base_address_sequence_indices[hart_b].insert(coupled.hart_b_slot);
            }
            Some(MultihartAddressTopology::PartialOverlap) => {
                plan.realized_shared_memory_count += 1;
                plan.realized_partial_overlap_count += 1;
                plan.shared_base_address_sequence_indices[hart_a].insert(coupled.hart_a_slot);
                plan.shared_base_address_sequence_indices[hart_b].insert(coupled.hart_b_slot);
            }
            Some(MultihartAddressTopology::SameCacheLine) => {
                plan.realized_false_sharing_count += 1;
                plan.shared_base_address_sequence_indices[hart_a].insert(coupled.hart_a_slot);
                plan.shared_base_address_sequence_indices[hart_b].insert(coupled.hart_b_slot);
            }
            Some(MultihartAddressTopology::DifferentCacheLine) => {
                plan.realized_disjoint_control_count += 1;
                plan.shared_base_address_sequence_indices[hart_a].insert(coupled.hart_a_slot);
                plan.shared_base_address_sequence_indices[hart_b].insert(coupled.hart_b_slot);
            }
            None => {}
        }
    }
    for group in &plan.hotspot_groups {
        *plan
            .realized_hotspot_scenario_counts
            .entry(group.scenario)
            .or_insert(0) += 1;
        *plan
            .realized_hotspot_topology_counts
            .entry(group.topology)
            .or_insert(0) += 1;
        for member in &group.members {
            let hart = member.hart_id as usize;
            plan.protected_sequence_indices[hart].insert(member.slot);
            plan.shared_base_address_sequence_indices[hart].insert(member.slot);
        }
    }

    plan.validate_execution_contracts()
        .map_err(|error| RandomGenerationError::new("multihart execution contracts", error))?;

    Ok(MultihartInstructionProgram {
        harts: scheduled.harts,
        plan,
    })
}

fn two_mut<T>(values: &mut [T], a: usize, b: usize) -> (&mut T, &mut T) {
    debug_assert_ne!(a, b);
    if a < b {
        let (left, right) = values.split_at_mut(b);
        (&mut left[a], &mut right[0])
    } else {
        let (left, right) = values.split_at_mut(a);
        (&mut right[0], &mut left[b])
    }
}

fn interaction_graph_edges<R: rand::Rng>(
    hart_count: usize,
    graph: MultihartInteractionGraph,
    rng: &mut R,
) -> Vec<(usize, usize)> {
    let canonical = |a: usize, b: usize| if a < b { (a, b) } else { (b, a) };
    let mut edges = match graph {
        MultihartInteractionGraph::Path => (0..hart_count.saturating_sub(1))
            .map(|hart| (hart, hart + 1))
            .collect(),
        MultihartInteractionGraph::Ring => (0..hart_count)
            .map(|hart| canonical(hart, (hart + 1) % hart_count))
            .collect::<Vec<_>>(),
        MultihartInteractionGraph::Star => (1..hart_count).map(|hart| (0, hart)).collect(),
        MultihartInteractionGraph::AllPairs => (0..hart_count)
            .flat_map(|a| ((a + 1)..hart_count).map(move |b| (a, b)))
            .collect(),
        MultihartInteractionGraph::Bipartite => {
            let left_count = hart_count.div_ceil(2);
            (0..left_count)
                .flat_map(|left| (left_count..hart_count).map(move |right| canonical(left, right)))
                .collect()
        }
        MultihartInteractionGraph::RandomConnected => {
            let mut vertices = (0..hart_count).collect::<Vec<_>>();
            vertices.shuffle(rng);
            (1..vertices.len())
                .map(|index| canonical(vertices[index], vertices[rng.random_range(0..index)]))
                .collect()
        }
        MultihartInteractionGraph::Tree => (1..hart_count)
            .map(|hart| canonical(hart, (hart - 1) / 2))
            .collect(),
        MultihartInteractionGraph::TwoClusterBridge => {
            if hart_count < 2 {
                Vec::new()
            } else {
                let left_count = hart_count.div_ceil(2);
                let mut cluster_edges = Vec::with_capacity(hart_count);
                for hart in 1..left_count {
                    cluster_edges.push(canonical(hart - 1, hart));
                }
                for hart in (left_count + 1)..hart_count {
                    cluster_edges.push(canonical(hart - 1, hart));
                }
                // The two chains are joined by exactly one bridge.  For a
                // two-hart program this is the only edge.
                cluster_edges.push(canonical(left_count - 1, left_count));
                cluster_edges
            }
        }
        MultihartInteractionGraph::Mesh => {
            if hart_count < 2 {
                Vec::new()
            } else {
                let rows = (hart_count as f64).sqrt().floor() as usize;
                let rows = rows.max(1);
                let columns = hart_count.div_ceil(rows);
                let mut mesh = Vec::new();
                for hart in 0..hart_count {
                    let row = hart / columns;
                    let column = hart % columns;
                    if column + 1 < columns && hart + 1 < hart_count {
                        mesh.push(canonical(hart, hart + 1));
                    }
                    let below = hart + columns;
                    if row + 1 < rows && below < hart_count {
                        mesh.push(canonical(hart, below));
                    }
                }
                mesh
            }
        }
        MultihartInteractionGraph::DisjointPairs => {
            if hart_count % 2 != 0 {
                Vec::new()
            } else {
                (0..hart_count)
                    .step_by(2)
                    .map(|hart| (hart, hart + 1))
                    .collect()
            }
        }
    };
    edges.sort_unstable();
    edges.dedup();
    edges.shuffle(rng);
    edges
}

struct ScheduledStreams<T> {
    harts: Vec<Vec<InstructionSequence<T>>>,
    coupled_slots: Vec<MultihartCoupledSlot>,
    hotspot_groups: Vec<MultihartHotspotGroupRecord>,
}

/// Realize the configured finite schedule domain once per generated program.
/// The selected values are persisted in the plan so a harness can reproduce
/// the exact launch/delay/epoch arrangement.  A value is selected only from
/// the configured domain and only when it fits the remaining per-hart budget;
/// no value is clamped or silently replaced.
fn realize_multihart_schedule<R: rand::Rng>(
    hart_count: u32,
    config: &MultihartSchedulePerturbationConfig,
    rng: &mut R,
) -> Result<MultihartSchedulePlan, RandomGenerationError> {
    config.validate()?;
    let shape = config.shapes[rng.random_range(0..config.shapes.len())];
    let owner_domain = if config.completion_owner_harts.is_empty() {
        vec![0_u32]
    } else {
        config.completion_owner_harts.clone()
    };
    if owner_domain.iter().any(|owner| *owner >= hart_count) {
        return Err(RandomGenerationError::new(
            "multihart schedule",
            format!(
                "completion_owner_harts {:?} contains a hart outside 0..{}; the domain is not clamped",
                owner_domain, hart_count
            ),
        ));
    }
    let completion_owner_hart = owner_domain[rng.random_range(0..owner_domain.len())];
    let launch_order = config.launch_orders[rng.random_range(0..config.launch_orders.len())];
    let backoff_strategy =
        config.backoff_strategies[rng.random_range(0..config.backoff_strategies.len())];
    let epoch_count = config.epoch_counts[rng.random_range(0..config.epoch_counts.len())];
    let mut order = (0..hart_count).collect::<Vec<_>>();
    match launch_order {
        MultihartLaunchOrder::HartIdAscending
        | MultihartLaunchOrder::PublisherFirst
        | MultihartLaunchOrder::VictimFirst => {}
        MultihartLaunchOrder::HartIdDescending => order.reverse(),
        MultihartLaunchOrder::ObserverFirst | MultihartLaunchOrder::AggressorFirst => {
            if hart_count > 1 {
                order.swap(0, 1);
            }
        }
        MultihartLaunchOrder::SeededPermutation => order.shuffle(rng),
    }

    let mut points = Vec::new();
    let mut per_hart_delay = vec![0_u64; hart_count as usize];
    let maximum = u64::from(config.max_total_delay_instructions_per_hart);
    let select_seeded_delay = |domain: &[u32], used: u64, rng: &mut R| {
        let remaining = maximum.saturating_sub(used);
        let candidates = domain
            .iter()
            .copied()
            .filter(|value| u64::from(*value) <= remaining)
            .collect::<Vec<_>>();
        if candidates.is_empty() {
            None
        } else {
            candidates
                .get(rng.random_range(0..candidates.len()))
                .copied()
        }
    };
    let phase_index = |phase: MultihartSchedulePhase| match phase {
        MultihartSchedulePhase::Launch => 0,
        MultihartSchedulePhase::PreTarget => 1,
        MultihartSchedulePhase::BetweenTargets => 2,
        MultihartSchedulePhase::PostTarget => 3,
        MultihartSchedulePhase::Poll => 4,
        MultihartSchedulePhase::Retry => 5,
        MultihartSchedulePhase::Completion => 6,
    };
    let mut fixed_values = vec![[None; 7]; hart_count as usize];
    let mut base_indices = vec![[None; 7]; hart_count as usize];
    for epoch in 0..epoch_count {
        for &hart_id in &order {
            let index = hart_id as usize;
            let domains = [
                (
                    MultihartSchedulePhase::Launch,
                    &config.pre_target_delay_counts,
                ),
                (
                    MultihartSchedulePhase::PreTarget,
                    &config.pre_target_delay_counts,
                ),
                (
                    MultihartSchedulePhase::BetweenTargets,
                    &config.between_target_delay_counts,
                ),
                (
                    MultihartSchedulePhase::PostTarget,
                    &config.post_target_delay_counts,
                ),
            ];
            for (phase, domain) in domains {
                let phase_index = phase_index(phase);
                let preferred_index = schedule_shape_index(
                    shape,
                    hart_id as usize,
                    hart_count as usize,
                    epoch,
                    phase_index,
                    domain.len(),
                );
                let delay = match backoff_strategy {
                    MultihartBackoffStrategy::None => 0,
                    MultihartBackoffStrategy::SeededTable => {
                        if shape == MultihartScheduleShape::SeededJitter {
                            select_seeded_delay(domain, per_hart_delay[index], rng)
                        } else {
                            select_shaped_delay(
                                domain,
                                preferred_index,
                                per_hart_delay[index],
                                maximum,
                            )
                        }
                        .ok_or_else(|| {
                                RandomGenerationError::new(
                                    "multihart schedule",
                                    format!(
                                        "no configured {phase:?} delay fits hart {hart_id} remaining budget {}",
                                        maximum.saturating_sub(per_hart_delay[index])
                                    ),
                                )
                            })?
                    }
                    MultihartBackoffStrategy::Fixed => {
                        if let Some(value) = fixed_values[index][phase_index] {
                            if u64::from(value)
                                > maximum.saturating_sub(per_hart_delay[index])
                            {
                                return Err(RandomGenerationError::new(
                                    "multihart schedule",
                                    format!(
                                        "fixed {phase:?} delay {value} exceeds hart {hart_id} remaining budget {}",
                                        maximum.saturating_sub(per_hart_delay[index])
                                    ),
                                ));
                            }
                            value
                        } else {
                            let occurrences = u64::from(epoch_count).saturating_mul(4);
                            let per_occurrence_budget = maximum
                                .saturating_sub(per_hart_delay[index])
                                .checked_div(occurrences.max(1))
                                .unwrap_or_default();
                            let candidates = if shape == MultihartScheduleShape::SeededJitter {
                                domain
                                    .iter()
                                    .copied()
                                    .filter(|value| u64::from(*value) <= per_occurrence_budget)
                                    .collect::<Vec<_>>()
                            } else {
                                domain
                                    .iter()
                                    .copied()
                                    .enumerate()
                                    .filter(|(candidate_index, value)| {
                                        *candidate_index <= preferred_index
                                            && u64::from(*value) <= per_occurrence_budget
                                    })
                                    .map(|(_, value)| value)
                                    .collect::<Vec<_>>()
                            };
                            let value = (if candidates.is_empty() {
                                None
                            } else {
                                candidates
                                    .get(rng.random_range(0..candidates.len()))
                                    .copied()
                            })
                            .ok_or_else(|| {
                                RandomGenerationError::new(
                                    "multihart schedule",
                                    format!(
                                        "no fixed {phase:?} delay fits hart {hart_id} remaining budget {}",
                                        maximum.saturating_sub(per_hart_delay[index])
                                    ),
                                )
                            })?;
                            fixed_values[index][phase_index] = Some(value);
                            value
                        }
                    }
                    MultihartBackoffStrategy::Linear
                    | MultihartBackoffStrategy::BoundedExponential => {
                        let base = *base_indices[index][phase_index].get_or_insert_with(|| {
                            if shape == MultihartScheduleShape::SeededJitter {
                                rng.random_range(0..domain.len())
                            } else {
                                preferred_index
                            }
                        });
                        let growth = match backoff_strategy {
                            MultihartBackoffStrategy::Linear => usize::try_from(epoch)
                                .unwrap_or(usize::MAX)
                                .saturating_add(phase_index),
                            MultihartBackoffStrategy::BoundedExponential => {
                                let exponent = usize::try_from(epoch.min(16)).unwrap_or(16);
                                (1usize << exponent).saturating_add(phase_index)
                            }
                            _ => unreachable!(),
                        };
                        let desired_index = base.saturating_add(growth).min(domain.len() - 1);
                        let remaining = maximum.saturating_sub(per_hart_delay[index]);
                        let candidates = domain
                            .iter()
                            .enumerate()
                            .filter(|(candidate_index, value)| {
                                *candidate_index <= desired_index
                                    && u64::from(**value) <= remaining
                            })
                            .map(|(_, value)| *value)
                            .collect::<Vec<_>>();
                        candidates.last().copied().ok_or_else(|| {
                            RandomGenerationError::new(
                                "multihart schedule",
                                format!(
                                    "no {backoff_strategy:?} {phase:?} delay fits hart {hart_id} remaining budget {remaining}"
                                ),
                            )
                        })?
                    }
                };
                per_hart_delay[index] = per_hart_delay[index]
                    .checked_add(u64::from(delay))
                    .ok_or_else(|| {
                        RandomGenerationError::new(
                            "multihart schedule",
                            format!("hart {hart_id} schedule delay total overflowed"),
                        )
                    })?;
                points.push(MultihartSchedulePoint {
                    hart_id,
                    epoch,
                    phase,
                    delay_count: delay,
                    strategy: backoff_strategy,
                });
            }
        }
    }
    Ok(MultihartSchedulePlan {
        shape,
        completion_owner_hart,
        launch_order,
        realized_hart_order: order.into_iter().map(|hart| hart as u32).collect(),
        backoff_strategy,
        epoch_count,
        points,
        max_total_delay_instructions_per_hart: config.max_total_delay_instructions_per_hart,
    })
}

fn schedule_shape_index(
    shape: MultihartScheduleShape,
    hart_id: usize,
    hart_count: usize,
    epoch: u32,
    phase_index: usize,
    domain_len: usize,
) -> usize {
    if domain_len == 0 {
        return 0;
    }
    let max_index = domain_len - 1;
    let last_hart = hart_count.saturating_sub(1).max(1);
    let cluster_boundary = hart_count.div_ceil(2);
    let raw = match shape {
        MultihartScheduleShape::Synchronized => {
            (usize::try_from(epoch).unwrap_or(usize::MAX) + phase_index) % domain_len
        }
        MultihartScheduleShape::AscendingSkew => {
            (hart_id.saturating_mul(max_index) / last_hart + phase_index) % domain_len
        }
        MultihartScheduleShape::DescendingSkew => {
            ((last_hart.saturating_sub(hart_id)).saturating_mul(max_index) / last_hart
                + phase_index)
                % domain_len
        }
        MultihartScheduleShape::AlternatingEdges => {
            let edge = if hart_id % 2 == 0 { 0 } else { max_index };
            (edge + phase_index + usize::try_from(epoch).unwrap_or(usize::MAX)) % domain_len
        }
        MultihartScheduleShape::BurstByHart => {
            if hart_id == 0 {
                max_index
            } else {
                (phase_index + usize::try_from(epoch).unwrap_or(usize::MAX)) % domain_len
            }
        }
        MultihartScheduleShape::Wavefront => {
            (hart_id + usize::try_from(epoch).unwrap_or(usize::MAX) + phase_index) % domain_len
        }
        MultihartScheduleShape::Convoy => {
            let leader = (usize::try_from(epoch).unwrap_or(usize::MAX) / 2) % hart_count.max(1);
            if hart_id == leader {
                max_index
            } else {
                (phase_index + hart_id) % domain_len
            }
        }
        MultihartScheduleShape::BarrierSkew => {
            (usize::try_from(epoch)
                .unwrap_or(usize::MAX)
                .saturating_add(phase_index)
                .saturating_mul(max_index.max(1)))
                % domain_len
        }
        MultihartScheduleShape::ClusterFirst => {
            let right_cluster = hart_id >= cluster_boundary;
            let cluster_bias = if right_cluster { max_index } else { 0 };
            (cluster_bias + phase_index) % domain_len
        }
        MultihartScheduleShape::SeededJitter => 0,
        MultihartScheduleShape::RoundRobin => {
            (hart_id
                .saturating_add(usize::try_from(epoch).unwrap_or(usize::MAX))
                .saturating_add(phase_index))
                % domain_len
        }
        MultihartScheduleShape::PairwisePingPong => {
            let pair = hart_id / 2;
            let pair_edge = if (pair + usize::try_from(epoch).unwrap_or(usize::MAX)) % 2 == 0 {
                if hart_id % 2 == 0 { 0 } else { max_index }
            } else if hart_id % 2 == 0 {
                max_index
            } else {
                0
            };
            (pair_edge + phase_index) % domain_len
        }
        MultihartScheduleShape::ProducerFirst => {
            if hart_id == 0 {
                phase_index % domain_len
            } else {
                (hart_id.saturating_mul(max_index) / last_hart + phase_index) % domain_len
            }
        }
        MultihartScheduleShape::ConsumerFirst => {
            if hart_id == 0 {
                (max_index + phase_index) % domain_len
            } else {
                phase_index % domain_len
            }
        }
        MultihartScheduleShape::LateJoin => {
            let late = hart_id >= cluster_boundary;
            let epoch_phase = usize::try_from(epoch).unwrap_or(usize::MAX) % domain_len;
            if late {
                (max_index + epoch_phase + phase_index) % domain_len
            } else {
                (epoch_phase + phase_index) % domain_len
            }
        }
        MultihartScheduleShape::EarlyExit => {
            let early = hart_id >= cluster_boundary;
            if early {
                phase_index % domain_len
            } else {
                (max_index + phase_index) % domain_len
            }
        }
        MultihartScheduleShape::OwnerRotation => {
            let leader = usize::try_from(epoch).unwrap_or(usize::MAX) % hart_count.max(1);
            if hart_id == leader {
                phase_index % domain_len
            } else {
                (max_index + phase_index + hart_id) % domain_len
            }
        }
        MultihartScheduleShape::BoundedShuffle => {
            // This is a deterministic finite permutation over the configured
            // delay domain.  It deliberately uses only serialized schedule
            // coordinates; the runtime capsule never samples or waits.
            let key = (hart_id as u64)
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                .wrapping_add(u64::from(epoch).wrapping_mul(0xbf58_476d_1ce4_e5b9))
                .wrapping_add((phase_index as u64).wrapping_mul(0x94d0_49bb_1331_11eb));
            (bounded_schedule_mix(key) as usize) % domain_len
        }
        MultihartScheduleShape::EpochStagger => {
            let epoch_bias = usize::try_from(epoch)
                .unwrap_or(usize::MAX)
                .saturating_mul(2)
                .saturating_add(phase_index);
            (hart_id.saturating_mul(max_index) / last_hart + epoch_bias) % domain_len
        }
        MultihartScheduleShape::FanOutFanIn => {
            let upper_cluster = hart_id >= cluster_boundary;
            let reverse = phase_index >= 3;
            let favored = if reverse {
                !upper_cluster
            } else {
                upper_cluster
            };
            if favored {
                phase_index % domain_len
            } else {
                (max_index + phase_index + hart_id) % domain_len
            }
        }
        MultihartScheduleShape::RelayWave => {
            let forward = (hart_id
                .saturating_add(usize::try_from(epoch).unwrap_or(usize::MAX))
                .saturating_add(phase_index))
                % domain_len;
            if phase_index >= 3 {
                max_index.saturating_sub(forward.min(max_index))
            } else {
                forward
            }
        }
    };
    raw.min(max_index)
}

fn bounded_schedule_mix(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

fn select_shaped_delay(
    domain: &[u32],
    preferred_index: usize,
    used: u64,
    maximum: u64,
) -> Option<u32> {
    let remaining = maximum.saturating_sub(used);
    domain
        .iter()
        .copied()
        .enumerate()
        .filter(|(index, value)| *index <= preferred_index && u64::from(*value) <= remaining)
        .map(|(_, value)| value)
        .next_back()
}

fn ratio_count(total: usize, ratio: f64) -> usize {
    ((total as f64) * ratio).round().clamp(0.0, total as f64) as usize
}

fn select_memory_pairs<T, R>(
    hart_a_id: usize,
    hart_b_id: usize,
    hart0: &[InstructionSequence<T>],
    hart1: &[InstructionSequence<T>],
    target: usize,
    random_config: &RandomConfig,
    config: &MultihartSequenceConfig,
    constraints: InstructionStreamGenerationConstraints,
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
    let shared = config
        .address_topologies
        .iter()
        .copied()
        .filter(|topology| topology.shares_bytes())
        .collect::<Vec<_>>();
    let nonshared = config
        .address_topologies
        .iter()
        .copied()
        .filter(|topology| !topology.shares_bytes())
        .collect::<Vec<_>>();
    if shared_target > 0 && shared.is_empty() {
        return Err(RandomGenerationError::new(
            "multihart address topology",
            format!(
                "shared_address_ratio requests {shared_target} byte-sharing pair(s), but neither SameAddress nor PartialOverlap is present in address_topologies"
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
    if nonshared_target > 0
        && random_config
            .memory_access_config
            .cache_block_size_bytes
            .is_none()
    {
        return Err(RandomGenerationError::new(
            "multihart address topology",
            "SameCacheLine/DifferentCacheLine require memory_access_config.cache_block_size_bytes",
        ));
    }
    let mut shared_requests = Vec::with_capacity(target);
    shared_requests.extend(std::iter::repeat_n(true, shared_target));
    shared_requests.extend(std::iter::repeat_n(false, nonshared_target));
    shared_requests.shuffle(rng);
    let mut selected = Vec::new();

    for request_shared in shared_requests {
        let mut topology_domain = if request_shared {
            shared.clone()
        } else {
            nonshared.clone()
        };
        topology_domain.shuffle(rng);
        let mut scenario_domain = config
            .memory_interaction_scenarios
            .iter()
            .copied()
            .filter(|scenario| *scenario != MultihartMemoryInteractionScenario::AnyMemory)
            .collect::<Vec<_>>();
        scenario_domain.shuffle(rng);
        if config.prefer_writer_pressure {
            scenario_domain.sort_by_key(|scenario| !scenario_has_writer_pressure(*scenario));
        }
        if config
            .memory_interaction_scenarios
            .contains(&MultihartMemoryInteractionScenario::AnyMemory)
        {
            // AnyMemory is an explicit final domain member.  Directed typed
            // relationships get the first chance when both are configured.
            scenario_domain.push(MultihartMemoryInteractionScenario::AnyMemory);
        }
        let mut realized = None;
        'scenario: for requested_scenario in scenario_domain.iter().copied() {
            for topology in topology_domain.iter().copied() {
                for &slot1 in &candidates1 {
                    if used_hart1.contains(&slot1) {
                        continue;
                    }
                    let Some(right_class) = sequence_memory_access_class(&hart1[slot1]) else {
                        continue;
                    };
                    for &slot0 in &candidates0 {
                        if used_hart0.contains(&slot0) {
                            continue;
                        }
                        let Some(left_class) = sequence_memory_access_class(&hart0[slot0]) else {
                            continue;
                        };
                        if !pair_matches_memory_scenario(
                            left_class,
                            right_class,
                            requested_scenario,
                        ) {
                            continue;
                        }
                        if let Some((rewritten, registers_correlated)) = attempt_memory_topology(
                            &hart0[slot0],
                            &hart1[slot1],
                            topology,
                            random_config,
                            constraints,
                        ) {
                            realized = Some((
                                slot0,
                                slot1,
                                rewritten,
                                registers_correlated,
                                topology,
                                classify_memory_scenario(left_class, right_class),
                                left_class,
                                right_class,
                            ));
                            break 'scenario;
                        }
                    }
                }
            }
        }
        let Some((
            slot0,
            slot1,
            rewritten,
            registers_correlated,
            topology,
            memory_scenario,
            hart_a_memory_class,
            hart_b_memory_class,
        )) = realized
        else {
            return Err(RandomGenerationError::new(
                "multihart address topology",
                format!(
                    "cannot realize any configured {} topology {:?} with typed memory scenario domain {:?} after selecting {} of {target}; no target was dropped and no unconfigured scenario/topology was substituted",
                    if request_shared {
                        "shared"
                    } else {
                        "non-shared"
                    },
                    topology_domain,
                    scenario_domain,
                    selected.len(),
                ),
            ));
        };
        used_hart0.insert(slot0);
        used_hart1.insert(slot1);
        candidates0.retain(|slot| *slot != slot0);
        candidates1.retain(|slot| *slot != slot1);
        selected.push(SelectedPair {
            hart_a_id,
            hart_a_original_slot: slot0,
            hart_b_id,
            hart_b_original_slot: slot1,
            hart_a_sequence: hart0[slot0].clone(),
            kind: interaction_kind(hart_a_memory_class, hart_b_memory_class),
            topology: Some(topology),
            memory_scenario: Some(memory_scenario),
            hart_a_memory_class: Some(hart_a_memory_class),
            hart_b_memory_class: Some(hart_b_memory_class),
            hart_b_sequence: rewritten,
            registers_correlated,
            memory_related: true,
        });
    }
    Ok(selected)
}

fn select_correlated_register_pairs<T, R>(
    hart_a_id: usize,
    hart_b_id: usize,
    hart0: &[InstructionSequence<T>],
    hart1: &[InstructionSequence<T>],
    target: usize,
    random_config: &RandomConfig,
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
            if let Some(rewritten) =
                attempt_register_correlation(&hart0[slot0], &hart1[slot1], random_config)
            {
                used_hart0.insert(slot0);
                used_hart1.insert(slot1);
                selected.push(SelectedPair {
                    hart_a_id,
                    hart_a_original_slot: slot0,
                    hart_b_id,
                    hart_b_original_slot: slot1,
                    hart_a_sequence: hart0[slot0].clone(),
                    hart_b_sequence: rewritten,
                    kind: MultihartInteractionKind::CorrelatedHartLocalRegisters,
                    topology: None,
                    memory_scenario: None,
                    hart_a_memory_class: None,
                    hart_b_memory_class: None,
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
        let has_memory = sequence_is_generic_memory_interaction_candidate(sequence);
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

fn sequence_is_generic_memory_interaction_candidate<T>(sequence: &InstructionSequence<T>) -> bool
where
    T: RuntimeOperandAccess + InstructionSequenceHints + InstructionSequenceItem,
{
    // LR/SC has a reservation and forward-progress contract that an arbitrary
    // paired memory target can invalidate.  It is covered only by the
    // dedicated bounded protocol builder below.  Vector/cache-block footprints
    // are also excluded here because their concrete byte ranges require a
    // family-specific adapter rather than a scalar base rewrite.
    sequence.instruction.sequence_lr_sc_operation().is_none()
        && first_effective_address(sequence).is_some()
}

fn schedule_blocks<T, R>(
    harts: Vec<Vec<InstructionSequence<T>>>,
    mut pairs: Vec<SelectedPair<T>>,
    mut hotspots: Vec<SelectedHotspotGroup<T>>,
    independent_range: (usize, usize),
    interaction_range: (usize, usize),
    rng: &mut R,
) -> ScheduledStreams<T>
where
    T: Clone,
    R: rand::Rng,
{
    pairs.shuffle(rng);
    hotspots.shuffle(rng);
    let mut paired_slots = vec![HashSet::new(); harts.len()];
    for pair in &pairs {
        paired_slots[pair.hart_a_id].insert(pair.hart_a_original_slot);
        paired_slots[pair.hart_b_id].insert(pair.hart_b_original_slot);
    }
    for group in &hotspots {
        for member in &group.members {
            paired_slots[member.hart_id].insert(member.original_slot);
        }
    }
    let mut independent = harts
        .into_iter()
        .enumerate()
        .map(|(hart_id, stream)| {
            let mut values = stream
                .into_iter()
                .enumerate()
                .filter_map(|(slot, sequence)| {
                    (!paired_slots[hart_id].contains(&slot)).then_some(sequence)
                })
                .collect::<Vec<_>>();
            values.shuffle(rng);
            VecDeque::from(values)
        })
        .collect::<Vec<_>>();
    let mut pairs = VecDeque::from(pairs);
    let mut output = (0..independent.len())
        .map(|_| Vec::new())
        .collect::<Vec<_>>();
    let mut coupled_slots = Vec::new();
    let mut hotspot_groups = Vec::with_capacity(hotspots.len());
    for group in hotspots {
        let mut members = Vec::with_capacity(group.members.len());
        for member in group.members {
            let slot = output[member.hart_id].len();
            output[member.hart_id].push(member.sequence);
            members.push(MultihartHotspotMemberRecord {
                hart_id: member.hart_id as u32,
                slot,
                memory_class: member.memory_class,
                original_typed_opcode: member.original_typed_opcode,
                effective_address: member.effective_address,
                access_width_bytes: member.access_width_bytes,
            });
        }
        members.sort_by_key(|member| member.hart_id);
        hotspot_groups.push(MultihartHotspotGroupRecord {
            group_index: group.group_index,
            scenario: group.scenario,
            topology: group.topology,
            effective_address: group.effective_address,
            members,
        });
    }
    let mut emit_interaction = !pairs.is_empty() && rng.random::<bool>();

    while !pairs.is_empty() || independent.iter().any(|stream| !stream.is_empty()) {
        if emit_interaction && !pairs.is_empty() {
            let length = rng.random_range(interaction_range.0..=interaction_range.1);
            for _ in 0..length {
                let Some(pair) = pairs.pop_front() else {
                    break;
                };
                let hart_a_slot = output[pair.hart_a_id].len();
                let hart_b_slot = output[pair.hart_b_id].len();
                output[pair.hart_a_id].push(pair.hart_a_sequence);
                output[pair.hart_b_id].push(pair.hart_b_sequence);
                coupled_slots.push(MultihartCoupledSlot {
                    hart_a_id: pair.hart_a_id as u32,
                    hart_a_slot,
                    hart_b_id: pair.hart_b_id as u32,
                    hart_b_slot,
                    interaction_kind: pair.kind,
                    address_topology: pair.topology,
                    memory_scenario: pair.memory_scenario,
                    hart_a_memory_class: pair.hart_a_memory_class,
                    hart_b_memory_class: pair.hart_b_memory_class,
                    register_numbers_correlated: pair.registers_correlated,
                    memory_addresses_related: pair.memory_related,
                });
            }
        } else {
            let length = rng.random_range(independent_range.0..=independent_range.1);
            for _ in 0..length {
                for (hart_id, stream) in independent.iter_mut().enumerate() {
                    if let Some(sequence) = stream.pop_front() {
                        output[hart_id].push(sequence);
                    }
                }
                if independent.iter().all(VecDeque::is_empty) {
                    break;
                }
            }
        }
        emit_interaction = !emit_interaction;
        if pairs.is_empty() {
            emit_interaction = false;
        } else if independent.iter().all(VecDeque::is_empty) {
            emit_interaction = true;
        }
    }

    ScheduledStreams {
        harts: output,
        coupled_slots,
        hotspot_groups,
    }
}

fn interaction_kind(
    left: MultihartMemoryAccessClass,
    right: MultihartMemoryAccessClass,
) -> MultihartInteractionKind {
    match (class_is_atomic_access(left), class_is_atomic_access(right)) {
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
    random_config: &RandomConfig,
) -> Option<HashMap<PhysicalRegisterKey, PhysicalRegisterKey>>
where
    T: RuntimeOperandAccess,
{
    let comparable = |register: PhysicalRegisterKey| {
        register.bank == RegisterBank::Integer
            && random_config.integer_register_is_comparable(register.physical_number)
    };
    let sources = sequence_registers(hart1);
    let targets = sequence_registers(hart0)
        .into_iter()
        .filter(|register| comparable(*register))
        .collect::<Vec<_>>();
    let mut mapping = HashMap::new();
    let mut used_outputs = sources
        .iter()
        .copied()
        .filter(|register| !comparable(*register))
        .collect::<HashSet<_>>();
    let mut correlated = false;

    // Preserve existing same-number relationships first.  This prevents a
    // later rewrite from stealing that destination and merging two distinct
    // source registers.
    for source in sources
        .iter()
        .copied()
        .filter(|source| comparable(*source) && targets.contains(source))
    {
        used_outputs.insert(source);
        correlated = true;
    }
    for source in sources
        .into_iter()
        .filter(|source| comparable(*source) && !targets.contains(source))
    {
        if let Some(target) = targets
            .iter()
            .copied()
            .find(|target| !used_outputs.contains(target))
        {
            mapping.insert(source, target);
            used_outputs.insert(target);
            correlated = true;
        } else if !used_outputs.insert(source) {
            return None;
        }
    }
    correlated.then_some(mapping)
}

fn apply_register_mapping<T>(
    sequence: &mut InstructionSequence<T>,
    mapping: &HashMap<PhysicalRegisterKey, PhysicalRegisterKey>,
) -> Option<bool>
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
            {
                changed |= component
                    .set_register_operand(operand.name, target.assignment())
                    .ok()?;
            }
        }
    }
    Some(changed)
}

fn attempt_register_correlation<T>(
    hart0: &InstructionSequence<T>,
    hart1: &InstructionSequence<T>,
    random_config: &RandomConfig,
) -> Option<InstructionSequence<T>>
where
    T: Clone + RuntimeOperandAccess,
{
    let mapping = register_mapping(hart0, hart1, random_config)?;
    let mut candidate = hart1.clone();
    apply_register_mapping(&mut candidate, &mapping)?;
    Some(candidate)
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
    target_alignment: u16,
    topology: MultihartAddressTopology,
    range: (u64, u64),
    cache_block_size_bytes: Option<u32>,
) -> Option<u64> {
    let source_width = u64::from(source_width);
    let target_width = u64::from(target_width);
    let target_alignment = u64::from(target_alignment.max(1));
    if source_width == 0 || target_width == 0 || range.0 > range.1 {
        return None;
    }
    let source_end = source_effective.checked_add(source_width - 1)?;
    let target_fits = |candidate: u64, upper_bound: u64| {
        candidate >= range.0
            && candidate % target_alignment == 0
            && candidate
                .checked_add(target_width - 1)
                .is_some_and(|end| end <= range.1 && end <= upper_bound)
    };
    let align_up = |value: u64| {
        let remainder = value % target_alignment;
        if remainder == 0 {
            Some(value)
        } else {
            value.checked_add(target_alignment - remainder)
        }
    };
    match topology {
        MultihartAddressTopology::SameAddress => {
            target_fits(source_effective, range.1).then_some(source_effective)
        }
        MultihartAddressTopology::PartialOverlap => {
            let first = source_effective.saturating_sub(target_width - 1);
            let last = source_end;
            let mut candidate = align_up(first)?;
            let mut best = None;
            while candidate <= last {
                if candidate != source_effective && target_fits(candidate, range.1) {
                    let target_end = candidate.checked_add(target_width - 1)?;
                    let overlap_start = candidate.max(source_effective);
                    let overlap_end = target_end.min(source_end);
                    if overlap_start <= overlap_end {
                        let overlap = overlap_end - overlap_start + 1;
                        let distance = candidate.abs_diff(source_effective);
                        let score = (overlap, std::cmp::Reverse(distance), candidate);
                        if best
                            .as_ref()
                            .is_none_or(|(best_score, _)| score > *best_score)
                        {
                            best = Some((score, candidate));
                        }
                    }
                }
                if candidate == last {
                    break;
                }
                let Some(next) = candidate.checked_add(target_alignment) else {
                    break;
                };
                candidate = next;
            }
            best.map(|(_, candidate)| candidate)
        }
        MultihartAddressTopology::SameCacheLine => {
            let block_size = u64::from(cache_block_size_bytes?);
            let block = source_effective & !(block_size - 1);
            let block_end = block.checked_add(block_size - 1)?;
            if source_end > block_end {
                return None;
            }
            let after_start = source_end.checked_add(1)?.max(block).max(range.0);
            let after =
                align_up(after_start).filter(|candidate| target_fits(*candidate, block_end));
            if after.is_some() {
                return after;
            }
            let before_start = block.max(range.0);
            let before = align_up(before_start)?;
            target_fits(before, source_effective.checked_sub(1)?).then_some(before)
        }
        MultihartAddressTopology::DifferentCacheLine => {
            let block_size = u64::from(cache_block_size_bytes?);
            let source_block = source_effective & !(block_size - 1);
            let source_block_end = source_block.checked_add(block_size - 1)?;
            if source_end > source_block_end {
                return None;
            }
            [
                source_block.checked_add(block_size),
                source_block.checked_sub(block_size),
            ]
            .into_iter()
            .flatten()
            .find_map(|block| {
                let block_end = block.checked_add(block_size - 1)?;
                let candidate = align_up(block.max(range.0))?;
                (block != source_block && target_fits(candidate, block_end)).then_some(candidate)
            })
        }
    }
}

fn address_topology_holds(
    source_effective: u64,
    source_width: u16,
    target_effective: u64,
    target_width: u16,
    topology: MultihartAddressTopology,
    cache_block_size_bytes: Option<u32>,
) -> bool {
    let Some(source_end) = source_effective.checked_add(u64::from(source_width).saturating_sub(1))
    else {
        return false;
    };
    let Some(target_end) = target_effective.checked_add(u64::from(target_width).saturating_sub(1))
    else {
        return false;
    };
    let overlaps = source_effective <= target_end && target_effective <= source_end;
    match topology {
        MultihartAddressTopology::SameAddress => source_effective == target_effective,
        MultihartAddressTopology::PartialOverlap => {
            source_effective != target_effective && overlaps
        }
        MultihartAddressTopology::SameCacheLine => {
            let Some(block_size) = cache_block_size_bytes.map(u64::from) else {
                return false;
            };
            let source_block = source_effective & !(block_size - 1);
            let target_block = target_effective & !(block_size - 1);
            source_block == target_block
                && source_end < source_block.saturating_add(block_size)
                && target_end < target_block.saturating_add(block_size)
                && !overlaps
        }
        MultihartAddressTopology::DifferentCacheLine => {
            let Some(block_size) = cache_block_size_bytes.map(u64::from) else {
                return false;
            };
            let source_block = source_effective & !(block_size - 1);
            let target_block = target_effective & !(block_size - 1);
            source_block != target_block
                && source_end < source_block.saturating_add(block_size)
                && target_end < target_block.saturating_add(block_size)
        }
    }
}

fn attempt_memory_topology<T>(
    hart0: &InstructionSequence<T>,
    hart1: &InstructionSequence<T>,
    topology: MultihartAddressTopology,
    random_config: &RandomConfig,
    constraints: InstructionStreamGenerationConstraints,
) -> Option<(InstructionSequence<T>, bool)>
where
    T: Clone + RuntimeOperandAccess + InstructionSequenceHints + InstructionSequenceItem,
{
    if hart0.instruction.memory_operands().is_empty()
        || hart1.instruction.memory_operands().is_empty()
    {
        return None;
    }
    let (source_effective, source_width, _) = first_effective_address(hart0)?;
    let (_, target_width, target_offset) = first_effective_address(hart1)?;
    let target_alignment = required_sequence_alignment(hart1, constraints).unwrap_or(1);
    let target_effective = target_effective_address(
        source_effective,
        source_width,
        target_width,
        target_alignment,
        topology,
        random_config.memory_access_config.memory_base_address_range,
        random_config.memory_access_config.cache_block_size_bytes,
    )?;
    let target_base = if target_offset >= 0 {
        target_effective.checked_sub(target_offset as u64)?
    } else {
        target_effective.checked_add(target_offset.unsigned_abs())?
    };
    let mut candidate = hart1.clone();
    // Address coupling only relocates hart 1's existing BaseAddress setup.
    // Its opcode and architectural operands remain untouched.  Hart-local
    // register-number correlation is a separate configured strategy and must
    // not be smuggled in as a side effect of sharing memory.
    let target_register = PhysicalRegisterKey::from(
        hart1
            .instruction
            .memory_operands()
            .into_iter()
            .next()?
            .base_register?
            .register,
    );
    set_base_immediate(&mut candidate, target_register, target_base);
    let (observed, observed_width, _) = first_effective_address(&candidate)?;
    (observed == target_effective
        && observed % u64::from(target_alignment.max(1)) == 0
        && observed_width == target_width
        && address_topology_holds(
            source_effective,
            source_width,
            observed,
            observed_width,
            topology,
            random_config.memory_access_config.cache_block_size_bytes,
        ))
    .then_some((candidate, false))
}

#[cfg(test)]
mod tests {
    use rand::{SeedableRng as _, rngs::StdRng};
    use riscv_instruction_types::{
        AsmDecodeWithContext, CrossHartActivePteGlobality, CrossHartActiveSatpConfig,
        CrossHartActiveSatpScenario, CrossHartActiveSatpTarget, CrossHartCmoConfig,
        CrossHartCmoScenario, CrossHartFenceConfig, CrossHartFenceScenario,
        CrossHartInstructionFetchConfig, CrossHartInstructionFetchScenario,
        CrossHartNonTemporalHintConfig, CrossHartNonTemporalHintScenario,
        CrossHartRemoteShootdownIpiConfig, CrossHartShadowStackConfig,
        CrossHartShadowStackScenario, CrossHartStackFrameConfig, CrossHartStackFrameScenario,
        CrossHartTableJumpConfig, CrossHartTableJumpScenario, CrossHartTranslationFenceConfig,
        CrossHartVectorMemoryConfig, CrossHartVectorMemoryScenario, CrossHartZawrsConfig,
        CrossHartZawrsScenario, IsaDecodeContext, IsaProfile, MemoryAccessConfig,
        MultihartAddressTopology, MultihartBackoffStrategy, MultihartHotspotConfig,
        MultihartLaunchOrder, MultihartSchedulePerturbationConfig, MultihartSchedulePhase,
        MultihartSchedulePlan, MultihartSchedulePoint, MultihartScheduleShape,
        MultihartSequenceConfig, PseudoInstruction, RandomConfig, XLenImmediate,
    };

    use super::*;
    use crate::RiscvInstruction;

    #[test]
    fn capability_matrix_keeps_every_family_and_marks_missing_extensions() {
        let minimal = build_multihart_capability_matrix_plan(XLen::X64, ["I", "Zicsr", "Zifencei"])
            .expect("minimal capability matrix");
        assert_eq!(
            minimal.schedule_shapes,
            MultihartSchedulePerturbationConfig::extended_shapes()
        );
        assert_eq!(minimal.address_topologies, MultihartAddressTopology::ALL);
        assert_eq!(
            minimal.interaction_graphs,
            MultihartInteractionGraph::EXTENDED
        );
        assert_eq!(
            minimal.memory_interaction_scenarios,
            MultihartMemoryInteractionScenario::ALL
        );
        assert!(minimal.family_cells.iter().any(|cell| cell.supported));
        let atomic = minimal
            .family_cells
            .iter()
            .find(|cell| cell.family_name == "RMW-PUBLICATION")
            .expect("atomic family remains in denominator");
        assert!(!atomic.supported);
        assert!(atomic.missing_extensions.iter().any(|ext| ext == "zaamo"));

        let atomic_profile =
            build_multihart_capability_matrix_plan(XLen::X64, ["I", "Zaamo", "Zalrsc", "Zicsr"])
                .expect("atomic capability matrix");
        let atomic = atomic_profile
            .family_cells
            .iter()
            .find(|cell| cell.family_name == "RMW-PUBLICATION")
            .expect("atomic family");
        assert!(atomic.supported, "missing={:?}", atomic.missing_extensions);
    }

    #[test]
    fn materialized_schedule_adds_only_pseudo_nops_and_preserves_targets() {
        let target0 =
            RiscvInstruction::decode_asm_with_context("add x8, x9, x10", IsaDecodeContext::RV64)
                .expect("decode hart 0 target");
        let target1 =
            RiscvInstruction::decode_asm_with_context("sub x11, x12, x13", IsaDecodeContext::RV64)
                .expect("decode hart 1 target");
        let mut program = MultihartInstructionProgram {
            harts: vec![
                vec![InstructionSequence::new(target0.clone())],
                vec![InstructionSequence::new(target1.clone())],
            ],
            plan: MultihartSequencePlan {
                hart_count: 2,
                schedule: MultihartSchedulePlan {
                    shape: MultihartScheduleShape::SeededJitter,
                    completion_owner_hart: 0,
                    launch_order: MultihartLaunchOrder::SeededPermutation,
                    realized_hart_order: Vec::new(),
                    backoff_strategy: MultihartBackoffStrategy::Linear,
                    epoch_count: 2,
                    points: vec![
                        MultihartSchedulePoint {
                            hart_id: 0,
                            epoch: 0,
                            phase: MultihartSchedulePhase::Launch,
                            delay_count: 2,
                            strategy: MultihartBackoffStrategy::Linear,
                        },
                        MultihartSchedulePoint {
                            hart_id: 0,
                            epoch: 1,
                            phase: MultihartSchedulePhase::PostTarget,
                            delay_count: 1,
                            strategy: MultihartBackoffStrategy::Linear,
                        },
                        MultihartSchedulePoint {
                            hart_id: 1,
                            epoch: 0,
                            phase: MultihartSchedulePhase::BetweenTargets,
                            delay_count: 3,
                            strategy: MultihartBackoffStrategy::Linear,
                        },
                    ],
                    max_total_delay_instructions_per_hart: 4,
                },
                generator_loops_are_bounded: true,
                ..MultihartSequencePlan::default()
            },
        };

        materialize_multihart_schedule(&mut program).expect("finite schedule materializes");
        assert_eq!(program.harts[0][0].instruction, target0);
        assert_eq!(program.harts[1][0].instruction, target1);
        assert_eq!(program.harts[0][0].pre_instructions.len(), 2);
        assert_eq!(program.harts[0][0].post_instructions.len(), 1);
        assert_eq!(program.harts[1][0].post_instructions.len(), 3);
        assert!(program.harts.iter().all(|hart| {
            hart.iter()
                .flat_map(|sequence| {
                    sequence
                        .pre_instructions
                        .iter()
                        .chain(sequence.post_instructions.iter())
                })
                .all(|instruction| *instruction == RiscvInstruction::Pseudo(PseudoInstruction::Nop))
        }));
    }

    #[test]
    fn materialized_schedule_rejects_nonzero_delay_without_a_target_stream() {
        let mut program = MultihartInstructionProgram {
            harts: vec![Vec::new()],
            plan: MultihartSequencePlan {
                hart_count: 1,
                schedule: MultihartSchedulePlan {
                    backoff_strategy: MultihartBackoffStrategy::Fixed,
                    points: vec![MultihartSchedulePoint {
                        hart_id: 0,
                        epoch: 0,
                        phase: MultihartSchedulePhase::Launch,
                        delay_count: 1,
                        strategy: MultihartBackoffStrategy::Fixed,
                    }],
                    max_total_delay_instructions_per_hart: 1,
                    ..MultihartSchedulePlan::default()
                },
                generator_loops_are_bounded: true,
                ..MultihartSequencePlan::default()
            },
        };
        let error = materialize_multihart_schedule(&mut program)
            .expect_err("an absent target stream cannot host schedule delay");
        assert!(error.to_string().contains("no sequence"));
    }

    #[test]
    fn schedule_backoff_strategies_have_distinct_bounded_realizations() {
        let make_config = |strategy| MultihartSchedulePerturbationConfig {
            pre_target_delay_counts: vec![0, 1, 2, 4, 8],
            between_target_delay_counts: vec![0, 1, 2, 4, 8],
            post_target_delay_counts: vec![0, 1, 2, 4, 8],
            launch_orders: vec![MultihartLaunchOrder::HartIdAscending],
            backoff_strategies: vec![strategy],
            epoch_counts: vec![4],
            shapes: vec![MultihartScheduleShape::SeededJitter],
            completion_owner_harts: Vec::new(),
            max_total_delay_instructions_per_hart: 64,
        };

        for strategy in [
            MultihartBackoffStrategy::Fixed,
            MultihartBackoffStrategy::Linear,
            MultihartBackoffStrategy::BoundedExponential,
            MultihartBackoffStrategy::SeededTable,
        ] {
            let mut rng = StdRng::seed_from_u64(0x5343_4845_4455_4c45);
            let plan = realize_multihart_schedule(2, &make_config(strategy), &mut rng)
                .expect("configured schedule strategy must realize");
            assert_eq!(plan.backoff_strategy, strategy);
            assert_eq!(plan.realized_hart_order.len(), 2);
            assert_eq!(
                plan.realized_hart_order
                    .iter()
                    .copied()
                    .collect::<BTreeSet<_>>(),
                BTreeSet::from([0, 1])
            );
            assert_eq!(plan.points.len(), 2 * 4 * 4);
            for hart in 0..2 {
                let total = plan
                    .points
                    .iter()
                    .filter(|point| point.hart_id == hart)
                    .map(|point| u64::from(point.delay_count))
                    .sum::<u64>();
                assert!(total <= 64);
            }
            if strategy == MultihartBackoffStrategy::Fixed {
                for phase in [
                    MultihartSchedulePhase::Launch,
                    MultihartSchedulePhase::PreTarget,
                    MultihartSchedulePhase::BetweenTargets,
                    MultihartSchedulePhase::PostTarget,
                ] {
                    let values = plan
                        .points
                        .iter()
                        .filter(|point| point.hart_id == 0 && point.phase == phase)
                        .map(|point| point.delay_count)
                        .collect::<Vec<_>>();
                    assert!(values.windows(2).all(|window| window[0] == window[1]));
                }
            }
        }
    }

    #[test]
    fn schedule_shapes_are_recorded_and_finite() {
        for shape in [
            MultihartScheduleShape::Synchronized,
            MultihartScheduleShape::AscendingSkew,
            MultihartScheduleShape::DescendingSkew,
            MultihartScheduleShape::AlternatingEdges,
            MultihartScheduleShape::BurstByHart,
            MultihartScheduleShape::Wavefront,
            MultihartScheduleShape::Convoy,
            MultihartScheduleShape::BarrierSkew,
            MultihartScheduleShape::ClusterFirst,
            MultihartScheduleShape::SeededJitter,
            MultihartScheduleShape::RoundRobin,
            MultihartScheduleShape::PairwisePingPong,
            MultihartScheduleShape::ProducerFirst,
            MultihartScheduleShape::ConsumerFirst,
            MultihartScheduleShape::LateJoin,
            MultihartScheduleShape::EarlyExit,
            MultihartScheduleShape::OwnerRotation,
            MultihartScheduleShape::BoundedShuffle,
            MultihartScheduleShape::EpochStagger,
            MultihartScheduleShape::FanOutFanIn,
            MultihartScheduleShape::RelayWave,
        ] {
            let config = MultihartSchedulePerturbationConfig {
                pre_target_delay_counts: vec![0, 1, 2, 4, 8],
                between_target_delay_counts: vec![0, 1, 2, 4, 8],
                post_target_delay_counts: vec![0, 1, 2, 4, 8],
                launch_orders: vec![MultihartLaunchOrder::HartIdAscending],
                backoff_strategies: vec![MultihartBackoffStrategy::SeededTable],
                epoch_counts: vec![2],
                shapes: vec![shape],
                completion_owner_harts: Vec::new(),
                max_total_delay_instructions_per_hart: 64,
            };
            let mut rng = StdRng::seed_from_u64(0x5348_4150_4500_0000 | shape as u64);
            let plan = realize_multihart_schedule(4, &config, &mut rng)
                .expect("finite schedule shape should realize");
            assert_eq!(plan.shape, shape);
            for hart in 0..4 {
                let total: u64 = plan
                    .points
                    .iter()
                    .filter(|point| point.hart_id == hart)
                    .map(|point| u64::from(point.delay_count))
                    .sum();
                assert!(total <= 64, "hart {hart} exceeded finite schedule budget");
            }
        }
    }

    #[test]
    fn extended_schedule_domain_is_opt_in_and_replayable() {
        let extended = MultihartSchedulePerturbationConfig::extended_shapes();
        assert!(extended.contains(&MultihartScheduleShape::BoundedShuffle));
        assert!(extended.contains(&MultihartScheduleShape::FanOutFanIn));
        assert!(
            !MultihartSchedulePerturbationConfig::default()
                .shapes
                .contains(&MultihartScheduleShape::BoundedShuffle)
        );
        for shape in [
            MultihartScheduleShape::BoundedShuffle,
            MultihartScheduleShape::EpochStagger,
            MultihartScheduleShape::FanOutFanIn,
            MultihartScheduleShape::RelayWave,
        ] {
            let mut first = StdRng::seed_from_u64(0xfeed_0000);
            let mut second = StdRng::seed_from_u64(0xfeed_0000);
            let mut config = MultihartSchedulePerturbationConfig::default();
            config.shapes = vec![shape];
            let left = realize_multihart_schedule(4, &config, &mut first).unwrap();
            let right = realize_multihart_schedule(4, &config, &mut second).unwrap();
            assert_eq!(left, right, "{shape:?} must be replayable");
            assert!(
                left.points
                    .iter()
                    .all(|point| point.delay_count <= config.max_total_delay_instructions_per_hart)
            );
        }
    }

    #[test]
    fn schedule_completion_owner_domain_is_exact_and_bounded() {
        let mut config = MultihartSchedulePerturbationConfig::default();
        config.completion_owner_harts = vec![2, 3];
        config.backoff_strategies = vec![MultihartBackoffStrategy::None];
        config.shapes = vec![MultihartScheduleShape::Synchronized];
        for seed in 0..32 {
            let mut rng = StdRng::seed_from_u64(seed);
            let plan = realize_multihart_schedule(4, &config, &mut rng)
                .expect("configured owner domain should realize");
            assert!(matches!(plan.completion_owner_hart, 2 | 3));
        }
        config.completion_owner_harts = vec![4];
        let mut rng = StdRng::seed_from_u64(0);
        let error = realize_multihart_schedule(4, &config, &mut rng)
            .expect_err("owner outside the requested hart count must be rejected");
        assert!(error.to_string().contains("completion_owner_harts"));
    }

    #[test]
    fn litmus_plan_is_typed_versioned_and_has_expected_hart_shape() {
        for family in MultihartLitmusFamily::ALL {
            let plan = build_multihart_litmus_plan(family).expect("typed litmus plan");
            assert_eq!(plan.model_version, "rvwmo-litmus-schema-v13");
            assert_eq!(plan.hart_count, family.hart_count());
            assert!(!plan.exact_requested_extension_set.is_empty());
            assert_eq!(plan.harts.len(), family.hart_count());
            plan.validate_typed_targets().expect("valid typed targets");
            let lifecycle = plan.lifecycle.as_ref().expect("typed lifecycle contract");
            lifecycle.validate().expect("litmus lifecycle is finite");
            assert_eq!(lifecycle.hart_count as usize, family.hart_count());
            assert!(
                lifecycle
                    .wait_edges
                    .iter()
                    .all(|edge| edge.waiter_hart_id != edge.awaited_hart_id)
            );
            assert!(plan.harts.iter().all(|hart| !hart.targets.is_empty()));
            if family == MultihartLitmusFamily::LrScReservationAlias {
                assert_eq!(
                    plan.address_topology,
                    Some(MultihartAddressTopology::SameCacheLine)
                );
            } else {
                assert_eq!(plan.address_topology, None);
            }
            assert!(!plan.expected_outcome_classes.is_empty());
            for hart in &plan.harts {
                for target in &hart.targets {
                    let opcode = target.instruction.to_string();
                    let decoded =
                        RiscvInstruction::decode_asm_with_context(&opcode, IsaDecodeContext::RV64)
                            .expect("canonical litmus opcode must decode");
                    assert_eq!(decoded, target.instruction);
                }
            }
            match family {
                MultihartLitmusFamily::Dependency => {
                    assert_eq!(plan.dependency_edges.len(), 2);
                    assert!(plan.dependency_edges.iter().all(|edge| {
                        edge.kind == riscv_instruction_types::MultihartDependencyKind::Data
                            && edge.producer_hart_id == edge.consumer_hart_id
                            && edge.producer_slot < edge.consumer_slot
                    }));
                }
                MultihartLitmusFamily::AddressDependency => {
                    assert_eq!(plan.dependency_edges.len(), 4);
                    assert!(plan.dependency_edges.iter().any(|edge| {
                        edge.kind == riscv_instruction_types::MultihartDependencyKind::Address
                    }));
                }
                MultihartLitmusFamily::ControlDependency => {
                    assert_eq!(plan.dependency_edges.len(), 2);
                    assert!(plan.dependency_edges.iter().all(|edge| {
                        edge.kind == riscv_instruction_types::MultihartDependencyKind::Control
                    }));
                }
                _ => assert!(plan.dependency_edges.is_empty()),
            }
        }
    }

    #[test]
    fn litmus_family_shapes_are_not_silent_aliases() {
        let mp = build_multihart_litmus_plan(MultihartLitmusFamily::Mp).unwrap();
        let sb = build_multihart_litmus_plan(MultihartLitmusFamily::Sb).unwrap();
        let dekker = build_multihart_litmus_plan(MultihartLitmusFamily::Dekker).unwrap();
        assert_ne!(mp.harts, sb.harts);
        assert_ne!(sb.harts, dekker.harts);
        assert_eq!(
            build_multihart_litmus_plan(MultihartLitmusFamily::Wrc)
                .unwrap()
                .hart_count,
            3
        );
        assert_eq!(
            build_multihart_litmus_plan(MultihartLitmusFamily::Rwc)
                .unwrap()
                .hart_count,
            3
        );
        let cas = build_multihart_litmus_plan(MultihartLitmusFamily::CasContention).unwrap();
        assert!(cas.harts.iter().all(|hart| {
            hart.targets
                .iter()
                .any(|target| target.instruction.to_string().contains("(x14)"))
        }));
        assert!(
            cas.expected_outcome_classes
                .iter()
                .any(|outcome| outcome == "single-cas-winner")
        );
    }

    #[test]
    fn finite_nway_litmus_families_cover_ring_fanin_fanout_and_barrier_shapes() {
        for family in [
            MultihartLitmusFamily::TokenRing,
            MultihartLitmusFamily::FanIn,
            MultihartLitmusFamily::FanOut,
            MultihartLitmusFamily::BoundedBarrier,
        ] {
            let plan = build_multihart_litmus_plan(family).expect("finite n-way family");
            assert_eq!(plan.hart_count, 4);
            assert_eq!(plan.harts.len(), 4);
            assert!(plan.harts.iter().all(|hart| !hart.targets.is_empty()));
            assert_eq!(plan.exact_requested_extension_set, ["I", "Zicsr"]);
        }
    }

    #[test]
    fn new_forwarding_and_min_max_families_preserve_distinct_typed_targets() {
        let forwarding = build_multihart_litmus_plan(MultihartLitmusFamily::StoreForwarding)
            .expect("store-forwarding plan");
        assert_eq!(forwarding.hart_count, 2);
        assert_eq!(forwarding.exact_requested_extension_set, ["I", "Zicsr"]);
        assert!(
            forwarding.harts[0]
                .targets
                .iter()
                .any(|target| target.instruction.to_string().starts_with("lw "))
        );
        assert!(
            forwarding.harts[0]
                .targets
                .iter()
                .any(|target| target.instruction.to_string().starts_with("sw "))
        );

        let min_max = build_multihart_litmus_plan(MultihartLitmusFamily::AmoMinMaxContention)
            .expect("min/max AMO plan");
        assert_eq!(min_max.hart_count, 4);
        assert_eq!(
            min_max.exact_requested_extension_set,
            ["I", "Zaamo", "Zicsr"]
        );
        let opcodes = min_max
            .harts
            .iter()
            .flat_map(|hart| hart.targets.iter())
            .map(|target| target.instruction.to_string())
            .filter(|opcode| opcode.starts_with("amo"))
            .collect::<BTreeSet<_>>();
        assert_eq!(opcodes.len(), 4);
        assert!(opcodes.iter().any(|opcode| opcode.contains("amomin")));
        assert!(opcodes.iter().any(|opcode| opcode.contains("amomax")));

        let alias = build_multihart_litmus_plan(MultihartLitmusFamily::LrScReservationAlias)
            .expect("reservation-alias plan");
        assert_eq!(alias.hart_count, 3);
        assert_eq!(
            alias.exact_requested_extension_set,
            ["I", "Zaamo", "Zalrsc", "Zicsr"]
        );
        assert_eq!(
            alias.address_topology,
            Some(MultihartAddressTopology::SameCacheLine)
        );
        assert!(
            alias.harts[0]
                .targets
                .iter()
                .any(|target| target.instruction.to_string().starts_with("lr.w"))
        );
        assert!(
            alias.harts[2]
                .targets
                .iter()
                .any(|target| target.instruction.to_string().starts_with("amoadd"))
        );

        let both_fail = build_multihart_litmus_plan(MultihartLitmusFamily::CasBothFail)
            .expect("CAS-both-fail plan");
        assert_eq!(both_fail.hart_count, 2);
        assert_eq!(
            both_fail.exact_requested_extension_set,
            ["I", "Zaamo", "Zacas", "Zicsr"]
        );
        assert!(
            both_fail
                .harts
                .iter()
                .flat_map(|hart| hart.targets.iter())
                .all(|target| target.instruction.to_string().starts_with("amocas.w"))
        );
        let relation = build_multihart_litmus_plan(MultihartLitmusFamily::RfiFrRsw)
            .expect("Rfi/Fr/Rsw relation plan");
        assert_eq!(relation.hart_count, 3);
        assert_eq!(
            relation.exact_requested_extension_set,
            ["I", "Zalrsc", "Zicsr"]
        );
        assert!(
            relation.harts[0]
                .targets
                .iter()
                .any(|target| target.instruction.to_string().starts_with("sw "))
        );
        assert!(
            relation.harts[1]
                .targets
                .iter()
                .any(|target| target.instruction.to_string().starts_with("lw "))
        );
        assert!(
            relation.harts[2]
                .targets
                .iter()
                .any(|target| target.instruction.to_string().starts_with("lr.w"))
        );
    }

    #[test]
    fn stateful_property_plans_preserve_family_targets_and_contracts() {
        for family in MultihartPropertyFamily::ALL {
            let plan = build_multihart_property_plan(family, XLen::X64)
                .expect("typed stateful property plan");
            assert_eq!(plan.hart_count, 2);
            assert_eq!(plan.harts.len(), 2);
            assert_eq!(plan.family, family);
            assert!(!plan.exact_requested_extension_set.is_empty());
            assert!(!plan.platform_contract.is_empty());
            assert!(!plan.expected_exception_policy.is_empty());
            assert!(plan.harts.iter().all(|hart| !hart.targets.is_empty()));
            plan.validate_typed_targets().expect("valid typed targets");
        }
        assert!(
            build_multihart_property_plan(MultihartPropertyFamily::ShadowStack, XLen::X32).is_err()
        );
        let width_ordering =
            build_multihart_property_plan(MultihartPropertyFamily::AtomicWidthOrdering, XLen::X64)
                .expect("RV64 AMO width/order matrix");
        assert_eq!(
            width_ordering.exact_requested_extension_set,
            ["I", "Zaamo", "Zicsr"]
        );
        assert!(
            width_ordering.harts[0]
                .targets
                .iter()
                .any(|target| target.instruction.to_string().starts_with("amoadd.d.aq"))
        );
        assert!(
            build_multihart_property_plan(MultihartPropertyFamily::AtomicWidthOrdering, XLen::X32)
                .is_err()
        );
    }

    #[test]
    fn exhaustive_fence_matrix_preserves_every_nonzero_pred_succ_pair() {
        let variants =
            build_multihart_litmus_variants(MultihartLitmusFamily::FenceDomainMatrix, XLen::X64)
                .expect("complete typed fence matrix");
        assert_eq!(variants.len(), 15 * 15);
        let mut masks = BTreeSet::new();
        for variant in variants {
            assert_eq!(variant.hart_count, 4);
            assert!(variant.variant_key.starts_with("fence-"));
            for hart in variant.harts {
                let fence = hart
                    .targets
                    .iter()
                    .map(|target| target.instruction.to_string())
                    .find(|opcode| opcode.starts_with("fence "))
                    .expect("each hart retains the fence target");
                masks.insert(fence);
            }
        }
        assert_eq!(masks.len(), 15 * 15);
        assert!(masks.contains("fence w, w"));
        assert!(masks.contains("fence iorw, iorw"));
    }

    #[test]
    fn exhaustive_amo_matrix_preserves_opcode_width_and_ordering_domains() {
        let rv32 =
            build_multihart_litmus_variants(MultihartLitmusFamily::AmoOrderingMatrix, XLen::X32)
                .expect("RV32 AMO matrix");
        let rv64 =
            build_multihart_litmus_variants(MultihartLitmusFamily::AmoOrderingMatrix, XLen::X64)
                .expect("RV64 AMO matrix");
        assert_eq!(rv32.len(), 9 * 3 * 4);
        assert_eq!(rv64.len(), 9 * 4 * 4);
        for (xlen, variants) in [(XLen::X32, rv32), (XLen::X64, rv64)] {
            let mut op_width_ordering = BTreeSet::new();
            for variant in variants {
                let opcode = variant
                    .harts
                    .iter()
                    .flat_map(|hart| hart.targets.iter())
                    .map(|target| target.instruction.to_string())
                    .find(|opcode| opcode.starts_with("amo"))
                    .expect("each AMO variant has a typed target");
                assert!(opcode.contains("(x14)"));
                if xlen == XLen::X32 {
                    assert!(!opcode.contains(".d "));
                }
                op_width_ordering.insert(opcode);
            }
            assert_eq!(
                op_width_ordering.len(),
                if xlen == XLen::X32 {
                    9 * 3 * 4
                } else {
                    9 * 4 * 4
                }
            );
        }
    }

    #[test]
    fn stateful_amo_width_ordering_variants_cover_operation_and_order_pairs() {
        let variants = build_multihart_property_variants(
            MultihartPropertyFamily::AtomicWidthOrdering,
            XLen::X64,
        )
        .expect("stateful AMO width/order matrix");
        assert_eq!(variants.len(), 9 * 4 * 4);
        let mut keys = BTreeSet::new();
        for variant in variants {
            assert!(keys.insert(variant.variant_key.clone()));
            assert_eq!(variant.harts.len(), 2);
            assert_eq!(variant.harts[0].targets.len(), 2);
            assert_eq!(variant.harts[1].targets.len(), 2);
            assert!(
                variant
                    .harts
                    .iter()
                    .flat_map(|hart| hart.targets.iter())
                    .all(|target| {
                        let opcode = target.instruction.to_string();
                        opcode.starts_with("amo") && opcode.contains("(x14)")
                    })
            );
            assert!(
                variant
                    .harts
                    .iter()
                    .flat_map(|hart| hart.targets.iter())
                    .any(|target| target.instruction.to_string().contains(".w"))
            );
            assert!(
                variant
                    .harts
                    .iter()
                    .flat_map(|hart| hart.targets.iter())
                    .any(|target| target.instruction.to_string().contains(".d"))
            );
        }
        assert_eq!(keys.len(), 9 * 4 * 4);
    }

    #[test]
    fn generated_program_persists_a_finite_replayable_schedule() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.schedule_perturbation = MultihartSchedulePerturbationConfig {
            pre_target_delay_counts: vec![0, 2],
            between_target_delay_counts: vec![0, 3],
            post_target_delay_counts: vec![0, 1],
            launch_orders: vec![MultihartLaunchOrder::SeededPermutation],
            backoff_strategies: vec![MultihartBackoffStrategy::Fixed],
            epoch_counts: vec![2],
            shapes: vec![MultihartScheduleShape::SeededJitter],
            completion_owner_harts: Vec::new(),
            max_total_delay_instructions_per_hart: 32,
        };
        let harts = vec![
            vec![memory_sequence("lw x5, 0(x6)", 0x8000)],
            vec![memory_sequence("sw x5, 0(x6)", 0x8000)],
            vec![memory_sequence("lw x5, 0(x6)", 0x8000)],
        ];
        let mut rng = StdRng::seed_from_u64(0x5343_4845_4455_4c45);
        let program =
            build_multihart_instruction_program_with_rng(harts, &random, &multihart, &mut rng)
                .expect("three-hart schedule");
        assert_eq!(program.plan.hart_count, 3);
        assert_eq!(program.plan.schedule.epoch_count, 2);
        assert_eq!(
            program.plan.schedule.launch_order,
            MultihartLaunchOrder::SeededPermutation
        );
        assert!(!program.plan.schedule.points.is_empty());
        program
            .plan
            .validate_execution_contracts()
            .expect("schedule is finite and replayable");
        for hart in 0..3 {
            let total: u64 = program
                .plan
                .schedule
                .points
                .iter()
                .filter(|point| point.hart_id == hart)
                .map(|point| u64::from(point.delay_count))
                .sum();
            assert!(total <= 32);
        }
    }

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

    fn vector_memory_sequence(asm: &str, base: u64) -> InstructionSequence<RiscvInstruction> {
        let mut sequence = memory_sequence(asm, base);
        sequence.pre_instructions.insert(
            0,
            RiscvInstruction::decode_asm_with_context(
                "vsetivli x0, 4, e8, m1, tu, mu",
                IsaDecodeContext::RV64,
            )
            .expect("decode typed vector context"),
        );
        sequence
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
            shared_address_ratio: if topologies.iter().all(|topology| topology.shares_bytes()) {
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

    fn hotspot_config(
        scenario: MultihartHotspotScenario,
        participant_hart_count: u32,
    ) -> (RandomConfig, MultihartSequenceConfig) {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.hotspot_config = Some(MultihartHotspotConfig {
            group_count: 1,
            participant_hart_count_range: (participant_hart_count, participant_hart_count),
            scenarios: vec![scenario],
            topologies: vec![MultihartHotspotTopology::SameAddress],
            rendezvous_ratio: 1.0,
            target_epoch_count_range: (1, 1),
        });
        (random, multihart)
    }

    fn four_hart_memory_program(
        instructions: [&str; 4],
    ) -> Vec<Vec<InstructionSequence<RiscvInstruction>>> {
        instructions
            .into_iter()
            .enumerate()
            .map(|(hart_id, instruction)| {
                vec![memory_sequence(
                    instruction,
                    0x8080 + (hart_id as u64 * 0x100),
                )]
            })
            .collect()
    }

    #[test]
    fn same_address_false_sharing_and_disjoint_topologies_are_real_addresses() {
        for topology in MultihartAddressTopology::ALL {
            let (random, multihart) = config(vec![topology]);
            let program = build_multihart_instruction_program_with_rng(
                vec![
                    vec![memory_sequence("sw x8, 0(x5)", 0x8080)],
                    vec![memory_sequence("lw x9, 0(x6)", 0x8880)],
                ],
                &random,
                &multihart,
                &mut StdRng::seed_from_u64(1),
            )
            .expect("topology must be generated");
            let lifecycle = program
                .plan
                .lifecycle
                .as_ref()
                .expect("generated programs carry a finite lifecycle");
            lifecycle.validate().expect("lifecycle metadata validates");
            assert_eq!(lifecycle.hart_count, 2);
            assert_eq!(lifecycle.harts.len(), 2);
            assert!(program.plan.memory_objects.is_empty());
            assert_eq!(program.plan.coupled_slots.len(), 1);
            assert_eq!(program.harts[0][0].instruction.to_string(), "sw x8, 0(x5)");
            assert_eq!(program.harts[1][0].instruction.to_string(), "lw x9, 0(x6)");
            assert!(!program.plan.coupled_slots[0].register_numbers_correlated);
            assert_eq!(
                program.plan.coupled_slots[0].memory_scenario,
                Some(MultihartMemoryInteractionScenario::PlainLoadStore)
            );
            assert_eq!(
                program.plan.shared_sequence_indices(0),
                &BTreeSet::from([0])
            );
            assert_eq!(
                program.plan.shared_sequence_indices(1),
                &BTreeSet::from([0])
            );
            let left = first_effective_address(&program.harts[0][0]).unwrap().0;
            let right = first_effective_address(&program.harts[1][0]).unwrap().0;
            match topology {
                MultihartAddressTopology::SameAddress => assert_eq!(left, right),
                MultihartAddressTopology::PartialOverlap => {
                    assert_ne!(left, right);
                    let left_end = left + 3;
                    let right_end = right + 3;
                    assert!(left <= right_end && right <= left_end);
                }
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
    fn partial_overlap_couples_mixed_width_byte_footprints_without_changing_targets() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::PartialOverlap]);
        multihart.memory_interaction_scenarios =
            vec![MultihartMemoryInteractionScenario::PlainStoreStore];
        let program = build_multihart_instruction_program_with_rng_and_constraints(
            vec![
                vec![memory_sequence("sd x8, 0(x5)", 0x8080)],
                vec![memory_sequence("sw x9, 0(x6)", 0x8880)],
            ],
            &random,
            &multihart,
            InstructionStreamGenerationConstraints {
                required_memory_alignment_bytes: Some(4),
            },
            &mut StdRng::seed_from_u64(0x5041_5254_4941_4c),
        )
        .expect("mixed-width partial overlap");

        let (left, left_width, _) = first_effective_address(&program.harts[0][0]).unwrap();
        let (right, right_width, _) = first_effective_address(&program.harts[1][0]).unwrap();
        assert_eq!((left, left_width), (0x8080, 8));
        assert_eq!((right, right_width), (0x8084, 4));
        assert_ne!(left, right);
        assert!(left <= right + u64::from(right_width) - 1);
        assert!(right <= left + u64::from(left_width) - 1);
        assert_eq!(program.harts[0][0].instruction.to_string(), "sd x8, 0(x5)");
        assert_eq!(program.harts[1][0].instruction.to_string(), "sw x9, 0(x6)");
        assert_eq!(program.plan.realized_shared_memory_count, 1);
        assert_eq!(program.plan.realized_partial_overlap_count, 1);
        assert_eq!(
            program.plan.coupled_slots[0].memory_scenario,
            Some(MultihartMemoryInteractionScenario::PlainStoreStore)
        );
    }

    #[test]
    fn n_hart_hotspot_scenarios_use_one_distinct_original_target_per_hart() {
        let cases = [
            (
                MultihartHotspotScenario::ManyPlainWriters,
                [
                    "sw x8, 0(x5)",
                    "sw x9, 0(x5)",
                    "sw x10, 0(x5)",
                    "sw x11, 0(x5)",
                ],
            ),
            (
                MultihartHotspotScenario::MixedWidthPlainWriters,
                [
                    "sd x8, 0(x5)",
                    "sw x9, 0(x5)",
                    "sh x10, 0(x5)",
                    "sb x11, 0(x5)",
                ],
            ),
            (
                MultihartHotspotScenario::ManyAtomicWriters,
                [
                    "amoadd.w x8, x9, (x5)",
                    "amoswap.w x10, x11, (x5)",
                    "amocas.w x12, x13, (x5)",
                    "amoxor.w x14, x15, (x5)",
                ],
            ),
            (
                MultihartHotspotScenario::ManyCasWriters,
                [
                    "amocas.w x8, x9, (x5)",
                    "amocas.w x10, x11, (x5)",
                    "amocas.w x12, x13, (x5)",
                    "amocas.w x14, x15, (x5)",
                ],
            ),
            (
                MultihartHotspotScenario::MixedAtomicAndCasWriters,
                [
                    "amoadd.w x8, x9, (x5)",
                    "amocas.w x10, x11, (x5)",
                    "amoxor.w x12, x13, (x5)",
                    "amocas.w x14, x15, (x5)",
                ],
            ),
            (
                MultihartHotspotScenario::AmoOperationMix,
                [
                    "amoadd.w x8, x9, (x5)",
                    "amoswap.w x10, x11, (x5)",
                    "amoxor.w x12, x13, (x5)",
                    "amoand.w x14, x15, (x5)",
                ],
            ),
            (
                MultihartHotspotScenario::CasOutcomePressure,
                [
                    "amocas.w x8, x9, (x5)",
                    "amocas.d x10, x12, (x5)",
                    "amocas.w.aq x13, x14, (x5)",
                    "amocas.d.rl x15, x16, (x5)",
                ],
            ),
            (
                MultihartHotspotScenario::MixedAtomicAndPlainWriters,
                [
                    "sw x8, 0(x5)",
                    "sb x9, 0(x5)",
                    "amoadd.w x10, x11, (x5)",
                    "amocas.w x12, x13, (x5)",
                ],
            ),
            (
                MultihartHotspotScenario::MixedWidthAtomicAndPlainWriters,
                [
                    "sd x8, 0(x5)",
                    "sb x9, 0(x5)",
                    "amoadd.d x10, x11, (x5)",
                    "amoadd.h x12, x13, (x5)",
                ],
            ),
            (
                MultihartHotspotScenario::OnePublisherManyReaders,
                [
                    "sw x8, 0(x5)",
                    "lw x9, 0(x5)",
                    "lb x10, 0(x5)",
                    "lhu x11, 0(x5)",
                ],
            ),
            (
                MultihartHotspotScenario::ManyPlainReaders,
                [
                    "lw x8, 0(x5)",
                    "lb x9, 0(x5)",
                    "lhu x10, 0(x5)",
                    "ld x11, 0(x5)",
                ],
            ),
            (
                MultihartHotspotScenario::MixedWidthPlainReaders,
                [
                    "ld x8, 0(x5)",
                    "lh x9, 0(x5)",
                    "lb x10, 0(x5)",
                    "lw x11, 0(x5)",
                ],
            ),
            (
                MultihartHotspotScenario::ReleaseSequence,
                [
                    "sw x8, 0(x5)",
                    "amoadd.w x9, x10, (x5)",
                    "lw x11, 0(x5)",
                    "lb x12, 0(x5)",
                ],
            ),
            (
                MultihartHotspotScenario::ReleaseSequenceRelay,
                [
                    "sw x8, 0(x5)",
                    "amoadd.w x9, x10, (x5)",
                    "amoswap.w x11, x12, (x5)",
                    "lw x13, 0(x5)",
                ],
            ),
        ];

        for (case_index, (scenario, instructions)) in cases.into_iter().enumerate() {
            let (random, multihart) = hotspot_config(scenario, 4);
            let requested_opcodes = instructions
                .iter()
                .map(|instruction| instruction.split_whitespace().next().unwrap())
                .collect::<HashSet<_>>();
            let program = build_multihart_instruction_program_with_rng(
                four_hart_memory_program(instructions),
                &random,
                &multihart,
                &mut StdRng::seed_from_u64(0x484f_5453_504f_5400 | case_index as u64),
            )
            .unwrap_or_else(|error| panic!("{scenario:?}: {error}"));

            assert_eq!(program.plan.target_interaction_count, 0);
            assert_eq!(program.plan.target_hotspot_group_count, 1);
            assert!(program.plan.coupled_slots.is_empty());
            assert_eq!(program.plan.hotspot_groups.len(), 1);
            let group = &program.plan.hotspot_groups[0];
            assert_eq!(group.scenario, scenario);
            assert_eq!(group.topology, MultihartHotspotTopology::SameAddress);
            assert_eq!(program.plan.realized_hotspot_scenario_counts[&scenario], 1);
            assert_eq!(
                program.plan.realized_hotspot_topology_counts
                    [&MultihartHotspotTopology::SameAddress],
                1
            );
            assert_eq!(group.members.len(), 4);
            assert_eq!(
                group
                    .members
                    .iter()
                    .map(|member| member.hart_id)
                    .collect::<HashSet<_>>(),
                HashSet::from([0, 1, 2, 3])
            );
            assert_eq!(
                group
                    .members
                    .iter()
                    .map(|member| member.original_typed_opcode.as_str())
                    .collect::<HashSet<_>>(),
                requested_opcodes
            );
            for member in &group.members {
                let sequence = &program.harts[member.hart_id as usize][member.slot];
                assert_eq!(member.effective_address, group.effective_address);
                let (effective_address, access_width_bytes, _) =
                    first_effective_address(sequence).unwrap();
                assert_eq!(effective_address, group.effective_address);
                assert_eq!(member.access_width_bytes, access_width_bytes);
                assert!(
                    program
                        .plan
                        .shared_sequence_indices(member.hart_id as usize)
                        .contains(&member.slot)
                );
                assert!(
                    program
                        .plan
                        .protected_sequence_indices(member.hart_id as usize)
                        .contains(&member.slot)
                );
            }
            match scenario {
                MultihartHotspotScenario::MixedWidthPlainWriters => assert_eq!(
                    group
                        .members
                        .iter()
                        .map(|member| member.access_width_bytes)
                        .collect::<BTreeSet<_>>(),
                    BTreeSet::from([1, 2, 4, 8])
                ),
                MultihartHotspotScenario::MixedWidthAtomicAndPlainWriters => assert_eq!(
                    group
                        .members
                        .iter()
                        .map(|member| member.access_width_bytes)
                        .collect::<BTreeSet<_>>(),
                    BTreeSet::from([1, 2, 8])
                ),
                MultihartHotspotScenario::ManyCasWriters => {
                    assert!(group.members.iter().all(|member| {
                        member.memory_class == MultihartMemoryAccessClass::CompareAndSwap
                    }))
                }
                MultihartHotspotScenario::MixedAtomicAndCasWriters => {
                    assert!(group.members.iter().any(|member| {
                        member.memory_class == MultihartMemoryAccessClass::AtomicRmw
                    }));
                    assert!(group.members.iter().any(|member| {
                        member.memory_class == MultihartMemoryAccessClass::CompareAndSwap
                    }));
                    assert!(group.members.iter().all(|member| {
                        matches!(
                            member.memory_class,
                            MultihartMemoryAccessClass::AtomicRmw
                                | MultihartMemoryAccessClass::CompareAndSwap
                        )
                    }));
                }
                MultihartHotspotScenario::AmoOperationMix => {
                    assert!(group.members.iter().all(|member| {
                        member.memory_class == MultihartMemoryAccessClass::AtomicRmw
                    }));
                    assert!(
                        group
                            .members
                            .iter()
                            .map(|member| member.original_typed_opcode.as_str())
                            .collect::<BTreeSet<_>>()
                            .len()
                            >= 2
                    );
                }
                MultihartHotspotScenario::CasOutcomePressure => {
                    assert!(group.members.iter().all(|member| {
                        member.memory_class == MultihartMemoryAccessClass::CompareAndSwap
                    }));
                    assert!(
                        group
                            .members
                            .iter()
                            .map(|member| member.original_typed_opcode.as_str())
                            .collect::<BTreeSet<_>>()
                            .len()
                            >= 2
                    );
                }
                MultihartHotspotScenario::ReleaseSequence => {
                    assert_eq!(
                        group
                            .members
                            .iter()
                            .filter(|member| {
                                matches!(
                                    member.memory_class,
                                    MultihartMemoryAccessClass::PlainStore
                                        | MultihartMemoryAccessClass::ReleaseStore
                                )
                            })
                            .count(),
                        1
                    );
                    assert_eq!(
                        group
                            .members
                            .iter()
                            .filter(|member| {
                                matches!(
                                    member.memory_class,
                                    MultihartMemoryAccessClass::AtomicRmw
                                        | MultihartMemoryAccessClass::CompareAndSwap
                                )
                            })
                            .count(),
                        1
                    );
                    assert_eq!(
                        group
                            .members
                            .iter()
                            .filter(|member| {
                                matches!(
                                    member.memory_class,
                                    MultihartMemoryAccessClass::PlainLoad
                                        | MultihartMemoryAccessClass::AcquireLoad
                                )
                            })
                            .count(),
                        2
                    );
                }
                MultihartHotspotScenario::ReleaseSequenceRelay => {
                    assert_eq!(
                        group
                            .members
                            .iter()
                            .filter(|member| {
                                matches!(
                                    member.memory_class,
                                    MultihartMemoryAccessClass::PlainStore
                                        | MultihartMemoryAccessClass::ReleaseStore
                                )
                            })
                            .count(),
                        1
                    );
                    assert!(
                        group
                            .members
                            .iter()
                            .filter(|member| {
                                matches!(
                                    member.memory_class,
                                    MultihartMemoryAccessClass::AtomicRmw
                                        | MultihartMemoryAccessClass::CompareAndSwap
                                )
                            })
                            .count()
                            >= 2
                    );
                    assert_eq!(
                        group
                            .members
                            .iter()
                            .filter(|member| {
                                matches!(
                                    member.memory_class,
                                    MultihartMemoryAccessClass::PlainLoad
                                        | MultihartMemoryAccessClass::AcquireLoad
                                )
                            })
                            .count(),
                        1
                    );
                }
                _ => {}
            }
        }
    }

    #[test]
    fn n_hart_hotspot_partial_overlap_and_different_cache_lines_are_realized() {
        let cases = [
            (
                MultihartHotspotTopology::PartialOverlap,
                MultihartHotspotScenario::MixedWidthPlainWriters,
                [
                    "sd x8, 0(x5)",
                    "sw x9, 0(x6)",
                    "sh x10, 0(x5)",
                    "sb x11, 0(x6)",
                ],
            ),
            (
                MultihartHotspotTopology::DifferentCacheLine,
                MultihartHotspotScenario::ManyPlainWriters,
                [
                    "sw x8, 0(x5)",
                    "sw x9, 0(x6)",
                    "sw x10, 0(x5)",
                    "sw x11, 0(x6)",
                ],
            ),
        ];
        for (case_index, (topology, scenario, instructions)) in cases.into_iter().enumerate() {
            let (random, mut config) = hotspot_config(scenario, 4);
            config
                .hotspot_config
                .as_mut()
                .expect("hotspot config")
                .topologies = vec![topology];
            let program = build_multihart_instruction_program_with_rng(
                four_hart_memory_program(instructions),
                &random,
                &config,
                &mut StdRng::seed_from_u64(0x4e_5741_5953_504f_00 | case_index as u64),
            )
            .unwrap_or_else(|error| panic!("{scenario:?}/{topology:?}: {error}"));
            let group = &program.plan.hotspot_groups[0];
            assert_eq!(group.topology, topology);
            assert_eq!(group.members.len(), 4);
            let footprints = group
                .members
                .iter()
                .map(|member| {
                    let sequence = &program.harts[member.hart_id as usize][member.slot];
                    let (start, width, _) = first_effective_address(sequence).unwrap();
                    (start, start + u64::from(width) - 1)
                })
                .collect::<Vec<_>>();
            match topology {
                MultihartHotspotTopology::PartialOverlap => {
                    let anchor = group.effective_address;
                    let anchor = footprints
                        .iter()
                        .find(|(start, _)| *start == anchor)
                        .copied()
                        .expect("anchor footprint");
                    assert!(footprints.iter().all(|(start, end)| {
                        *start != anchor.0 && *start <= anchor.1 && anchor.0 <= *end
                            || *start == anchor.0
                    }));
                    assert!(footprints.iter().any(|(start, _)| *start != anchor.0));
                }
                MultihartHotspotTopology::DifferentCacheLine => {
                    let blocks = footprints
                        .iter()
                        .map(|(start, _)| *start & !63)
                        .collect::<BTreeSet<_>>();
                    assert_eq!(blocks.len(), 4);
                }
                _ => unreachable!(),
            }
            assert!(program.plan.validate_execution_contracts().is_ok());
        }
    }

    #[test]
    fn execution_contract_validation_rejects_tampered_hotspot_roles_and_slots() {
        let (random, multihart) =
            hotspot_config(MultihartHotspotScenario::OnePublisherManyReaders, 4);
        let program = build_multihart_instruction_program_with_rng(
            four_hart_memory_program([
                "sw x8, 0(x5)",
                "lw x9, 0(x5)",
                "lb x10, 0(x5)",
                "lhu x11, 0(x5)",
            ]),
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x5441_4d50_4552_0001),
        )
        .expect("publisher/reader hotspot");

        let mut duplicate_slot = program.plan.clone();
        duplicate_slot.hotspot_groups[0].members[1].hart_id =
            duplicate_slot.hotspot_groups[0].members[0].hart_id;
        duplicate_slot.hotspot_groups[0].members[1].slot =
            duplicate_slot.hotspot_groups[0].members[0].slot;
        let error = duplicate_slot
            .validate_execution_contracts()
            .expect_err("duplicate hotspot slot must be rejected");
        assert!(error.contains("multiple members") || error.contains("multiple coupled/hotspot"));

        let mut wrong_role = program.plan;
        wrong_role.hotspot_groups[0].members[0].memory_class =
            MultihartMemoryAccessClass::AtomicRmw;
        let error = wrong_role
            .validate_execution_contracts()
            .expect_err("publisher/reader role mutation must be rejected");
        assert!(error.contains("role contract"));
    }

    #[test]
    fn mixed_width_hotspot_rejects_uniform_widths_and_nonoverlapping_topology() {
        let (random, multihart) =
            hotspot_config(MultihartHotspotScenario::MixedWidthPlainWriters, 4);
        let uniform_error = build_multihart_instruction_program_with_rng(
            four_hart_memory_program([
                "sw x8, 0(x5)",
                "sw x9, 0(x5)",
                "sw x10, 0(x5)",
                "sw x11, 0(x5)",
            ]),
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4d49_5845_4457_4944),
        )
        .expect_err("uniform-width writers cannot satisfy a mixed-width hotspot");
        assert!(uniform_error.to_string().contains("cannot realize hotspot"));

        let mut nonoverlapping = multihart;
        nonoverlapping.hotspot_config.as_mut().unwrap().topologies =
            vec![MultihartHotspotTopology::SameCacheLine];
        let topology_error = build_multihart_instruction_program_with_rng(
            four_hart_memory_program([
                "sd x8, 0(x5)",
                "sw x9, 0(x5)",
                "sh x10, 0(x5)",
                "sb x11, 0(x5)",
            ]),
            &random,
            &nonoverlapping,
            &mut StdRng::seed_from_u64(0x4d49_5845_4454_4f50),
        )
        .expect_err("mixed-width overlap cannot silently become false sharing");
        assert!(
            topology_error
                .to_string()
                .contains("cannot realize hotspot")
        );

        let (random, atomic_mixed) =
            hotspot_config(MultihartHotspotScenario::MixedWidthAtomicAndPlainWriters, 4);
        let atomic_uniform_error = build_multihart_instruction_program_with_rng(
            four_hart_memory_program([
                "sw x8, 0(x5)",
                "sw x9, 0(x5)",
                "amoadd.w x10, x11, (x5)",
                "amoxor.w x12, x13, (x5)",
            ]),
            &random,
            &atomic_mixed,
            &mut StdRng::seed_from_u64(0x4d49_5841_544f_4d30),
        )
        .expect_err("uniform-width atomic/plain writers cannot satisfy mixed-width pressure");
        assert!(
            atomic_uniform_error
                .to_string()
                .contains("cannot realize hotspot")
        );

        let mut atomic_nonoverlapping = atomic_mixed;
        atomic_nonoverlapping
            .hotspot_config
            .as_mut()
            .unwrap()
            .topologies = vec![MultihartHotspotTopology::SameCacheLine];
        let atomic_topology_error = build_multihart_instruction_program_with_rng(
            four_hart_memory_program([
                "sd x8, 0(x5)",
                "sb x9, 0(x5)",
                "amoadd.d x10, x11, (x5)",
                "amoadd.h x12, x13, (x5)",
            ]),
            &random,
            &atomic_nonoverlapping,
            &mut StdRng::seed_from_u64(0x4d49_5841_544f_4d31),
        )
        .expect_err("mixed-width atomic/plain overlap cannot become false sharing");
        assert!(
            atomic_topology_error
                .to_string()
                .contains("cannot realize hotspot")
        );
    }

    #[test]
    fn n_hart_false_sharing_uses_distinct_nonoverlapping_addresses_in_one_cache_block() {
        let (random, mut multihart) = hotspot_config(MultihartHotspotScenario::ManyPlainWriters, 4);
        multihart.hotspot_config.as_mut().unwrap().topologies =
            vec![MultihartHotspotTopology::SameCacheLine];
        let program = build_multihart_instruction_program_with_rng(
            four_hart_memory_program([
                "sw x8, 0(x5)",
                "sw x9, 0(x5)",
                "sw x10, 0(x5)",
                "sw x11, 0(x5)",
            ]),
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4641_4c53_4553_4841),
        )
        .expect("four-hart same-cache-line writer group");

        let group = &program.plan.hotspot_groups[0];
        assert_eq!(group.topology, MultihartHotspotTopology::SameCacheLine);
        assert_eq!(group.members.len(), 4);
        assert_eq!(
            program.plan.realized_hotspot_topology_counts[&MultihartHotspotTopology::SameCacheLine],
            1
        );
        let mut footprints = Vec::new();
        for member in &group.members {
            let sequence = &program.harts[member.hart_id as usize][member.slot];
            let (start, width, _) = first_effective_address(sequence).unwrap();
            assert_eq!(member.effective_address, start);
            assert_eq!(start & !63, group.effective_address & !63);
            footprints.push((start, start + u64::from(width) - 1));
        }
        for left in 0..footprints.len() {
            for right in left + 1..footprints.len() {
                assert!(
                    footprints[left].1 < footprints[right].0
                        || footprints[right].1 < footprints[left].0,
                    "false-sharing members must not share bytes: {footprints:?}"
                );
            }
        }

        let mut without_cache_contract = random.clone();
        without_cache_contract
            .memory_access_config
            .cache_block_size_bytes = None;
        let error = build_multihart_instruction_program_with_rng(
            four_hart_memory_program([
                "sw x8, 0(x5)",
                "sw x9, 0(x5)",
                "sw x10, 0(x5)",
                "sw x11, 0(x5)",
            ]),
            &without_cache_contract,
            &multihart,
            &mut StdRng::seed_from_u64(0x4e4f_4341_4348_4544),
        )
        .expect_err("N-way false sharing requires an explicit cache-block contract");
        assert!(error.to_string().contains("SameCacheLine"));
        assert!(
            error
                .to_string()
                .contains("no unconfigured scenario or topology")
        );
    }

    #[test]
    fn cross_hart_cmo_protocol_uses_one_cache_block_and_a_bounded_rendezvous() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.poll_budget_range = (9, 9);
        multihart.cross_hart_cmo_config = Some(CrossHartCmoConfig {
            pair_count: 1,
            scenarios: vec![CrossHartCmoScenario::SameBlockObserver],
        });
        let mut program = build_multihart_instruction_program_with_rng(
            vec![
                vec![memory_sequence("cbo.zero (x5)", 0x8880)],
                vec![memory_sequence("lw x8, 0(x5)", 0x8084)],
            ],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x434d_4f5f_4241_5345),
        )
        .expect("base CBO/observer streams");
        append_bounded_cross_hart_cmo_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x434d_4f5f_4150_504c),
        )
        .expect("bounded CBO/observer protocol");

        assert_eq!(program.plan.cross_hart_cmo_protocols.len(), 1);
        let record = &program.plan.cross_hart_cmo_protocols[0];
        assert_eq!(record.poll_budget, 9);
        assert_eq!(record.original_typed_cmo_opcode, "cbo.zero");
        assert_eq!(record.original_typed_observer_opcode, "lw");
        assert_eq!(
            record.cache_block_address,
            record.observer_effective_address & !63
        );
        let operator = &program.harts[record.operator_hart_id as usize][record.cmo_slot];
        let observer = &program.harts[record.observer_hart_id as usize][record.observer_slot];
        assert_eq!(operator.instruction.to_string(), "cbo.zero (x5)");
        assert_eq!(observer.instruction.to_string(), "lw x8, 0(x5)");
        assert_eq!(
            cache_block_effective_address(operator).unwrap() & !63,
            record.cache_block_address
        );
        for sequence in [operator, observer] {
            let prefix = sequence
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            assert!(prefix.iter().any(|line| line.ends_with(", 9")));
            assert!(prefix.iter().any(|line| line.starts_with("bnez ")));
        }
        assert!(program.plan.generator_loops_are_bounded);

        let mut missing_contract = random.clone();
        missing_contract.memory_access_config.cache_block_size_bytes = None;
        let original = program.clone();
        let error = append_bounded_cross_hart_cmo_protocols_with_rng(
            &mut program,
            &missing_contract,
            &multihart,
            &mut StdRng::seed_from_u64(0x434d_4f5f_4e4f_4342),
        )
        .expect_err("CMO family requires an explicit block-size contract");
        assert!(error.to_string().contains("cache_block_size_bytes"));
        assert_eq!(
            program, original,
            "missing contract must not mutate the plan"
        );
    }

    #[test]
    fn cross_hart_cmo_protocol_supports_same_block_plain_store_observers() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.poll_budget_range = (9, 9);
        multihart.cross_hart_cmo_config = Some(CrossHartCmoConfig {
            pair_count: 1,
            scenarios: vec![CrossHartCmoScenario::SameBlockWriter],
        });
        let mut program = build_multihart_instruction_program_with_rng(
            vec![
                vec![memory_sequence("cbo.zero (x5)", 0x8880)],
                vec![memory_sequence("sw x8, 0(x5)", 0x8084)],
            ],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x434d_4f5f_5752_4954),
        )
        .expect("base CBO/writer streams");
        append_bounded_cross_hart_cmo_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x434d_4f5f_5752_4150),
        )
        .expect("bounded CBO/writer protocol");
        let record = &program.plan.cross_hart_cmo_protocols[0];
        assert_eq!(record.scenario, CrossHartCmoScenario::SameBlockWriter);
        assert_eq!(record.original_typed_observer_opcode, "sw");
        let observer = &program.harts[record.observer_hart_id as usize][record.observer_slot];
        assert_eq!(observer.instruction.to_string(), "sw x8, 0(x5)");
        assert!(program.plan.generator_loops_are_bounded);
    }

    #[test]
    fn cross_hart_vector_memory_protocol_uses_an_active_element_and_bounded_rendezvous() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.poll_budget_range = (11, 11);
        multihart.cross_hart_vector_memory_config = Some(CrossHartVectorMemoryConfig {
            pair_count: 1,
            scenarios: vec![CrossHartVectorMemoryScenario::VectorLoadWithPlainStore],
            active_vl_values: vec![1],
        });
        let mut program = build_multihart_instruction_program_with_rng(
            vec![
                vec![vector_memory_sequence("vle8.v v1, (x5)", 0x8083)],
                vec![memory_sequence("sb x8, 0(x6)", 0x8880)],
            ],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x564d_454d_5f42_4153),
        )
        .expect("base vector/byte streams");
        append_bounded_cross_hart_vector_memory_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x564d_454d_5f41_5050),
        )
        .expect("bounded vector-memory protocol");

        assert_eq!(program.plan.cross_hart_vector_memory_protocols.len(), 1);
        let record = &program.plan.cross_hart_vector_memory_protocols[0];
        assert_eq!(record.poll_budget, 11);
        assert_eq!(record.vector_operation, VectorMemoryOperation::Load);
        assert_eq!(record.addressing_class, VectorMemoryAddressingClass::Linear);
        assert_eq!(record.original_typed_vector_opcode, "vle8.v");
        assert_eq!(record.original_typed_peer_opcode, "sb");
        assert_eq!(record.active_element_anchor_address, 0x8083);
        assert_eq!(record.original_vl, 4);
        assert_eq!(record.active_vl, 1);
        assert_eq!(record.active_vtype.sew_bits(), 8);
        assert!(record.vstart_forced_zero);
        assert!(!record.index_forced_zero);
        let vector = &program.harts[record.vector_hart_id as usize][record.vector_slot];
        let peer = &program.harts[record.peer_hart_id as usize][record.peer_slot];
        assert_eq!(vector.instruction.to_string(), "vle8.v v1, (x5)");
        assert_eq!(peer.instruction.to_string(), "sb x8, 0(x6)");
        assert_eq!(first_effective_address(peer).unwrap().0, 0x8083);
        assert_eq!(
            vector.pre_instructions.last().unwrap().to_string(),
            "csrrwi x0, vstart, 0"
        );
        for sequence in [vector, peer] {
            let prefix = sequence
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            assert!(prefix.iter().any(|line| line.ends_with(", 11")));
            assert!(prefix.iter().any(|line| line.starts_with("bnez ")));
        }
        assert!(
            program.plan.protected_sequence_indices[record.vector_hart_id as usize]
                .contains(&record.vector_slot)
        );
        assert!(
            program.plan.protected_sequence_indices[record.peer_hart_id as usize]
                .contains(&record.peer_slot)
        );
        assert!(program.plan.generator_loops_are_bounded);
    }

    #[test]
    fn cross_hart_vector_memory_protocol_covers_indexed_and_strided_addressing() {
        for (vector_asm, peer_asm, scenario, operation, addressing, index_zeroed) in [
            (
                "vluxei16.v v1, (x5), v2",
                "sb x8, 0(x6)",
                CrossHartVectorMemoryScenario::VectorLoadWithPlainStore,
                VectorMemoryOperation::Load,
                VectorMemoryAddressingClass::Indexed,
                true,
            ),
            (
                "vsse8.v v1, (x5), x7",
                "lb x8, 0(x6)",
                CrossHartVectorMemoryScenario::VectorStoreWithPlainLoad,
                VectorMemoryOperation::Store,
                VectorMemoryAddressingClass::Strided,
                false,
            ),
        ] {
            let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
            multihart.interaction_slot_ratio = 0.0;
            multihart.correlated_register_slot_ratio = 0.0;
            multihart.cross_hart_vector_memory_config = Some(CrossHartVectorMemoryConfig {
                pair_count: 1,
                scenarios: vec![scenario],
                active_vl_values: vec![1],
            });
            let mut program = build_multihart_instruction_program_with_rng(
                vec![
                    vec![vector_memory_sequence(vector_asm, 0x8081)],
                    vec![memory_sequence(peer_asm, 0x8880)],
                ],
                &random,
                &multihart,
                &mut StdRng::seed_from_u64(0x564d_5f41_4444_5230),
            )
            .expect("base vector/byte streams");
            append_bounded_cross_hart_vector_memory_protocols_with_rng(
                &mut program,
                &random,
                &multihart,
                &mut StdRng::seed_from_u64(0x564d_5f41_4444_5231),
            )
            .unwrap_or_else(|error| panic!("append {vector_asm}: {error}"));
            let record = &program.plan.cross_hart_vector_memory_protocols[0];
            assert_eq!(record.vector_operation, operation);
            assert_eq!(record.addressing_class, addressing);
            assert_eq!(record.index_forced_zero, index_zeroed);
            assert_eq!(record.active_vl, 1);
            assert_eq!(record.active_element_anchor_address, 0x8081);
            let vector = &program.harts[record.vector_hart_id as usize][record.vector_slot];
            assert_eq!(vector.instruction.to_string(), vector_asm);
            assert_eq!(
                first_effective_address(
                    &program.harts[record.peer_hart_id as usize][record.peer_slot]
                )
                .unwrap()
                .0,
                0x8081
            );
            let setup = vector
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            assert_eq!(setup.last().unwrap(), "csrrwi x0, vstart, 0");
            assert!(
                setup
                    .iter()
                    .any(|line| line.starts_with("vsetivli x0, 1, e8, m1"))
            );
            if index_zeroed {
                assert!(
                    setup
                        .iter()
                        .any(|line| line.starts_with("vsetivli x0, 1, e16, m1"))
                );
                assert!(setup.iter().any(|line| line == "vmv.v.i v2, 0"));
            }
        }
    }

    #[test]
    fn cross_hart_vector_memory_protocol_does_not_rewrite_masked_targets() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.cross_hart_vector_memory_config = Some(CrossHartVectorMemoryConfig {
            pair_count: 1,
            scenarios: vec![CrossHartVectorMemoryScenario::VectorLoadWithPlainStore],
            active_vl_values: vec![1],
        });
        let mut program = build_multihart_instruction_program_with_rng(
            vec![
                vec![vector_memory_sequence("vle8.v v1, (x5), v0.t", 0x8080)],
                vec![memory_sequence("sb x8, 0(x6)", 0x8880)],
            ],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x564d_5f4d_4153_4b30),
        )
        .expect("base masked vector/byte streams");
        let original = program.clone();
        let error = append_bounded_cross_hart_vector_memory_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x564d_5f4d_4153_4b31),
        )
        .expect_err("masked target must not be silently changed to unmasked");
        assert!(error.to_string().contains("masked target"));
        assert_eq!(program, original, "failed adapter must be transactional");
    }

    #[test]
    fn cross_hart_stack_frame_protocol_covers_push_and_nonreturning_pop() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.poll_budget_range = (13, 13);
        multihart.cross_hart_stack_frame_config = Some(CrossHartStackFrameConfig {
            pair_count: 2,
            scenarios: vec![
                CrossHartStackFrameScenario::PushWithPlainByteLoad,
                CrossHartStackFrameScenario::PopWithPlainByteStore,
            ],
        });
        let mut sequence_rng = StdRng::seed_from_u64(0x5a43_4d50_5f53_4551);
        let push = crate::build_instruction_sequence(
            RiscvInstruction::decode_asm_with_context(
                "cm.push {ra, s0-s1}, -32",
                IsaDecodeContext::RV64,
            )
            .expect("decode cm.push"),
            &mut sequence_rng,
            &random,
        )
        .expect("build safe cm.push sequence");
        let pop = crate::build_instruction_sequence(
            RiscvInstruction::decode_asm_with_context(
                "cm.pop {ra, s0-s1}, 32",
                IsaDecodeContext::RV64,
            )
            .expect("decode cm.pop"),
            &mut sequence_rng,
            &random,
        )
        .expect("build safe cm.pop sequence");
        let mut program = build_multihart_instruction_program_with_rng(
            vec![
                vec![push, pop],
                vec![
                    memory_sequence("lb x8, 0(x6)", 0x8800),
                    memory_sequence("sb x9, 0(x6)", 0x8810),
                ],
            ],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x5a43_4d50_5f42_4153),
        )
        .expect("base Zcmp/byte streams");
        append_bounded_cross_hart_stack_frame_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x5a43_4d50_5f41_5050),
        )
        .expect("bounded stack-frame protocols");

        assert_eq!(program.plan.cross_hart_stack_frame_protocols.len(), 2);
        assert_eq!(
            program
                .plan
                .cross_hart_stack_frame_protocols
                .iter()
                .map(|record| record.scenario)
                .collect::<HashSet<_>>(),
            HashSet::from([
                CrossHartStackFrameScenario::PushWithPlainByteLoad,
                CrossHartStackFrameScenario::PopWithPlainByteStore,
            ])
        );
        for record in &program.plan.cross_hart_stack_frame_protocols {
            assert_eq!(record.poll_budget, 13);
            assert_eq!(record.register_count, 3);
            assert_eq!(record.register_word_bytes, 8);
            assert_eq!(record.stack_adjustment, 32);
            let expected_anchor = match record.stack_operation {
                StackFrameSequenceOperation::Push => record.initial_stack_pointer - 24,
                StackFrameSequenceOperation::Pop => record.initial_stack_pointer + 8,
                StackFrameSequenceOperation::PopReturn => panic!("pop-return must be excluded"),
            };
            assert_eq!(record.active_byte_anchor_address, expected_anchor);
            let stack = &program.harts[record.stack_hart_id as usize][record.stack_slot];
            let peer = &program.harts[record.peer_hart_id as usize][record.peer_slot];
            assert_eq!(first_effective_address(peer).unwrap().0, expected_anchor);
            assert_eq!(
                stack
                    .instruction
                    .sequence_stack_frame_setup()
                    .unwrap()
                    .operation,
                record.stack_operation
            );
            for sequence in [stack, peer] {
                let prefix = sequence
                    .pre_instructions
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                assert!(prefix.iter().any(|line| line.ends_with(", 13")));
                assert!(prefix.iter().any(|line| line.starts_with("bnez ")));
            }
            assert!(
                program.plan.protected_sequence_indices[record.stack_hart_id as usize]
                    .contains(&record.stack_slot)
            );
            assert!(
                program.plan.protected_sequence_indices[record.peer_hart_id as usize]
                    .contains(&record.peer_slot)
            );
        }
        assert!(program.plan.generator_loops_are_bounded);
    }

    #[test]
    fn cross_hart_non_temporal_hints_remain_adjacent_to_their_memory_targets() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.poll_budget_range = (7, 7);
        multihart.cross_hart_non_temporal_hint_config = Some(CrossHartNonTemporalHintConfig {
            pair_count: 2,
            scenarios: vec![
                CrossHartNonTemporalHintScenario::HintedLoadWithPlainStore,
                CrossHartNonTemporalHintScenario::HintedStoreWithPlainLoad,
            ],
        });
        let decode = |assembly: &str| {
            InstructionSequence::new(
                RiscvInstruction::decode_asm_with_context(assembly, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{assembly}`: {error}")),
            )
        };
        let harts = vec![
            vec![
                decode("ntl.p1"),
                decode("addi x18, x18, 1"),
                memory_sequence("lw x8, 0(x5)", 0x8080),
                decode("c.ntl.p1"),
                decode("addi x19, x19, 1"),
                memory_sequence("sw x9, 0(x5)", 0x8180),
            ],
            vec![
                memory_sequence("sw x10, 0(x6)", 0x8280),
                memory_sequence("lw x11, 0(x6)", 0x8380),
            ],
        ];
        let mut program = MultihartInstructionProgram {
            plan: MultihartSequencePlan {
                hart_count: 2,
                original_slot_counts: vec![6, 2],
                final_slot_counts: vec![6, 2],
                shared_base_address_sequence_indices: vec![BTreeSet::new(); 2],
                protected_sequence_indices: vec![BTreeSet::new(); 2],
                generator_loops_are_bounded: true,
                ..MultihartSequencePlan::default()
            },
            harts,
        };

        append_bounded_cross_hart_non_temporal_hint_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4e54_4c5f_5041_4952),
        )
        .expect("two bounded NTL+memory pairs");

        assert_eq!(program.plan.cross_hart_non_temporal_hint_protocols.len(), 2);
        assert_eq!(
            program
                .plan
                .cross_hart_non_temporal_hint_protocols
                .iter()
                .map(|record| record.scenario)
                .collect::<HashSet<_>>(),
            HashSet::from([
                CrossHartNonTemporalHintScenario::HintedLoadWithPlainStore,
                CrossHartNonTemporalHintScenario::HintedStoreWithPlainLoad,
            ])
        );
        assert_eq!(
            program
                .plan
                .cross_hart_non_temporal_hint_protocols
                .iter()
                .map(|record| record.original_typed_hint_opcode.as_str())
                .collect::<HashSet<_>>(),
            HashSet::from(["ntl.p1", "c.ntl.p1"])
        );
        for record in &program.plan.cross_hart_non_temporal_hint_protocols {
            assert_eq!(record.hinted_memory_slot, record.hint_slot + 1);
            assert_eq!(record.poll_budget, 7);
            let hint = &program.harts[record.hinted_hart_id as usize][record.hint_slot];
            let memory = &program.harts[record.hinted_hart_id as usize][record.hinted_memory_slot];
            let peer = &program.harts[record.peer_hart_id as usize][record.peer_slot];
            assert_eq!(
                hint.instruction.sequence_catalog_instruction_name(),
                Some(record.original_typed_hint_opcode.as_str())
            );
            assert_eq!(
                memory.instruction.sequence_catalog_instruction_name(),
                Some(record.original_typed_memory_opcode.as_str())
            );
            assert_eq!(
                peer.instruction.sequence_catalog_instruction_name(),
                Some(record.original_typed_peer_opcode.as_str())
            );
            assert!(hint.post_instructions.is_empty());
            assert!(memory.pre_instructions.is_empty());
            let mut memory_with_capsule_setup = memory.clone();
            memory_with_capsule_setup.pre_instructions = hint.pre_instructions.clone();
            assert_eq!(
                first_effective_address(&memory_with_capsule_setup).map(|(address, _, _)| address),
                Some(record.effective_address)
            );
            assert_eq!(
                first_effective_address(peer).map(|(address, _, _)| address),
                Some(record.effective_address)
            );
            assert!(
                program.plan.protected_sequence_indices[record.hinted_hart_id as usize]
                    .contains(&record.hint_slot)
            );
            assert!(
                program.plan.protected_sequence_indices[record.hinted_hart_id as usize]
                    .contains(&record.hinted_memory_slot)
            );
            assert!(
                program.plan.protected_sequence_indices[record.peer_hart_id as usize]
                    .contains(&record.peer_slot)
            );
            assert!(
                program.plan.shared_base_address_sequence_indices[record.hinted_hart_id as usize]
                    .contains(&record.hint_slot)
            );
            assert!(
                !program.plan.shared_base_address_sequence_indices[record.hinted_hart_id as usize]
                    .contains(&record.hinted_memory_slot)
            );
            assert!(
                hint.pre_instructions.iter().any(|instruction| {
                    instruction
                        .to_string()
                        .starts_with(".Lriscv_coupled_launch_")
                }),
                "the bounded rendezvous must execute before the NTL capsule"
            );
        }
        assert!(program.plan.generator_loops_are_bounded);
    }

    #[test]
    fn failed_non_temporal_hint_adjacency_is_transactional() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.cross_hart_non_temporal_hint_config = Some(CrossHartNonTemporalHintConfig {
            pair_count: 1,
            scenarios: vec![CrossHartNonTemporalHintScenario::HintedLoadWithPlainStore],
        });
        let hint = InstructionSequence::new(
            RiscvInstruction::decode_asm_with_context("ntl.p1", IsaDecodeContext::RV64)
                .expect("decode NTL.P1"),
        );
        let harts = vec![
            vec![hint],
            vec![
                memory_sequence("lw x8, 0(x5)", 0x8080),
                memory_sequence("sw x9, 0(x6)", 0x8180),
            ],
        ];
        let mut program = MultihartInstructionProgram {
            plan: MultihartSequencePlan {
                hart_count: 2,
                original_slot_counts: vec![1, 2],
                final_slot_counts: vec![1, 2],
                shared_base_address_sequence_indices: vec![BTreeSet::new(); 2],
                protected_sequence_indices: vec![BTreeSet::new(); 2],
                generator_loops_are_bounded: true,
                ..MultihartSequencePlan::default()
            },
            harts,
        };
        let original = program.clone();

        let error = append_bounded_cross_hart_non_temporal_hint_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4e54_4c5f_5458_4e4c),
        )
        .expect_err("the hint hart has neither a local memory target nor an adjacent window");
        assert!(error.to_string().contains("cannot realize NTL pair"));
        assert_eq!(
            program, original,
            "failed NTL planning must not move, replace, or drop any target"
        );
    }

    #[test]
    fn remote_fence_i_protocol_preserves_both_targets_and_has_a_finite_fallback() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.poll_budget_range = (7, 7);
        multihart.cross_hart_instruction_fetch_config = Some(CrossHartInstructionFetchConfig {
            pair_count: 1,
            scenarios: vec![CrossHartInstructionFetchScenario::PortableRemoteFenceI],
            writable_executable_shared_text: true,
        });
        let fence_i = || {
            InstructionSequence::new(
                RiscvInstruction::decode_asm_with_context("fence.i", IsaDecodeContext::RV64)
                    .expect("decode typed FENCE.I"),
            )
        };
        let mut program = build_multihart_instruction_program_with_rng(
            vec![vec![fence_i()], vec![fence_i()]],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4649_5f42_4153_4530),
        )
        .expect("base FENCE.I streams");
        append_bounded_cross_hart_instruction_fetch_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4649_5f41_5050_454e),
        )
        .expect("bounded remote FENCE.I protocol");

        assert_eq!(program.plan.cross_hart_instruction_fetch_protocols.len(), 1);
        let record = &program.plan.cross_hart_instruction_fetch_protocols[0];
        assert_eq!(
            record.scenario,
            CrossHartInstructionFetchScenario::PortableRemoteFenceI
        );
        assert_eq!(record.poll_budget, 7);
        assert_eq!(record.original_typed_writer_opcode, "fence.i");
        assert_eq!(record.original_typed_executor_opcode, "fence.i");
        assert_eq!(record.patched_instruction_encoding, 0x04d0_0813);
        assert_eq!(record.patched_result_register, 16);
        assert_eq!(record.patched_result_value, 77);
        assert!(!record.writer_helper_registers.contains(&16));
        assert!(!record.executor_helper_registers.contains(&16));
        assert_ne!(record.writer_hart_id, record.executor_hart_id);
        let writer = &program.harts[record.writer_hart_id as usize][record.writer_slot];
        let executor = &program.harts[record.executor_hart_id as usize][record.executor_slot];
        assert_eq!(writer.instruction.to_string(), "fence.i");
        assert_eq!(executor.instruction.to_string(), "fence.i");
        assert!(
            program.plan.protected_sequence_indices[record.writer_hart_id as usize]
                .contains(&record.writer_slot)
        );
        assert!(
            program.plan.protected_sequence_indices[record.executor_hart_id as usize]
                .contains(&record.executor_slot)
        );
        let writer_lines = writer
            .pre_instructions
            .iter()
            .chain(&writer.post_instructions)
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        let executor_lines = executor
            .pre_instructions
            .iter()
            .chain(&executor.post_instructions)
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        assert!(writer_lines.iter().any(|line| {
            line == &format!(
                "li x{}, {}",
                record.writer_helper_registers[2], record.patched_instruction_encoding
            )
        }));
        assert!(writer_lines.iter().any(|line| line == "fence rw, rw"));
        assert!(executor_lines.iter().any(|line| line.ends_with(", 7")));
        assert!(executor_lines.iter().any(|line| line == "fence rw, rw"));
        assert!(executor_lines.iter().any(|line| line == ".option norvc"));
        assert!(executor_lines.iter().any(|line| line == "addi x0, x0, 0"));
        assert!(
            executor_lines
                .iter()
                .any(|line| line == &format!("{}:", record.code_label))
        );
        assert!(
            executor_lines
                .iter()
                .any(|line| line == &format!("{}:", record.continuation_label))
        );
        assert!(
            !executor_lines.iter().any(|line| {
                line == &format!("j {}", record.ready_label)
                    || line == &format!("j {}", record.code_label)
            }),
            "no peer-dependent path may use an unconditional wait loop"
        );
        assert!(program.plan.generator_loops_are_bounded);
    }

    #[test]
    fn remote_fence_i_protocol_requires_contract_and_is_transactional() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.cross_hart_instruction_fetch_config = Some(CrossHartInstructionFetchConfig {
            pair_count: 1,
            scenarios: vec![CrossHartInstructionFetchScenario::PortableRemoteFenceI],
            writable_executable_shared_text: true,
        });
        let fence_i = InstructionSequence::new(
            RiscvInstruction::decode_asm_with_context("fence.i", IsaDecodeContext::RV64)
                .expect("decode typed FENCE.I"),
        );
        let mut program = build_multihart_instruction_program_with_rng(
            vec![
                vec![fence_i],
                vec![InstructionSequence::new(
                    RiscvInstruction::decode_asm_with_context(
                        "addi x1, x1, 1",
                        IsaDecodeContext::RV64,
                    )
                    .expect("decode unrelated target"),
                )],
            ],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4649_5f54_584e_3030),
        )
        .expect("base streams");
        let original = program.clone();
        let error = append_bounded_cross_hart_instruction_fetch_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4649_5f54_584e_3031),
        )
        .expect_err("one original target cannot implement a two-hart protocol");
        assert!(error.to_string().contains("two distinct harts"));
        assert_eq!(program, original, "failed planning must be transactional");

        multihart
            .cross_hart_instruction_fetch_config
            .as_mut()
            .unwrap()
            .writable_executable_shared_text = false;
        let contract_error = multihart
            .validate()
            .expect_err("the executable shared-text contract is mandatory");
        assert!(
            contract_error
                .to_string()
                .contains("writable_executable_shared_text")
        );
    }

    #[test]
    fn cross_hart_table_jump_rewrites_exact_entries_with_two_safe_bounded_paths() {
        let (mut random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        random.table_jump_config.jvt_writable = true;
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.poll_budget_range = (11, 11);
        multihart.cross_hart_table_jump_config = Some(CrossHartTableJumpConfig {
            pair_count: 2,
            scenarios: vec![CrossHartTableJumpScenario::PeerRewritesSelectedEntry],
            writable_shared_text: true,
        });
        let mut sequence_rng = StdRng::seed_from_u64(0x4a56_545f_5345_5130);
        let table_jump = |assembly: &str, rng: &mut StdRng| {
            crate::build_instruction_sequence(
                RiscvInstruction::decode_asm_with_context(assembly, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{assembly}`: {error}")),
                rng,
                &random,
            )
            .unwrap_or_else(|error| panic!("build `{assembly}` capsule: {error}"))
        };
        let mut program = build_multihart_instruction_program_with_rng(
            vec![
                vec![table_jump("cm.jt 31", &mut sequence_rng)],
                vec![memory_sequence("sd x9, 0(x5)", 0x8080)],
                vec![table_jump("cm.jalt 255", &mut sequence_rng)],
                vec![memory_sequence("sd x11, 0(x6)", 0x8180)],
            ],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4a56_545f_4241_5345),
        )
        .expect("base JVT/store streams");
        append_bounded_cross_hart_table_jump_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            MultihartIsaCapabilities {
                xlen: XLen::X64,
                zicsr: true,
                zifencei: true,
                zimop: false,
                zicfiss: false,
                supervisor_mode: false,
                hypervisor_mode: false,
                svinval: false,
                zalrsc: false,
                zaamo: false,
                za64rs: false,
                za128rs: false,
                zawrs: false,
            },
            &mut StdRng::seed_from_u64(0x4a56_545f_4150_504e),
        )
        .expect("two bounded cross-hart JVT protocols");

        assert_eq!(program.plan.cross_hart_table_jump_protocols.len(), 2);
        assert_eq!(
            program
                .plan
                .cross_hart_table_jump_protocols
                .iter()
                .map(|record| record.original_typed_table_jump_opcode.as_str())
                .collect::<HashSet<_>>(),
            HashSet::from(["cm.jt", "cm.jalt"])
        );
        for record in &program.plan.cross_hart_table_jump_protocols {
            assert_eq!(
                record.scenario,
                CrossHartTableJumpScenario::PeerRewritesSelectedEntry
            );
            assert_eq!(record.entry_width_bytes, 8);
            assert_eq!(record.writer_access_width_bytes, 8);
            assert_eq!(record.poll_budget, 11);
            assert_ne!(record.executor_hart_id, record.writer_hart_id);
            assert_eq!(
                (record.table_index, record.link_register),
                if record.original_typed_table_jump_opcode == "cm.jt" {
                    (31, 0)
                } else {
                    (255, 1)
                }
            );

            let executor = &program.harts[record.executor_hart_id as usize][record.table_jump_slot];
            let writer = &program.harts[record.writer_hart_id as usize][record.writer_slot];
            assert_eq!(
                executor.instruction.sequence_catalog_instruction_name(),
                Some(record.original_typed_table_jump_opcode.as_str())
            );
            assert_eq!(
                writer.instruction.sequence_catalog_instruction_name(),
                Some(record.original_typed_writer_opcode.as_str())
            );
            assert!(
                program.plan.protected_sequence_indices[record.executor_hart_id as usize]
                    .contains(&record.table_jump_slot)
            );
            assert!(
                program.plan.protected_sequence_indices[record.writer_hart_id as usize]
                    .contains(&record.writer_slot)
            );

            let executor_lines = executor
                .pre_instructions
                .iter()
                .chain(&executor.post_instructions)
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            let writer_lines = writer
                .pre_instructions
                .iter()
                .chain(&writer.post_instructions)
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            assert!(executor_lines.iter().any(|line| line == "fence.i"));
            assert!(
                executor_lines
                    .iter()
                    .any(|line| { line == &format!("{}:", record.table_entry_label) })
            );
            assert!(
                executor_lines
                    .iter()
                    .any(|line| { line == &format!(".dword {}", record.initial_trampoline_label) })
            );
            assert!(
                executor_lines
                    .iter()
                    .any(|line| { line == &format!("j {}", record.continuation_label) })
            );
            assert!(
                executor_lines
                    .iter()
                    .any(|line| { line == &format!("{}:", record.replacement_trampoline_label) })
            );
            assert!(writer_lines.iter().any(|line| {
                line == &format!(
                    "lla x{}, {}",
                    record.writer_data_register, record.replacement_trampoline_label
                )
            }));
            assert!(writer_lines.iter().any(|line| {
                line == &format!(
                    "lla x{}, {}",
                    record.writer_base_register, record.table_entry_label
                )
            }));
            assert!(
                !executor_lines
                    .iter()
                    .any(|line| line == &format!("j {}", record.ready_label)),
                "the peer handoff may only be polled with a local countdown"
            );
            executor
                .validate_for_profile(random.isa_profile)
                .expect("executor capsule profile validation");
            writer
                .validate_for_profile(random.isa_profile)
                .expect("writer capsule profile validation");
        }
        assert!(program.plan.generator_loops_are_bounded);
    }

    #[test]
    fn cross_hart_table_jump_contract_and_capability_failures_are_transactional() {
        let (mut random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        random.table_jump_config.jvt_writable = true;
        multihart.interaction_slot_ratio = 0.0;
        multihart.cross_hart_table_jump_config = Some(CrossHartTableJumpConfig {
            pair_count: 1,
            scenarios: vec![CrossHartTableJumpScenario::PeerRewritesSelectedEntry],
            writable_shared_text: true,
        });
        let mut sequence_rng = StdRng::seed_from_u64(0x4a56_545f_5458_4e30);
        let jump = crate::build_instruction_sequence(
            RiscvInstruction::decode_asm_with_context("cm.jt 7", IsaDecodeContext::RV64)
                .expect("decode cm.jt"),
            &mut sequence_rng,
            &random,
        )
        .expect("build cm.jt capsule");
        let mut program = build_multihart_instruction_program_with_rng(
            vec![vec![jump], vec![memory_sequence("sd x9, 0(x5)", 0x8080)]],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4a56_545f_5458_4e31),
        )
        .expect("base JVT/store streams");
        let original = program.clone();
        let error = append_bounded_cross_hart_table_jump_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            MultihartIsaCapabilities {
                xlen: XLen::X64,
                zicsr: true,
                zifencei: false,
                zimop: false,
                zicfiss: false,
                supervisor_mode: false,
                hypervisor_mode: false,
                svinval: false,
                zalrsc: false,
                zaamo: false,
                za64rs: false,
                za128rs: false,
                zawrs: false,
            },
            &mut StdRng::seed_from_u64(0x4a56_545f_5458_4e32),
        )
        .expect_err("missing exact Zifencei capability must reject the protocol");
        assert!(error.to_string().contains("exact Zicsr and Zifencei"));
        assert_eq!(
            program, original,
            "capability failure must be transactional"
        );

        multihart
            .cross_hart_table_jump_config
            .as_mut()
            .expect("table-jump config")
            .writable_shared_text = false;
        let contract_error = multihart
            .validate()
            .expect_err("shared inline JVT mapping must be explicit");
        assert!(contract_error.to_string().contains("writable_shared_text"));
    }

    #[test]
    fn cross_hart_shadow_stack_protocols_keep_ssp_and_backing_objects_private() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.poll_budget_range = (9, 9);
        multihart.cross_hart_shadow_stack_config = Some(CrossHartShadowStackConfig {
            pair_count: 3,
            scenarios: CrossHartShadowStackScenario::ALL.to_vec(),
            machine_mode_csr_access: true,
            supervisor_mode_execution: true,
            supervisor_sse_writable: true,
            writable_private_shadow_stack: true,
            paged_supervisor_shadow_stack_access: true,
            identity_mapped_program_region: true,
            virtual_alias_offset_bytes: 1_u64 << 30,
        });
        let decode = |assembly: &str| {
            InstructionSequence::new(
                RiscvInstruction::decode_asm_with_context(assembly, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{assembly}`: {error}")),
            )
        };
        let mut program = build_multihart_instruction_program_with_rng(
            vec![
                vec![decode("sspush x1")],
                vec![decode("sspopchk x5")],
                vec![decode("ssrdp x8")],
                vec![decode("ssrdp x9")],
                vec![memory_sequence("ssamoswap.d x10, x11, 0(x5)", 0x8080)],
                vec![memory_sequence("ssamoswap.w x12, x13, 0(x6)", 0x8180)],
            ],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x5353_5441_434b_4241),
        )
        .expect("base shadow-stack streams");
        append_bounded_cross_hart_shadow_stack_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            MultihartIsaCapabilities {
                xlen: XLen::X64,
                zicsr: true,
                zifencei: false,
                zimop: true,
                zicfiss: true,
                supervisor_mode: true,
                hypervisor_mode: false,
                svinval: false,
                zalrsc: false,
                zaamo: true,
                za64rs: false,
                za128rs: false,
                zawrs: false,
            },
            &mut StdRng::seed_from_u64(0x5353_5441_434b_4150),
        )
        .expect("three bounded private shadow-stack protocols");

        assert_eq!(program.plan.cross_hart_shadow_stack_protocols.len(), 3);
        assert_eq!(
            program
                .plan
                .cross_hart_shadow_stack_protocols
                .iter()
                .map(|record| record.scenario)
                .collect::<HashSet<_>>(),
            CrossHartShadowStackScenario::ALL.into_iter().collect()
        );
        let mut labels = HashSet::new();
        for record in &program.plan.cross_hart_shadow_stack_protocols {
            assert_eq!(record.poll_budget, 9);
            assert_eq!(record.xlen_word_bytes, 8);
            assert_eq!(record.shadow_stack_page_bytes, 4096);
            assert_eq!(record.translation_mode, "Sv39");
            assert_eq!(record.virtual_alias_offset_bytes, 1_u64 << 30);
            assert_ne!(record.hart_a_id, record.hart_b_id);
            for label in [
                &record.hart_a_stack_slot_label,
                &record.hart_a_stack_top_label,
                &record.hart_b_stack_slot_label,
                &record.hart_b_stack_top_label,
            ] {
                assert!(
                    labels.insert(label.clone()),
                    "duplicate private label {label}"
                );
            }
            for (hart_id, slot, opcode, rendezvous, state) in [
                (
                    record.hart_a_id,
                    record.hart_a_slot,
                    record.hart_a_original_typed_opcode.as_str(),
                    record.hart_a_rendezvous_helper_registers,
                    record.hart_a_state_helper_registers.as_slice(),
                ),
                (
                    record.hart_b_id,
                    record.hart_b_slot,
                    record.hart_b_original_typed_opcode.as_str(),
                    record.hart_b_rendezvous_helper_registers,
                    record.hart_b_state_helper_registers.as_slice(),
                ),
            ] {
                let sequence = &program.harts[hart_id as usize][slot];
                assert_eq!(
                    sequence.instruction.sequence_catalog_instruction_name(),
                    Some(opcode)
                );
                assert!(program.plan.protected_sequence_indices[hart_id as usize].contains(&slot));
                assert!(
                    rendezvous.iter().all(|helper| !state.contains(helper)),
                    "rendezvous and persistent CSR state helpers must be disjoint"
                );
                let lines = sequence
                    .pre_instructions
                    .iter()
                    .chain(&sequence.post_instructions)
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                assert!(
                    !lines.iter().any(|line| {
                        line.starts_with("j .Lriscv_coupled_launch_") && line.contains("wait")
                    }),
                    "the launch rendezvous may not contain an unconditional wait loop"
                );
                assert!(record.active_supervisor_mode);
                assert_eq!(state.len(), 12);
                for required in ["menvcfg", "ssp", "satp", "sfence.vma", "mret", "ecall"] {
                    assert!(
                        lines.iter().any(|line| line.contains(required)),
                        "missing active shadow-stack helper `{required}` in {lines:#?}"
                    );
                }
            }
            match record.scenario {
                CrossHartShadowStackScenario::PrivatePushPopIsolation => {
                    assert!(record.active_supervisor_mode);
                    assert!(record.hart_a_companion_opcode.is_some());
                    assert!(record.hart_b_companion_opcode.is_some());
                    assert_eq!(record.hart_a_access_width_bytes, 8);
                    assert_eq!(record.hart_b_access_width_bytes, 8);
                }
                CrossHartShadowStackScenario::PrivateSspReadIsolation => {
                    assert!(record.active_supervisor_mode);
                    assert_eq!(record.hart_a_access_width_bytes, 0);
                    assert_eq!(record.hart_b_access_width_bytes, 0);
                }
                CrossHartShadowStackScenario::PrivateAtomicSwapIsolation => {
                    assert!(record.active_supervisor_mode);
                    assert_eq!(
                        HashSet::from([
                            record.hart_a_access_width_bytes,
                            record.hart_b_access_width_bytes,
                        ]),
                        HashSet::from([4, 8])
                    );
                }
            }
        }
        assert!(program.plan.generator_loops_are_bounded);
    }

    #[test]
    fn cross_hart_shadow_stack_rejects_missing_privilege_contract_transactionally() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.cross_hart_shadow_stack_config = Some(CrossHartShadowStackConfig {
            pair_count: 1,
            scenarios: vec![CrossHartShadowStackScenario::PrivatePushPopIsolation],
            machine_mode_csr_access: true,
            supervisor_mode_execution: true,
            supervisor_sse_writable: true,
            writable_private_shadow_stack: true,
            paged_supervisor_shadow_stack_access: true,
            identity_mapped_program_region: true,
            virtual_alias_offset_bytes: 1_u64 << 30,
        });
        let decode = |assembly: &str| {
            InstructionSequence::new(
                RiscvInstruction::decode_asm_with_context(assembly, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{assembly}`: {error}")),
            )
        };
        let mut program = build_multihart_instruction_program_with_rng(
            vec![vec![decode("sspush x1")], vec![decode("sspopchk x5")]],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x5353_5458_4e42_4153),
        )
        .expect("base shadow-stack streams");
        let original = program.clone();
        let error = append_bounded_cross_hart_shadow_stack_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            MultihartIsaCapabilities {
                xlen: XLen::X64,
                zicsr: true,
                zifencei: false,
                zimop: true,
                zicfiss: true,
                supervisor_mode: false,
                hypervisor_mode: false,
                svinval: false,
                zalrsc: false,
                zaamo: true,
                za64rs: false,
                za128rs: false,
                zawrs: false,
            },
            &mut StdRng::seed_from_u64(0x5353_5458_4e43_4150),
        )
        .expect_err("missing Supervisor capability must reject active SSP state");
        assert!(error.to_string().contains("Supervisor-mode capability"));
        assert_eq!(
            program, original,
            "capability failure must be transactional"
        );

        multihart
            .cross_hart_shadow_stack_config
            .as_mut()
            .expect("shadow-stack config")
            .supervisor_sse_writable = false;
        let contract_error = multihart
            .validate()
            .expect_err("SSE behavior must be an explicit platform contract");
        assert!(
            contract_error
                .to_string()
                .contains("supervisor_sse_writable")
        );
    }

    #[test]
    fn cross_hart_fence_protocol_preserves_typed_targets_and_bounds_the_observer() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.poll_budget_range = (5, 5);
        multihart.cross_hart_fence_config = Some(CrossHartFenceConfig {
            pair_count: 1,
            scenarios: vec![CrossHartFenceScenario::StoreFenceStoreObserved],
        });
        let fence = InstructionSequence::new(
            RiscvInstruction::decode_asm_with_context("fence rw, rw", IsaDecodeContext::RV64)
                .expect("decode typed fence"),
        );
        let mut program = build_multihart_instruction_program_with_rng(
            vec![vec![fence], vec![memory_sequence("lw x8, 0(x5)", 0x8080)]],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4645_4e43_455f_5055),
        )
        .expect("base fence publisher/observer streams");
        append_bounded_cross_hart_fence_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4645_4e43_455f_4150),
        )
        .expect("bounded stateful fence protocol");

        assert_eq!(program.plan.cross_hart_fence_protocols.len(), 1);
        let record = &program.plan.cross_hart_fence_protocols[0];
        assert_eq!(record.poll_budget, 5);
        assert_eq!(record.original_typed_fence_opcode, "fence");
        assert_eq!(record.original_typed_observer_opcode, "lw");
        assert_ne!(record.data_address, record.flag_address);
        let publisher = &program.harts[record.publisher_hart_id as usize][record.fence_slot];
        let observer = &program.harts[record.observer_hart_id as usize][record.observer_slot];
        assert_eq!(publisher.instruction.to_string(), "fence rw, rw");
        assert_eq!(observer.instruction.to_string(), "lw x8, 0(x5)");
        assert!(
            publisher
                .pre_instructions
                .iter()
                .any(|instruction| instruction.to_string().starts_with("sw "))
        );
        assert!(
            publisher
                .post_instructions
                .iter()
                .any(|instruction| instruction.to_string().starts_with("sw "))
        );
        let observer_prefix = observer
            .pre_instructions
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        assert!(observer_prefix.iter().any(|line| line.ends_with(", 5")));
        assert!(observer_prefix.iter().any(|line| line.starts_with("lw ")));
        assert!(observer_prefix.iter().any(|line| line.starts_with("bnez ")));
        assert!(program.plan.generator_loops_are_bounded);
        for (hart_id, slot) in [
            (record.publisher_hart_id as usize, record.fence_slot),
            (record.observer_hart_id as usize, record.observer_slot),
        ] {
            assert!(program.plan.protected_sequence_indices[hart_id].contains(&slot));
            assert!(
                program
                    .plan
                    .shared_sequence_indices(hart_id)
                    .contains(&slot)
            );
        }
    }

    #[test]
    fn cross_hart_fence_family_covers_all_finite_load_store_shapes() {
        let random = RandomConfig::default();
        for (index, scenario) in CrossHartFenceScenario::ALL.into_iter().enumerate() {
            let multihart = MultihartSequenceConfig {
                interaction_slot_ratio: 0.0,
                correlated_register_slot_ratio: 0.0,
                poll_budget_range: (5, 5),
                cross_hart_fence_config: Some(CrossHartFenceConfig {
                    pair_count: 1,
                    scenarios: vec![scenario],
                }),
                ..MultihartSequenceConfig::default()
            };
            let fence = InstructionSequence::new(
                RiscvInstruction::decode_asm_with_context("fence rw, rw", IsaDecodeContext::RV64)
                    .expect("decode typed fence"),
            );
            let mut program = build_multihart_instruction_program_with_rng(
                vec![vec![fence], vec![memory_sequence("lw x8, 0(x5)", 0x8080)]],
                &random,
                &multihart,
                &mut StdRng::seed_from_u64(0x4645_4e43_0000_0000 + index as u64),
            )
            .expect("base fence stream");
            append_bounded_cross_hart_fence_protocols_with_rng(
                &mut program,
                &random,
                &multihart,
                &mut StdRng::seed_from_u64(0x4645_4e43_1000_0000 + index as u64),
            )
            .expect("finite fence family shape");
            let record = &program.plan.cross_hart_fence_protocols[0];
            assert_eq!(record.scenario, scenario);
            let publisher = &program.harts[record.publisher_hart_id as usize][record.fence_slot];
            let pre = publisher
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            let post = publisher
                .post_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            let pre_has_load = pre.iter().any(|line| line.starts_with("lw "));
            let pre_has_store = pre.iter().any(|line| line.starts_with("sw "));
            let post_has_load = post.iter().any(|line| line.starts_with("lw "));
            let post_has_store = post.iter().any(|line| line.starts_with("sw "));
            assert_eq!(
                pre_has_load,
                matches!(
                    scenario,
                    CrossHartFenceScenario::LoadFenceLoadObserved
                        | CrossHartFenceScenario::LoadFenceStoreObserved
                )
            );
            assert_eq!(
                pre_has_store,
                matches!(
                    scenario,
                    CrossHartFenceScenario::StoreFenceStoreObserved
                        | CrossHartFenceScenario::StoreFenceLoadObserved
                )
            );
            assert!(post_has_store, "publication store must remain finite");
            assert_eq!(
                post_has_load,
                matches!(
                    scenario,
                    CrossHartFenceScenario::LoadFenceLoadObserved
                        | CrossHartFenceScenario::StoreFenceLoadObserved
                )
            );
            assert!(program.plan.generator_loops_are_bounded);
        }
    }

    #[test]
    fn fence_flag_address_candidates_are_finite_for_large_memory_windows() {
        let addresses = protocol_flag_addresses(0x1000_0080, 8, (0x1000_0000, 0x2000_0000));
        assert!(!addresses.is_empty());
        assert!(addresses.len() <= 24);
        assert!(addresses.iter().all(|address| address % 4 == 0));
        assert!(
            addresses
                .iter()
                .all(|address| { address + 3 < 0x1000_0080 || 0x1000_0087 < *address })
        );
    }

    #[test]
    fn cross_hart_zawrs_uses_wrs_sto_and_a_finite_external_store_delay() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.poll_budget_range = (7, 7);
        multihart.cross_hart_zawrs_config = Some(CrossHartZawrsConfig {
            pair_count: 1,
            scenarios: vec![CrossHartZawrsScenario::ShortTimeoutExternalStore],
        });
        let wait = InstructionSequence::new(
            RiscvInstruction::decode_asm_with_context("wrs.sto", IsaDecodeContext::RV64)
                .expect("decode typed WRS.STO"),
        );
        let mut program = build_multihart_instruction_program_with_rng(
            vec![vec![wait], vec![memory_sequence("sw x8, 0(x5)", 0x8080)]],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x5a41_5752_535f_4241),
        )
        .expect("base WRS.STO/writer streams");
        let original = program.clone();
        let error = append_bounded_cross_hart_zawrs_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            MultihartIsaCapabilities {
                xlen: XLen::X64,
                zicsr: false,
                zifencei: false,
                zimop: false,
                zicfiss: false,
                supervisor_mode: false,
                hypervisor_mode: false,
                svinval: false,
                zalrsc: true,
                zaamo: false,
                za64rs: false,
                za128rs: false,
                zawrs: false,
            },
            &mut StdRng::seed_from_u64(0x5a41_5752_535f_4341),
        )
        .expect_err("missing explicit Zawrs capability must reject the family");
        assert!(error.to_string().contains("explicit Zawrs capability"));
        assert_eq!(
            program, original,
            "capability failure must be transactional"
        );

        append_bounded_cross_hart_zawrs_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            MultihartIsaCapabilities {
                xlen: XLen::X64,
                zicsr: false,
                zifencei: false,
                zimop: false,
                zicfiss: false,
                supervisor_mode: false,
                hypervisor_mode: false,
                svinval: false,
                zalrsc: true,
                zaamo: false,
                za64rs: false,
                za128rs: false,
                zawrs: true,
            },
            &mut StdRng::seed_from_u64(0x5a41_5752_535f_4f4b),
        )
        .expect("bounded external-store WRS.STO protocol");

        assert_eq!(program.plan.cross_hart_zawrs_protocols.len(), 1);
        let record = &program.plan.cross_hart_zawrs_protocols[0];
        assert_eq!(record.delay_budget, 7);
        assert_eq!(record.original_typed_wait_opcode, "wrs.sto");
        assert_eq!(record.original_typed_writer_opcode, "sw");
        assert_eq!(record.reservation_address % 4, 0);
        let victim = &program.harts[record.victim_hart_id as usize][record.wait_slot];
        let writer = &program.harts[record.writer_hart_id as usize][record.writer_slot];
        assert_eq!(victim.instruction.to_string(), "wrs.sto");
        assert_eq!(writer.instruction.to_string(), "sw x8, 0(x5)");
        assert!(
            victim
                .pre_instructions
                .iter()
                .any(|instruction| instruction.to_string().starts_with("lr.w x0"))
        );
        let writer_prefix = writer
            .pre_instructions
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        assert!(writer_prefix.iter().any(|line| line.ends_with(", 7")));
        assert!(writer_prefix.iter().any(|line| line.starts_with("bnez ")));
        assert!(program.plan.generator_loops_are_bounded);
    }

    #[test]
    fn translation_fence_family_covers_every_target_scope_and_bounded_peer_store() {
        let random = RandomConfig::default();
        let config = MultihartSequenceConfig {
            interaction_slot_ratio: 0.0,
            correlated_register_slot_ratio: 0.0,
            poll_budget_range: (7, 7),
            cross_hart_translation_fence_config: Some(CrossHartTranslationFenceConfig {
                pair_count: 16,
                scenarios: CrossHartTranslationFenceScenario::ALL.to_vec(),
                targets: CrossHartTranslationFenceTarget::ALL.to_vec(),
                scopes: CrossHartTranslationFenceScope::ALL.to_vec(),
                execution_context:
                    CrossHartTranslationExecutionContext::MachineModeInactivePteMetadata,
            }),
            ..MultihartSequenceConfig::default()
        };
        let empty_program = || MultihartInstructionProgram {
            harts: vec![Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            plan: MultihartSequencePlan {
                hart_count: 4,
                interaction_graph: Some(MultihartInteractionGraph::AllPairs),
                original_slot_counts: vec![0; 4],
                final_slot_counts: vec![0; 4],
                shared_base_address_sequence_indices: vec![BTreeSet::new(); 4],
                protected_sequence_indices: vec![BTreeSet::new(); 4],
                generator_loops_are_bounded: true,
                ..MultihartSequencePlan::default()
            },
        };
        let capabilities = |xlen| MultihartIsaCapabilities {
            xlen,
            zicsr: false,
            zifencei: false,
            zimop: false,
            zicfiss: false,
            supervisor_mode: true,
            hypervisor_mode: true,
            svinval: true,
            zalrsc: false,
            zaamo: false,
            za64rs: false,
            za128rs: false,
            zawrs: false,
        };

        let mut program = empty_program();
        append_bounded_cross_hart_translation_fence_protocols_with_rng(
            &mut program,
            &random,
            &config,
            capabilities(XLen::X64),
            &mut StdRng::seed_from_u64(0x5452_414e_534c_3634),
        )
        .expect("complete RV64 translation target matrix");
        assert_eq!(
            program.plan.cross_hart_translation_fence_protocols.len(),
            16
        );
        let target_counts = program
            .plan
            .cross_hart_translation_fence_protocols
            .iter()
            .fold(HashMap::new(), |mut counts, record| {
                *counts.entry(record.target_kind).or_insert(0usize) += 1;
                counts
            });
        assert_eq!(
            target_counts.len(),
            CrossHartTranslationFenceTarget::ALL.len()
        );
        assert!(target_counts.values().all(|count| *count == 2));
        let scenario_counts = program
            .plan
            .cross_hart_translation_fence_protocols
            .iter()
            .fold(HashMap::new(), |mut counts, record| {
                *counts.entry(record.scenario).or_insert(0usize) += 1;
                counts
            });
        assert!(scenario_counts.values().all(|count| *count == 8));
        let scope_counts = program
            .plan
            .cross_hart_translation_fence_protocols
            .iter()
            .filter_map(|record| record.operand_scope)
            .fold(HashMap::new(), |mut counts, scope| {
                *counts.entry(scope).or_insert(0usize) += 1;
                counts
            });
        assert_eq!(
            scope_counts.len(),
            CrossHartTranslationFenceScope::ALL.len()
        );
        assert!(scope_counts.values().all(|count| *count == 3));
        for record in &program.plan.cross_hart_translation_fence_protocols {
            assert_eq!(record.pte_width_bytes, 8);
            assert_eq!(record.pte_metadata_address_alignment, 4096);
            assert_eq!(record.poll_budget, 7);
            assert!(record.local_invalidation_only);
            assert!(!record.active_translation_mapping);
            assert_eq!(record.original_typed_writer_opcode, "sd");
            assert_eq!(record.pte_value & 0xc7, 0xc7);
            assert_eq!(record.invalidator_helper_registers.len(), 8);
            assert_eq!(record.writer_helper_registers.len(), 8);
            assert_eq!(
                record.svinval_sequence_bracketed,
                record.target_kind.requires_svinval()
            );
            let invalidator =
                &program.harts[record.invalidator_hart_id as usize][record.invalidator_slot];
            let writer = &program.harts[record.writer_hart_id as usize][record.writer_slot];
            assert_eq!(
                invalidator.instruction.sequence_catalog_instruction_name(),
                Some(record.original_typed_invalidation_opcode.as_str())
            );
            assert_eq!(
                writer.instruction.sequence_catalog_instruction_name(),
                Some("sd")
            );
            assert!(
                writer
                    .pre_instructions
                    .iter()
                    .any(|instruction| instruction.to_string().starts_with("bnez "))
            );
            if record.peer_write_must_precede_target {
                assert!(
                    invalidator
                        .pre_instructions
                        .iter()
                        .any(|instruction| instruction.to_string().starts_with("bnez "))
                );
            }
        }
        assert!(program.plan.generator_loops_are_bounded);

        let mut rejected = empty_program();
        let original = rejected.clone();
        let mut missing_h = capabilities(XLen::X64);
        missing_h.hypervisor_mode = false;
        let error = append_bounded_cross_hart_translation_fence_protocols_with_rng(
            &mut rejected,
            &random,
            &config,
            missing_h,
            &mut StdRng::seed_from_u64(0x5452_414e_534e_4f48),
        )
        .expect_err("configured HFENCE/HINVAL targets require exact H");
        assert!(error.to_string().contains("exact H capability"));
        assert_eq!(rejected, original);

        let mut rv32 = empty_program();
        append_bounded_cross_hart_translation_fence_protocols_with_rng(
            &mut rv32,
            &random,
            &config,
            capabilities(XLen::X32),
            &mut StdRng::seed_from_u64(0x5452_414e_534c_3332),
        )
        .expect("complete RV32 translation target matrix");
        assert!(
            rv32.plan
                .cross_hart_translation_fence_protocols
                .iter()
                .all(|record| record.pte_width_bytes == 4
                    && record.original_typed_writer_opcode == "sw")
        );
    }

    #[test]
    fn active_satp_family_covers_targets_scopes_state_restore_and_bounded_peer_remap() {
        let empty_program = || MultihartInstructionProgram {
            harts: vec![Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            plan: MultihartSequencePlan {
                hart_count: 4,
                interaction_graph: Some(MultihartInteractionGraph::AllPairs),
                original_slot_counts: vec![0; 4],
                final_slot_counts: vec![0; 4],
                shared_base_address_sequence_indices: vec![BTreeSet::new(); 4],
                protected_sequence_indices: vec![BTreeSet::new(); 4],
                generator_loops_are_bounded: true,
                ..MultihartSequencePlan::default()
            },
        };
        let capabilities = |xlen| MultihartIsaCapabilities {
            xlen,
            zicsr: true,
            zifencei: false,
            zimop: false,
            zicfiss: false,
            supervisor_mode: true,
            hypervisor_mode: false,
            svinval: true,
            zalrsc: false,
            zaamo: false,
            za64rs: false,
            za128rs: false,
            zawrs: false,
        };
        let config_for_alias = |virtual_alias_offset_bytes, scenarios| MultihartSequenceConfig {
            interaction_slot_ratio: 0.0,
            correlated_register_slot_ratio: 0.0,
            poll_budget_range: (64, 64),
            cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
                pair_count: 8,
                scenarios,
                targets: CrossHartActiveSatpTarget::ALL.to_vec(),
                scopes: CrossHartTranslationFenceScope::ALL.to_vec(),
                machine_mode_csr_access: true,
                supervisor_mode_execution: true,
                writable_shared_page_tables: true,
                identity_mapped_program_region: true,
                pte_globalities: vec![CrossHartActivePteGlobality::NonGlobal],
                asid_values: vec![1],
                vmid_values: vec![1],
                remote_shootdown_ipi: None,
                virtual_alias_offset_bytes,
            }),
            ..MultihartSequenceConfig::default()
        };

        let random = RandomConfig::default();
        let config = config_for_alias(
            1024 * 1024 * 1024,
            vec![CrossHartActiveSatpScenario::ValidToValidRemap],
        );
        let mut program = empty_program();
        append_bounded_cross_hart_active_satp_protocols_with_rng(
            &mut program,
            &random,
            &config,
            capabilities(XLen::X64),
            &mut StdRng::seed_from_u64(0x4143_5456_5356_3339),
        )
        .expect("complete active Sv39 remap matrix");
        assert_eq!(program.plan.cross_hart_active_satp_protocols.len(), 8);
        let target_counts = program.plan.cross_hart_active_satp_protocols.iter().fold(
            HashMap::new(),
            |mut counts, record| {
                *counts.entry(record.target_kind).or_insert(0usize) += 1;
                counts
            },
        );
        assert_eq!(target_counts.len(), CrossHartActiveSatpTarget::ALL.len());
        assert!(target_counts.values().all(|count| *count == 2));
        let scope_counts = program
            .plan
            .cross_hart_active_satp_protocols
            .iter()
            .filter_map(|record| record.operand_scope)
            .fold(HashMap::new(), |mut counts, scope| {
                *counts.entry(scope).or_insert(0usize) += 1;
                counts
            });
        assert_eq!(
            scope_counts.len(),
            CrossHartTranslationFenceScope::ALL.len()
        );
        assert!(scope_counts.values().all(|count| *count == 1));
        for record in &program.plan.cross_hart_active_satp_protocols {
            assert_eq!(record.xlen, XLen::X64);
            assert_eq!(
                record.translation_stage,
                CrossHartActiveTranslationStage::HostSatp
            );
            assert!(!record.virtualized_execution);
            assert!(!record.hgatp_bare_during_observation);
            assert_eq!(record.translation_mode, "Sv39");
            assert_eq!(record.asid, 1);
            assert_eq!(record.virtual_alias_offset_bytes, 1024 * 1024 * 1024);
            assert_eq!(record.original_typed_writer_opcode, "sd");
            assert_eq!(record.leaf_pte_flag_bits, 0xc7);
            assert_eq!(record.initial_leaf_pte_flag_bits, 0xc7);
            assert_eq!(record.replacement_leaf_pte_flag_bits, 0xc7);
            assert_eq!(
                record.first_load_expectation,
                ActiveSatpLoadExpectation::RetireWithMappedValue
            );
            assert_eq!(
                record.second_load_expectation,
                ActiveSatpLoadExpectation::RetireWithMappedValue
            );
            assert_eq!(record.leaf_pte_entry_offset_bytes, None);
            assert!(record.leaf_pte_index_derived_from_virtual_alias_at_runtime);
            assert_eq!(record.invalidator_ack_poll_budget, 64);
            assert_eq!(record.writer_request_poll_budget, 512);
            assert!(record.first_load_precedes_peer_request);
            assert!(record.peer_store_requested_before_target);
            assert!(record.active_translation_mapping);
            assert!(record.local_invalidation_only);
            assert!(!record.remote_shootdown);
            assert_eq!(record.active_supervisor_load_count, 2);
            assert!(record.machine_csr_state_restored);
            assert!(record.generator_waits_are_bounded);
            assert_eq!(record.invalidator_state_helper_registers.len(), 7);
            assert_eq!(record.old_result_register, record.new_result_register);
            assert!(record.observation_results_are_record_only);
            assert!(
                random
                    .register_operand_config
                    .integer_register_is_record_only(record.old_result_register)
            );
            assert_eq!(
                record.svinval_sequence_bracketed,
                record.target_kind.requires_svinval()
            );
            let invalidator =
                &program.harts[record.invalidator_hart_id as usize][record.invalidator_slot];
            let writer = &program.harts[record.writer_hart_id as usize][record.writer_slot];
            assert_eq!(
                invalidator.instruction.sequence_catalog_instruction_name(),
                Some(record.original_typed_invalidation_opcode.as_str())
            );
            assert_eq!(
                writer.instruction.sequence_catalog_instruction_name(),
                Some("sd")
            );
            let invalidator_pre = invalidator
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            let first_load = invalidator_pre
                .iter()
                .position(|line| {
                    line == &format!(
                        "ld x{}, 0(x{})",
                        record.old_result_register, record.invalidator_helper_registers[0]
                    )
                })
                .expect("active old-mapping load");
            let request = invalidator_pre
                .iter()
                .position(|line| line.contains(&record.request_label) && line.starts_with("lla "))
                .expect("request address setup");
            assert!(first_load < request);
            assert!(invalidator.post_instructions.iter().any(
                |instruction| instruction.to_string()
                    == format!(
                        "ld x{}, 0(x{})",
                        record.new_result_register, record.invalidator_helper_registers[0]
                    )
            ));
            assert!(
                invalidator
                    .post_instructions
                    .iter()
                    .any(|instruction| instruction.to_string().starts_with("csrrw x0, satp, "))
            );
            assert!(
                writer
                    .pre_instructions
                    .iter()
                    .any(|instruction| instruction.to_string().starts_with("bnez "))
            );
        }
        assert!(program.plan.generator_loops_are_bounded);

        let mut rejected = empty_program();
        let original = rejected.clone();
        let mut missing_zicsr = capabilities(XLen::X64);
        missing_zicsr.zicsr = false;
        let error = append_bounded_cross_hart_active_satp_protocols_with_rng(
            &mut rejected,
            &random,
            &config,
            missing_zicsr,
            &mut StdRng::seed_from_u64(0x4143_5456_4e4f_4353),
        )
        .expect_err("active SATP requires exact Zicsr");
        assert!(error.to_string().contains("exact Zicsr capability"));
        assert_eq!(rejected, original);

        let mut random_rv32 = RandomConfig::default();
        random_rv32.isa_profile = IsaProfile::rv32();
        let rv32_config = config_for_alias(
            4 * 1024 * 1024,
            vec![CrossHartActiveSatpScenario::ValidToValidRemap],
        );
        let mut rv32 = empty_program();
        append_bounded_cross_hart_active_satp_protocols_with_rng(
            &mut rv32,
            &random_rv32,
            &rv32_config,
            capabilities(XLen::X32),
            &mut StdRng::seed_from_u64(0x4143_5456_5356_3332),
        )
        .expect("complete active Sv32 remap matrix");
        assert!(
            rv32.plan
                .cross_hart_active_satp_protocols
                .iter()
                .all(|record| record.translation_mode == "Sv32"
                    && record.original_typed_writer_opcode == "sw"
                    && record.intermediate_page_table_label.is_none())
        );

        let fault_config = config_for_alias(
            1024 * 1024 * 1024,
            vec![
                CrossHartActiveSatpScenario::ValidToInvalid,
                CrossHartActiveSatpScenario::InvalidToValid,
                CrossHartActiveSatpScenario::ReadableExecutableToExecuteOnly,
                CrossHartActiveSatpScenario::ExecuteOnlyToReadableExecutable,
            ],
        );
        let mut fault_matrix = empty_program();
        append_bounded_cross_hart_active_satp_protocols_with_rng(
            &mut fault_matrix,
            &random,
            &fault_config,
            capabilities(XLen::X64),
            &mut StdRng::seed_from_u64(0x4143_5456_4641_554c),
        )
        .expect("complete active Sv39 valid/invalid transition matrix");
        let scenario_counts = fault_matrix
            .plan
            .cross_hart_active_satp_protocols
            .iter()
            .fold(HashMap::new(), |mut counts, record| {
                *counts.entry(record.scenario).or_insert(0usize) += 1;
                counts
            });
        assert_eq!(scenario_counts.len(), 4);
        assert!(scenario_counts.values().all(|count| *count == 2));
        for record in &fault_matrix.plan.cross_hart_active_satp_protocols {
            match record.scenario {
                CrossHartActiveSatpScenario::ValidToInvalid => {
                    assert_eq!(record.initial_leaf_pte_flag_bits, 0xc7);
                    assert_eq!(record.replacement_leaf_pte_flag_bits, 0);
                    assert_eq!(
                        record.first_load_expectation,
                        ActiveSatpLoadExpectation::RetireWithMappedValue
                    );
                    assert_eq!(
                        record.second_load_expectation,
                        ActiveSatpLoadExpectation::LoadPageFaultAndResume
                    );
                }
                CrossHartActiveSatpScenario::InvalidToValid => {
                    assert_eq!(record.initial_leaf_pte_flag_bits, 0);
                    assert_eq!(record.replacement_leaf_pte_flag_bits, 0xc7);
                    assert_eq!(
                        record.first_load_expectation,
                        ActiveSatpLoadExpectation::LoadPageFaultAndResume
                    );
                    assert_eq!(
                        record.second_load_expectation,
                        ActiveSatpLoadExpectation::RetireWithMappedValue
                    );
                }
                CrossHartActiveSatpScenario::ValidToValidRemap => {
                    panic!("fault transition matrix must not add valid-to-valid")
                }
                CrossHartActiveSatpScenario::ReadableExecutableToExecuteOnly => {
                    assert_eq!(record.initial_leaf_pte_flag_bits, 0xcb);
                    assert_eq!(record.replacement_leaf_pte_flag_bits, 0xc9);
                    assert_eq!(
                        record.first_load_expectation,
                        ActiveSatpLoadExpectation::RetireWithMappedValue
                    );
                    assert_eq!(
                        record.second_load_expectation,
                        ActiveSatpLoadExpectation::LoadPageFaultAndResume
                    );
                }
                CrossHartActiveSatpScenario::ExecuteOnlyToReadableExecutable => {
                    assert_eq!(record.initial_leaf_pte_flag_bits, 0xc9);
                    assert_eq!(record.replacement_leaf_pte_flag_bits, 0xcb);
                    assert_eq!(
                        record.first_load_expectation,
                        ActiveSatpLoadExpectation::LoadPageFaultAndResume
                    );
                    assert_eq!(
                        record.second_load_expectation,
                        ActiveSatpLoadExpectation::RetireWithMappedValue
                    );
                }
                CrossHartActiveSatpScenario::IdentifierReuseRootReassociation => {
                    panic!("fault transition matrix must not add root reassociation")
                }
            }
            assert_eq!(
                record.permission_transition,
                record.scenario.is_permission_transition()
            );
            if record.permission_transition {
                assert_eq!(
                    record.initial_leaf_physical_page_label.as_deref(),
                    Some(record.old_page_label.as_str())
                );
                assert_eq!(
                    record.replacement_leaf_physical_page_label.as_deref(),
                    Some(record.old_page_label.as_str())
                );
                assert!(!record.physical_leaf_target_changed);
            }
        }
    }

    #[test]
    fn active_identifier_reuse_builds_distinct_roots_and_switches_before_original_target() {
        let targets = vec![
            CrossHartActiveSatpTarget::SfenceVma,
            CrossHartActiveSatpTarget::SinvalVma,
            CrossHartActiveSatpTarget::HfenceVvma,
            CrossHartActiveSatpTarget::HinvalVvma,
            CrossHartActiveSatpTarget::HfenceGvma,
            CrossHartActiveSatpTarget::HinvalGvma,
            CrossHartActiveSatpTarget::TwoStageHfenceVvma,
            CrossHartActiveSatpTarget::TwoStageHinvalVvma,
            CrossHartActiveSatpTarget::TwoStageHfenceGvma,
            CrossHartActiveSatpTarget::TwoStageHinvalGvma,
        ];
        for (xlen, alias_offset, asids, vmids, writer_opcode) in [
            (
                XLen::X32,
                4 * 1024 * 1024,
                vec![0, 0x01ff],
                vec![0, 0x007f],
                "sw",
            ),
            (
                XLen::X64,
                1024 * 1024 * 1024,
                vec![0, u16::MAX],
                vec![0, 0x3fff],
                "sd",
            ),
        ] {
            let mut random = RandomConfig::default();
            random.isa_profile = match xlen {
                XLen::X32 => IsaProfile::rv32(),
                XLen::X64 => IsaProfile::rv64(),
            };
            let config = MultihartSequenceConfig {
                interaction_slot_ratio: 0.0,
                correlated_register_slot_ratio: 0.0,
                poll_budget_range: (64, 64),
                cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
                    pair_count: targets.len() * 2,
                    scenarios: vec![CrossHartActiveSatpScenario::IdentifierReuseRootReassociation],
                    targets: targets.clone(),
                    scopes: vec![CrossHartTranslationFenceScope::Identifier],
                    machine_mode_csr_access: true,
                    supervisor_mode_execution: true,
                    writable_shared_page_tables: true,
                    identity_mapped_program_region: true,
                    pte_globalities: vec![CrossHartActivePteGlobality::NonGlobal],
                    asid_values: asids,
                    vmid_values: vmids,
                    remote_shootdown_ipi: None,
                    virtual_alias_offset_bytes: alias_offset,
                }),
                ..MultihartSequenceConfig::default()
            };
            let mut program = MultihartInstructionProgram {
                harts: vec![Vec::new(), Vec::new(), Vec::new(), Vec::new()],
                plan: MultihartSequencePlan {
                    hart_count: 4,
                    interaction_graph: Some(MultihartInteractionGraph::AllPairs),
                    original_slot_counts: vec![0; 4],
                    final_slot_counts: vec![0; 4],
                    shared_base_address_sequence_indices: vec![BTreeSet::new(); 4],
                    protected_sequence_indices: vec![BTreeSet::new(); 4],
                    generator_loops_are_bounded: true,
                    ..MultihartSequencePlan::default()
                },
            };
            append_bounded_cross_hart_active_satp_protocols_with_rng(
                &mut program,
                &random,
                &config,
                MultihartIsaCapabilities {
                    xlen,
                    zicsr: true,
                    zifencei: false,
                    zimop: false,
                    zicfiss: false,
                    supervisor_mode: true,
                    hypervisor_mode: true,
                    svinval: true,
                    zalrsc: false,
                    zaamo: false,
                    za64rs: false,
                    za128rs: false,
                    zawrs: false,
                },
                &mut StdRng::seed_from_u64(match xlen {
                    XLen::X32 => 0x5245_5553_455f_3332,
                    XLen::X64 => 0x5245_5553_455f_3634,
                }),
            )
            .expect("identifier reuse root reassociation matrix");

            assert_eq!(
                program.plan.cross_hart_active_satp_protocols.len(),
                targets.len() * 2
            );
            let target_counts = program.plan.cross_hart_active_satp_protocols.iter().fold(
                HashMap::new(),
                |mut counts, record| {
                    *counts.entry(record.target_kind).or_insert(0usize) += 1;
                    counts
                },
            );
            assert_eq!(target_counts.len(), targets.len());
            assert!(target_counts.values().all(|count| *count == 2));

            for record in &program.plan.cross_hart_active_satp_protocols {
                assert_eq!(
                    record.scenario,
                    CrossHartActiveSatpScenario::IdentifierReuseRootReassociation
                );
                assert_eq!(
                    record.operand_scope,
                    Some(CrossHartTranslationFenceScope::Identifier)
                );
                assert_eq!(record.pte_globality, CrossHartActivePteGlobality::NonGlobal);
                assert!(record.identifier_reuse_root_reassociation);
                assert!(record.root_reassociation_precedes_original_target);
                assert!(record.same_virtual_alias_across_roots);
                assert!(record.distinct_root_page_tables);
                assert_eq!(record.address_register, None);
                assert!(record.identifier_register.is_some());
                assert_eq!(
                    record.recycled_identifier_value,
                    record.target_identifier_value
                );
                assert_eq!(
                    record.replacement_root_page_table_bytes,
                    record.root_page_table_bytes
                );
                let replacement_root = record
                    .replacement_root_page_table_label
                    .as_deref()
                    .expect("root B label");
                assert_ne!(replacement_root, record.root_page_table_label);
                let replacement_leaf = record
                    .replacement_leaf_page_table_label
                    .as_deref()
                    .expect("root B leaf label");
                assert_ne!(replacement_leaf, record.leaf_page_table_label);
                assert_eq!(
                    record.replacement_intermediate_page_table_label.is_some(),
                    xlen == XLen::X64
                );
                assert_eq!(record.original_typed_writer_opcode, writer_opcode);
                assert_eq!(record.initial_leaf_pte_flag_bits & 0xc7, 0xc7);
                assert_eq!(record.replacement_leaf_pte_flag_bits & 0xc7, 0xc7);
                assert_eq!(
                    record.first_load_expectation,
                    ActiveSatpLoadExpectation::RetireWithMappedValue
                );
                assert_eq!(
                    record.second_load_expectation,
                    if record.translation_stage.is_g_stage_target() {
                        ActiveSatpLoadExpectation::RetireWithMappedValueOrLoadGuestPageFaultAndResume
                    } else {
                        ActiveSatpLoadExpectation::RetireWithMappedValueOrLoadPageFaultAndResume
                    }
                );
                assert!(record.physical_leaf_target_changed);
                assert_eq!(
                    record.initial_leaf_physical_page_label.as_deref(),
                    Some(record.old_page_label.as_str())
                );
                assert_eq!(
                    record.replacement_leaf_physical_page_label.as_deref(),
                    Some(record.new_page_label.as_str())
                );

                let invalidator =
                    &program.harts[record.invalidator_hart_id as usize][record.invalidator_slot];
                let writer = &program.harts[record.writer_hart_id as usize][record.writer_slot];
                assert_eq!(
                    invalidator.instruction.sequence_catalog_instruction_name(),
                    Some(record.original_typed_invalidation_opcode.as_str())
                );
                assert_eq!(
                    writer.instruction.sequence_catalog_instruction_name(),
                    Some(writer_opcode)
                );
                assert!(writer.pre_instructions.iter().any(|instruction| {
                    instruction.to_string()
                        == format!(
                            "lla x{}, {replacement_leaf}",
                            record.writer_helper_registers[0]
                        )
                }));

                let pre = invalidator
                    .pre_instructions
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                let final_root_load = pre
                    .iter()
                    .rposition(|line| {
                        line == &format!(
                            "lla x{}, {replacement_root}",
                            record.invalidator_helper_registers[2]
                        )
                    })
                    .expect("root B load immediately before reassociation");
                let root_csr = match record.translation_stage {
                    CrossHartActiveTranslationStage::HostSatp => "satp",
                    CrossHartActiveTranslationStage::VsStage
                    | CrossHartActiveTranslationStage::TwoStageVsStage => "vsatp",
                    CrossHartActiveTranslationStage::GStage
                    | CrossHartActiveTranslationStage::TwoStageGStage => "hgatp",
                };
                let root_switch = pre
                    .iter()
                    .enumerate()
                    .skip(final_root_load)
                    .find_map(|(index, line)| {
                        line.starts_with(&format!("csrrw x0, {root_csr}, "))
                            .then_some(index)
                    })
                    .expect("root B CSR reassociation");
                assert!(final_root_load < root_switch);
                assert!(pre[root_switch + 1..].iter().all(|line| {
                    line != "sfence.vma x0, x0"
                        && line != "hfence.vvma x0, x0"
                        && line != "hfence.gvma x0, x0"
                }));
                assert!(record.generator_waits_are_bounded);
                assert!(record.machine_csr_state_restored);
            }
        }
    }

    #[test]
    fn active_remote_shootdown_uses_ipi_and_one_bounded_target_path_on_both_xlens() {
        let empty_program = || MultihartInstructionProgram {
            harts: vec![Vec::new(), Vec::new()],
            plan: MultihartSequencePlan {
                hart_count: 2,
                interaction_graph: Some(MultihartInteractionGraph::Ring),
                original_slot_counts: vec![0; 2],
                final_slot_counts: vec![0; 2],
                shared_base_address_sequence_indices: vec![BTreeSet::new(); 2],
                protected_sequence_indices: vec![BTreeSet::new(); 2],
                generator_loops_are_bounded: true,
                ..MultihartSequencePlan::default()
            },
        };
        let capabilities = |xlen| MultihartIsaCapabilities {
            xlen,
            zicsr: true,
            zifencei: false,
            zimop: false,
            zicfiss: false,
            supervisor_mode: true,
            hypervisor_mode: false,
            svinval: false,
            zalrsc: false,
            zaamo: false,
            za64rs: false,
            za128rs: false,
            zawrs: false,
        };
        let remote_ipi = CrossHartRemoteShootdownIpiConfig {
            machine_software_interrupt_mmio_base_address: 0x0200_0000,
            machine_software_interrupt_hart_stride_bytes: 4,
            machine_software_interrupt_value: 1,
            writable_machine_software_interrupt_mmio: true,
            machine_software_interrupt_initially_disabled: true,
        };

        for (xlen, alias_offset, writer_opcode, seed) in [
            (XLen::X32, 4 * 1024 * 1024, "sw", 0x4950_495f_5256_3332),
            (XLen::X64, 1024 * 1024 * 1024, "sd", 0x4950_495f_5256_3634),
        ] {
            let mut random = RandomConfig::default();
            random.isa_profile = match xlen {
                XLen::X32 => IsaProfile::rv32(),
                XLen::X64 => IsaProfile::rv64(),
            };
            let asid_values = match xlen {
                XLen::X32 => vec![0, 0x01ff],
                XLen::X64 => vec![0, u16::MAX],
            };
            let config = MultihartSequenceConfig {
                interaction_slot_ratio: 0.0,
                correlated_register_slot_ratio: 0.0,
                poll_budget_range: (64, 64),
                cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
                    pair_count: CrossHartTranslationFenceScope::ALL.len(),
                    scenarios: vec![CrossHartActiveSatpScenario::ValidToValidRemap],
                    targets: vec![CrossHartActiveSatpTarget::SfenceVma],
                    scopes: CrossHartTranslationFenceScope::ALL.to_vec(),
                    machine_mode_csr_access: true,
                    supervisor_mode_execution: true,
                    writable_shared_page_tables: true,
                    identity_mapped_program_region: true,
                    pte_globalities: CrossHartActivePteGlobality::ALL.to_vec(),
                    asid_values: asid_values.clone(),
                    vmid_values: vec![1],
                    remote_shootdown_ipi: Some(remote_ipi.clone()),
                    virtual_alias_offset_bytes: alias_offset,
                }),
                ..MultihartSequenceConfig::default()
            };
            let mut program = empty_program();
            append_bounded_cross_hart_active_satp_protocols_with_rng(
                &mut program,
                &random,
                &config,
                capabilities(xlen),
                &mut StdRng::seed_from_u64(seed),
            )
            .expect("build bounded remote shootdown matrix");

            assert_eq!(program.plan.cross_hart_active_satp_protocols.len(), 4);
            let globality_counts = program.plan.cross_hart_active_satp_protocols.iter().fold(
                HashMap::new(),
                |mut counts, record| {
                    *counts.entry(record.pte_globality).or_insert(0usize) += 1;
                    counts
                },
            );
            assert_eq!(globality_counts.len(), 2);
            assert!(globality_counts.values().all(|count| *count == 2));
            let asid_counts = program.plan.cross_hart_active_satp_protocols.iter().fold(
                HashMap::new(),
                |mut counts, record| {
                    *counts.entry(record.asid).or_insert(0usize) += 1;
                    counts
                },
            );
            assert_eq!(asid_counts.len(), asid_values.len());
            assert!(asid_counts.values().all(|count| *count == 2));
            for record in &program.plan.cross_hart_active_satp_protocols {
                assert!(record.remote_shootdown);
                assert!(!record.local_invalidation_only);
                assert!(record.remote_ipi_bounded_direct_fallback);
                assert_eq!(record.remote_ipi_value, Some(1));
                assert_eq!(record.remote_ipi_poll_budget, Some(512));
                assert_eq!(record.remote_ipi_completion_poll_budget, Some(64));
                assert_eq!(
                    record.remote_ipi_mmio_address,
                    Some(0x0200_0000 + u64::from(record.invalidator_hart_id) * 4)
                );
                assert_eq!(
                    record.remote_ipi_target_acknowledge_label.as_deref(),
                    Some(record.acknowledge_label.as_str())
                );
                assert_eq!(record.original_typed_invalidation_opcode, "sfence.vma");
                assert_eq!(record.original_typed_writer_opcode, writer_opcode);
                assert!(asid_values.contains(&record.asid));
                assert_eq!(record.vmid, 0);
                assert_eq!(
                    record.asid_width_bits,
                    if xlen == XLen::X32 { 9 } else { 16 }
                );
                assert_eq!(
                    record.vmid_width_bits,
                    if xlen == XLen::X32 { 7 } else { 14 }
                );
                assert_eq!(
                    record.target_identifier_value,
                    record
                        .operand_scope
                        .is_some_and(CrossHartTranslationFenceScope::uses_identifier_operand)
                        .then_some(record.asid)
                );
                assert_eq!(
                    record.target_identifier_zero_value_uses_nonzero_register,
                    record.asid == 0
                        && record
                            .operand_scope
                            .is_some_and(CrossHartTranslationFenceScope::uses_identifier_operand)
                );
                assert!(record.generator_waits_are_bounded);
                let expected_leaf_flags = 0xc7 | record.pte_globality.pte_flag_bits();
                assert_eq!(record.initial_leaf_pte_flag_bits, expected_leaf_flags);
                assert_eq!(record.replacement_leaf_pte_flag_bits, expected_leaf_flags);
                assert_eq!(
                    record.initial_leaf_pte_global,
                    record.pte_globality.is_global()
                );
                assert_eq!(
                    record.replacement_leaf_pte_global,
                    record.pte_globality.is_global()
                );
                assert_eq!(
                    record.identifier_scoped_invalidation_excludes_global_mappings,
                    record.pte_globality.is_global()
                        && record
                            .operand_scope
                            .is_some_and(CrossHartTranslationFenceScope::uses_identifier_operand)
                );
                assert_eq!(
                    record.second_load_allows_stale_global_translation,
                    record.identifier_scoped_invalidation_excludes_global_mappings
                );
                assert!(record.physical_leaf_target_changed);

                let invalidator =
                    &program.harts[record.invalidator_hart_id as usize][record.invalidator_slot];
                let writer = &program.harts[record.writer_hart_id as usize][record.writer_slot];
                assert_eq!(
                    invalidator.instruction.sequence_catalog_instruction_name(),
                    Some("sfence.vma")
                );
                assert_eq!(
                    writer.instruction.sequence_catalog_instruction_name(),
                    Some(writer_opcode)
                );
                let pre = invalidator
                    .pre_instructions
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                let post = invalidator
                    .post_instructions
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                let writer_post = writer
                    .post_instructions
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                let handler = record
                    .remote_ipi_handler_label
                    .as_deref()
                    .expect("typed remote handler label");
                let signal = record.invalidator_helper_registers[4];
                let counter = record.invalidator_helper_registers[5];
                assert!(pre.iter().any(|line| line == &format!("{handler}:")));
                assert!(pre.iter().any(|line| {
                    line == &format!("csrrs x0, mie, x{}", record.invalidator_helper_registers[2])
                }));
                assert!(pre.iter().any(|line| line == "mret"));
                assert!(post.iter().any(|line| {
                    line == &format!(
                        "bnez x{signal}, .Lriscv_cross_hart_active_satp_{}_remote_execute",
                        record.pair_index
                    )
                }));
                assert!(
                    post.iter()
                        .any(|line| { line == &format!("addi x{counter}, x{counter}, -1") })
                );
                assert!(post.iter().any(|line| {
                    line == &format!(
                        "bnez x{counter}, .Lriscv_cross_hart_active_satp_{}_remote_target_done",
                        record.pair_index
                    )
                }));
                assert!(writer_post.iter().any(|line| {
                    line == &format!(
                        ".Lriscv_cross_hart_active_satp_{}_writer_send_ipi:",
                        record.pair_index
                    )
                }));
                let completion_wait = record
                    .remote_ipi_writer_completion_wait_label
                    .as_deref()
                    .expect("typed bounded completion wait label");
                assert!(
                    writer_post
                        .iter()
                        .any(|line| line == &format!("{completion_wait}:"))
                );
                assert!(writer_post.iter().any(|line| {
                    line == &format!(
                        "addi x{}, x{}, -1",
                        record.writer_helper_registers[5], record.writer_helper_registers[5]
                    )
                }));
                assert!(writer_post.iter().any(|line| line.starts_with("sw x")));

                let expected_mmio = record.remote_ipi_mmio_address.expect("typed MSIP address");
                assert!(
                    invalidator
                        .pre_instructions
                        .iter()
                        .chain(invalidator.post_instructions.iter())
                        .chain(writer.post_instructions.iter())
                        .any(|instruction| matches!(
                            instruction,
                            RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                                immediate,
                                purpose: LoadImmediatePurpose::Generic,
                                ..
                            }) if immediate.as_i64() as u64 == expected_mmio
                        ))
                );
            }
            assert!(program.plan.generator_loops_are_bounded);
        }

        let mut rv32 = RandomConfig::default();
        rv32.isa_profile = IsaProfile::rv32();
        let invalid_address_config = MultihartSequenceConfig {
            interaction_slot_ratio: 0.0,
            correlated_register_slot_ratio: 0.0,
            poll_budget_range: (64, 64),
            cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
                pair_count: 4,
                scenarios: vec![CrossHartActiveSatpScenario::ValidToValidRemap],
                targets: vec![CrossHartActiveSatpTarget::SfenceVma],
                scopes: CrossHartTranslationFenceScope::ALL.to_vec(),
                machine_mode_csr_access: true,
                supervisor_mode_execution: true,
                writable_shared_page_tables: true,
                identity_mapped_program_region: true,
                pte_globalities: vec![CrossHartActivePteGlobality::NonGlobal],
                asid_values: vec![1],
                vmid_values: vec![1],
                remote_shootdown_ipi: Some(CrossHartRemoteShootdownIpiConfig {
                    machine_software_interrupt_mmio_base_address: 0x1_0000_0000,
                    ..remote_ipi
                }),
                virtual_alias_offset_bytes: 4 * 1024 * 1024,
            }),
            ..MultihartSequenceConfig::default()
        };
        let mut rejected = empty_program();
        let original = rejected.clone();
        let error = append_bounded_cross_hart_active_satp_protocols_with_rng(
            &mut rejected,
            &rv32,
            &invalid_address_config,
            capabilities(XLen::X32),
            &mut StdRng::seed_from_u64(0x4950_495f_4f56_4552),
        )
        .expect_err("RV32 must reject an out-of-width MSIP address");
        assert!(error.to_string().contains("exceeds RV32 address width"));
        assert_eq!(rejected, original);
    }

    #[test]
    fn active_virtual_translation_family_keeps_vs_and_g_stage_contracts_typed() {
        let empty_program = || MultihartInstructionProgram {
            harts: vec![Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            plan: MultihartSequencePlan {
                hart_count: 4,
                interaction_graph: Some(MultihartInteractionGraph::AllPairs),
                original_slot_counts: vec![0; 4],
                final_slot_counts: vec![0; 4],
                shared_base_address_sequence_indices: vec![BTreeSet::new(); 4],
                protected_sequence_indices: vec![BTreeSet::new(); 4],
                generator_loops_are_bounded: true,
                ..MultihartSequencePlan::default()
            },
        };
        let capabilities = |xlen| MultihartIsaCapabilities {
            xlen,
            zicsr: true,
            zifencei: false,
            zimop: false,
            zicfiss: false,
            supervisor_mode: true,
            hypervisor_mode: true,
            svinval: true,
            zalrsc: false,
            zaamo: false,
            za64rs: false,
            za128rs: false,
            zawrs: false,
        };

        for (translation_stage, xlen, alias_offset, writer_opcode, load_opcode, seed) in [
            (
                CrossHartActiveTranslationStage::VsStage,
                XLen::X32,
                4 * 1024 * 1024,
                "sw",
                "lw",
                0x5653_4154_505f_3332,
            ),
            (
                CrossHartActiveTranslationStage::VsStage,
                XLen::X64,
                1024 * 1024 * 1024,
                "sd",
                "ld",
                0x5653_4154_505f_3339,
            ),
            (
                CrossHartActiveTranslationStage::GStage,
                XLen::X32,
                4 * 1024 * 1024,
                "sw",
                "lw",
                0x4741_5450_505f_3332,
            ),
            (
                CrossHartActiveTranslationStage::GStage,
                XLen::X64,
                1024 * 1024 * 1024,
                "sd",
                "ld",
                0x4741_5450_505f_3339,
            ),
            (
                CrossHartActiveTranslationStage::TwoStageVsStage,
                XLen::X32,
                4 * 1024 * 1024,
                "sw",
                "lw",
                0x3256_5354_505f_3332,
            ),
            (
                CrossHartActiveTranslationStage::TwoStageVsStage,
                XLen::X64,
                1024 * 1024 * 1024,
                "sd",
                "ld",
                0x3256_5354_505f_3339,
            ),
            (
                CrossHartActiveTranslationStage::TwoStageGStage,
                XLen::X32,
                4 * 1024 * 1024,
                "sw",
                "lw",
                0x3247_5354_505f_3332,
            ),
            (
                CrossHartActiveTranslationStage::TwoStageGStage,
                XLen::X64,
                1024 * 1024 * 1024,
                "sd",
                "ld",
                0x3247_5354_505f_3339,
            ),
        ] {
            let mut random = RandomConfig::default();
            random.isa_profile = match xlen {
                XLen::X32 => IsaProfile::rv32(),
                XLen::X64 => IsaProfile::rv64(),
            };
            let (asid_values, vmid_values) = match xlen {
                XLen::X32 => (vec![0, 1, 0x01ff], vec![0, 1, 0x007f]),
                XLen::X64 => (vec![0, 1, u16::MAX], vec![0, 1, 0x3fff]),
            };
            let active_targets = match translation_stage {
                CrossHartActiveTranslationStage::VsStage => {
                    CrossHartActiveSatpTarget::VS_STAGE_ALL.to_vec()
                }
                CrossHartActiveTranslationStage::GStage => {
                    CrossHartActiveSatpTarget::G_STAGE_ALL.to_vec()
                }
                CrossHartActiveTranslationStage::TwoStageVsStage => {
                    CrossHartActiveSatpTarget::TWO_STAGE_VS_ALL.to_vec()
                }
                CrossHartActiveTranslationStage::TwoStageGStage => {
                    CrossHartActiveSatpTarget::TWO_STAGE_G_ALL.to_vec()
                }
                CrossHartActiveTranslationStage::HostSatp => unreachable!(),
            };
            let config = MultihartSequenceConfig {
                interaction_slot_ratio: 0.0,
                correlated_register_slot_ratio: 0.0,
                poll_budget_range: (64, 64),
                cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
                    pair_count: 12,
                    scenarios: vec![
                        CrossHartActiveSatpScenario::ValidToInvalid,
                        CrossHartActiveSatpScenario::InvalidToValid,
                        CrossHartActiveSatpScenario::ReadableExecutableToExecuteOnly,
                        CrossHartActiveSatpScenario::ExecuteOnlyToReadableExecutable,
                    ],
                    targets: active_targets,
                    scopes: CrossHartTranslationFenceScope::ALL.to_vec(),
                    machine_mode_csr_access: true,
                    supervisor_mode_execution: true,
                    writable_shared_page_tables: true,
                    identity_mapped_program_region: true,
                    pte_globalities: CrossHartActivePteGlobality::ALL.to_vec(),
                    asid_values: asid_values.clone(),
                    vmid_values: vmid_values.clone(),
                    remote_shootdown_ipi: None,
                    virtual_alias_offset_bytes: alias_offset,
                }),
                ..MultihartSequenceConfig::default()
            };
            let mut program = empty_program();
            append_bounded_cross_hart_active_satp_protocols_with_rng(
                &mut program,
                &random,
                &config,
                capabilities(xlen),
                &mut StdRng::seed_from_u64(seed),
            )
            .expect("complete active virtual-translation fault-transition matrix");

            assert_eq!(program.plan.cross_hart_active_satp_protocols.len(), 12);
            let target_counts = program.plan.cross_hart_active_satp_protocols.iter().fold(
                HashMap::new(),
                |mut counts, record| {
                    *counts.entry(record.target_kind).or_insert(0usize) += 1;
                    counts
                },
            );
            assert_eq!(target_counts.len(), 2);
            assert!(target_counts.values().all(|count| *count == 6));
            let scenario_counts = program.plan.cross_hart_active_satp_protocols.iter().fold(
                HashMap::new(),
                |mut counts, record| {
                    *counts.entry(record.scenario).or_insert(0usize) += 1;
                    counts
                },
            );
            assert_eq!(scenario_counts.len(), 4);
            assert!(scenario_counts.values().all(|count| *count == 3));
            let globality_counts = program.plan.cross_hart_active_satp_protocols.iter().fold(
                HashMap::new(),
                |mut counts, record| {
                    *counts.entry(record.pte_globality).or_insert(0usize) += 1;
                    counts
                },
            );
            assert_eq!(globality_counts.len(), 2);
            assert!(globality_counts.values().all(|count| *count == 6));
            let scope_counts = program
                .plan
                .cross_hart_active_satp_protocols
                .iter()
                .filter_map(|record| record.operand_scope)
                .fold(HashMap::new(), |mut counts, scope| {
                    *counts.entry(scope).or_insert(0usize) += 1;
                    counts
                });
            assert_eq!(scope_counts.len(), 4);
            assert!(scope_counts.values().all(|count| *count == 3));

            let asid_counts = program
                .plan
                .cross_hart_active_satp_protocols
                .iter()
                .filter(|_| translation_stage.uses_asid())
                .fold(HashMap::new(), |mut counts, record| {
                    *counts.entry(record.asid).or_insert(0usize) += 1;
                    counts
                });
            if translation_stage.uses_asid() {
                assert_eq!(asid_counts.len(), asid_values.len());
                assert!(asid_counts.values().all(|count| *count == 4));
            }
            let vmid_counts = program
                .plan
                .cross_hart_active_satp_protocols
                .iter()
                .filter(|_| translation_stage.uses_vmid())
                .fold(HashMap::new(), |mut counts, record| {
                    *counts.entry(record.vmid).or_insert(0usize) += 1;
                    counts
                });
            if translation_stage.uses_vmid() {
                assert_eq!(vmid_counts.len(), vmid_values.len());
                assert!(vmid_counts.values().all(|count| *count == 4));
            }

            for record in &program.plan.cross_hart_active_satp_protocols {
                assert_eq!(record.translation_stage, translation_stage);
                assert!(record.virtualized_execution);
                assert_eq!(
                    record.two_stage_translation,
                    translation_stage.uses_two_stage_translation()
                );
                assert_eq!(
                    record.hgatp_bare_during_observation,
                    translation_stage == CrossHartActiveTranslationStage::VsStage
                );
                assert_eq!(
                    record.vsatp_bare_during_observation,
                    translation_stage == CrossHartActiveTranslationStage::GStage
                );
                assert_eq!(
                    record.translation_mode,
                    match (translation_stage.is_g_stage_target(), xlen) {
                        (false, XLen::X32) => "Sv32",
                        (false, XLen::X64) => "Sv39",
                        (true, XLen::X32) => "Sv32x4",
                        (true, XLen::X64) => "Sv39x4",
                    }
                );
                assert_eq!(
                    record.root_page_table_bytes,
                    if translation_stage.is_g_stage_target() {
                        16 * 1024
                    } else {
                        4 * 1024
                    }
                );
                if translation_stage.uses_asid() {
                    assert!(asid_values.contains(&record.asid));
                } else {
                    assert_eq!(record.asid, 0);
                }
                if translation_stage.uses_vmid() {
                    assert!(vmid_values.contains(&record.vmid));
                } else {
                    assert_eq!(record.vmid, 0);
                }
                assert_eq!(
                    record.asid_width_bits,
                    if xlen == XLen::X32 { 9 } else { 16 }
                );
                assert_eq!(
                    record.vmid_width_bits,
                    if xlen == XLen::X32 { 7 } else { 14 }
                );
                let expected_identifier = record.operand_scope.and_then(|scope| {
                    scope.uses_identifier_operand().then_some(
                        if translation_stage.is_g_stage_target() {
                            record.vmid
                        } else {
                            record.asid
                        },
                    )
                });
                assert_eq!(record.target_identifier_value, expected_identifier);
                assert_eq!(
                    record.target_identifier_zero_value_uses_nonzero_register,
                    expected_identifier == Some(0)
                );
                assert_eq!(
                    record.guest_physical_address_operand_shift,
                    if translation_stage.is_g_stage_target() {
                        2
                    } else {
                        0
                    }
                );
                let expected_scalar_mode = if xlen == XLen::X32 { "Sv32" } else { "Sv39" };
                let expected_g_mode = if xlen == XLen::X32 {
                    "Sv32x4"
                } else {
                    "Sv39x4"
                };
                assert_eq!(
                    record.vs_stage_translation_mode.as_deref(),
                    if translation_stage.uses_asid() {
                        Some(expected_scalar_mode)
                    } else {
                        None
                    }
                );
                assert_eq!(
                    record.g_stage_translation_mode.as_deref(),
                    if translation_stage.uses_vmid() {
                        Some(expected_g_mode)
                    } else {
                        None
                    }
                );
                assert_eq!(
                    record.vs_root_page_table_bytes,
                    if translation_stage.uses_asid() {
                        4 * 1024
                    } else {
                        0
                    }
                );
                assert_eq!(
                    record.g_root_page_table_bytes,
                    if translation_stage.uses_vmid() {
                        16 * 1024
                    } else {
                        0
                    }
                );
                assert_eq!(
                    record.vs_root_page_table_label.is_some(),
                    translation_stage.uses_asid()
                );
                assert_eq!(
                    record.g_root_page_table_label.is_some(),
                    translation_stage.uses_vmid()
                );
                assert_eq!(record.original_typed_writer_opcode, writer_opcode);
                let expected_valid_leaf_flags = (if translation_stage.is_g_stage_target() {
                    0xd7
                } else {
                    0xc7
                }) | record.pte_globality.pte_flag_bits();
                let expected_readable_executable_flags = (if translation_stage.is_g_stage_target() {
                    0xdb
                } else {
                    0xcb
                }) | record.pte_globality.pte_flag_bits();
                let expected_execute_only_flags = (if translation_stage.is_g_stage_target() {
                    0xd9
                } else {
                    0xc9
                }) | record.pte_globality.pte_flag_bits();
                match record.scenario {
                    CrossHartActiveSatpScenario::ValidToInvalid => {
                        assert_eq!(record.initial_leaf_pte_flag_bits, expected_valid_leaf_flags);
                        assert_eq!(record.replacement_leaf_pte_flag_bits, 0);
                        assert_eq!(
                            record.initial_leaf_pte_global,
                            record.pte_globality.is_global()
                        );
                        assert!(!record.replacement_leaf_pte_global);
                    }
                    CrossHartActiveSatpScenario::InvalidToValid => {
                        assert_eq!(record.initial_leaf_pte_flag_bits, 0);
                        assert_eq!(
                            record.replacement_leaf_pte_flag_bits,
                            expected_valid_leaf_flags
                        );
                        assert!(!record.initial_leaf_pte_global);
                        assert_eq!(
                            record.replacement_leaf_pte_global,
                            record.pte_globality.is_global()
                        );
                    }
                    CrossHartActiveSatpScenario::ValidToValidRemap => unreachable!(),
                    CrossHartActiveSatpScenario::IdentifierReuseRootReassociation => {
                        unreachable!()
                    }
                    CrossHartActiveSatpScenario::ReadableExecutableToExecuteOnly => {
                        assert_eq!(
                            record.initial_leaf_pte_flag_bits,
                            expected_readable_executable_flags
                        );
                        assert_eq!(
                            record.replacement_leaf_pte_flag_bits,
                            expected_execute_only_flags
                        );
                        assert_eq!(
                            record.initial_leaf_pte_global,
                            record.pte_globality.is_global()
                        );
                        assert_eq!(
                            record.replacement_leaf_pte_global,
                            record.pte_globality.is_global()
                        );
                    }
                    CrossHartActiveSatpScenario::ExecuteOnlyToReadableExecutable => {
                        assert_eq!(
                            record.initial_leaf_pte_flag_bits,
                            expected_execute_only_flags
                        );
                        assert_eq!(
                            record.replacement_leaf_pte_flag_bits,
                            expected_readable_executable_flags
                        );
                        assert_eq!(
                            record.initial_leaf_pte_global,
                            record.pte_globality.is_global()
                        );
                        assert_eq!(
                            record.replacement_leaf_pte_global,
                            record.pte_globality.is_global()
                        );
                    }
                }
                assert_eq!(record.invalidator_state_helper_registers.len(), 14);
                assert_eq!(
                    record.permission_transition,
                    record.scenario.is_permission_transition()
                );
                if record.permission_transition {
                    assert_eq!(
                        record.initial_leaf_physical_page_label.as_deref(),
                        Some(record.old_page_label.as_str())
                    );
                    assert_eq!(
                        record.replacement_leaf_physical_page_label.as_deref(),
                        Some(record.old_page_label.as_str())
                    );
                    assert!(!record.physical_leaf_target_changed);
                }
                assert!(record.active_translation_mapping);
                assert!(record.local_invalidation_only);
                assert!(!record.remote_shootdown);
                assert_eq!(
                    record.svinval_sequence_bracketed,
                    matches!(
                        record.target_kind,
                        CrossHartActiveSatpTarget::HinvalVvma
                            | CrossHartActiveSatpTarget::HinvalGvma
                            | CrossHartActiveSatpTarget::TwoStageHinvalVvma
                            | CrossHartActiveSatpTarget::TwoStageHinvalGvma
                    )
                );
                let fault_expectation = if translation_stage.is_g_stage_target() {
                    ActiveSatpLoadExpectation::LoadGuestPageFaultAndResume
                } else {
                    ActiveSatpLoadExpectation::LoadPageFaultAndResume
                };
                let relaxed_global_fault_expectation = if translation_stage.is_g_stage_target() {
                    ActiveSatpLoadExpectation::RetireWithMappedValueOrLoadGuestPageFaultAndResume
                } else {
                    ActiveSatpLoadExpectation::RetireWithMappedValueOrLoadPageFaultAndResume
                };
                assert_eq!(
                    record.identifier_scoped_invalidation_excludes_global_mappings,
                    record.pte_globality.is_global()
                        && record
                            .operand_scope
                            .is_some_and(CrossHartTranslationFenceScope::uses_identifier_operand)
                );
                match record.scenario {
                    CrossHartActiveSatpScenario::ValidToInvalid => {
                        assert_eq!(
                            record.first_load_expectation,
                            ActiveSatpLoadExpectation::RetireWithMappedValue
                        );
                        assert_eq!(
                            record.second_load_expectation,
                            if record.second_load_allows_stale_global_translation {
                                relaxed_global_fault_expectation
                            } else {
                                fault_expectation
                            }
                        );
                        assert_eq!(
                            record.second_load_allows_stale_global_translation,
                            record.identifier_scoped_invalidation_excludes_global_mappings
                        );
                    }
                    CrossHartActiveSatpScenario::InvalidToValid => {
                        assert_eq!(record.first_load_expectation, fault_expectation);
                        assert_eq!(
                            record.second_load_expectation,
                            ActiveSatpLoadExpectation::RetireWithMappedValue
                        );
                        assert!(!record.second_load_allows_stale_global_translation);
                    }
                    CrossHartActiveSatpScenario::ValidToValidRemap => unreachable!(),
                    CrossHartActiveSatpScenario::IdentifierReuseRootReassociation => {
                        unreachable!()
                    }
                    CrossHartActiveSatpScenario::ReadableExecutableToExecuteOnly => {
                        assert_eq!(
                            record.first_load_expectation,
                            ActiveSatpLoadExpectation::RetireWithMappedValue
                        );
                        assert_eq!(
                            record.second_load_expectation,
                            if record.second_load_allows_stale_global_translation {
                                relaxed_global_fault_expectation
                            } else {
                                fault_expectation
                            }
                        );
                        assert_eq!(
                            record.second_load_allows_stale_global_translation,
                            record.identifier_scoped_invalidation_excludes_global_mappings
                        );
                    }
                    CrossHartActiveSatpScenario::ExecuteOnlyToReadableExecutable => {
                        assert_eq!(record.first_load_expectation, fault_expectation);
                        assert_eq!(
                            record.second_load_expectation,
                            if record.second_load_allows_stale_global_translation {
                                relaxed_global_fault_expectation
                            } else {
                                ActiveSatpLoadExpectation::RetireWithMappedValue
                            }
                        );
                        assert_eq!(
                            record.second_load_allows_stale_global_translation,
                            record.identifier_scoped_invalidation_excludes_global_mappings
                        );
                    }
                }
                let invalidator =
                    &program.harts[record.invalidator_hart_id as usize][record.invalidator_slot];
                assert_eq!(
                    invalidator.instruction.sequence_catalog_instruction_name(),
                    Some(record.original_typed_invalidation_opcode.as_str())
                );
                let pre = invalidator
                    .pre_instructions
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                for csr in [
                    "hstatus", "vsatp", "hgatp", "sepc", "mtval2", "mtinst", "vsstatus",
                ] {
                    assert!(
                        pre.iter()
                            .any(|line| line.starts_with("csrrs ") && line.contains(csr)),
                        "missing saved {csr}: {pre:?}"
                    );
                }
                for instruction in [
                    "csrrw x0, satp, x0",
                    "hfence.gvma x0, x0",
                    "hfence.vvma x0, x0",
                    "sret",
                ] {
                    assert!(pre.iter().any(|line| line == instruction));
                }
                let active_csr = if translation_stage.is_g_stage_target() {
                    "hgatp"
                } else {
                    "vsatp"
                };
                let bare_csr = if translation_stage.is_g_stage_target() {
                    "vsatp"
                } else {
                    "hgatp"
                };
                if translation_stage.uses_two_stage_translation() {
                    for csr in ["vsatp", "hgatp"] {
                        assert!(pre.iter().any(|line| {
                            line.starts_with(&format!("csrrw x0, {csr}, x"))
                                && line != &format!("csrrw x0, {csr}, x0")
                        }));
                    }
                    assert!(
                        !pre.iter()
                            .any(|line| line == &format!("csrrw x0, {bare_csr}, x0"))
                    );
                } else {
                    assert!(
                        pre.iter()
                            .any(|line| line == &format!("csrrw x0, {bare_csr}, x0"))
                    );
                }
                assert!(pre.iter().any(|line| {
                    line.starts_with(&format!("csrrw x0, {active_csr}, x"))
                        && line != &format!("csrrw x0, {active_csr}, x0")
                }));
                if record.address_register.is_some() {
                    let address_setup = if translation_stage.is_g_stage_target() {
                        format!(
                            "srli x{}, x{}, 2",
                            record.invalidator_helper_registers[6],
                            record.invalidator_helper_registers[0]
                        )
                    } else {
                        format!(
                            "addi x{}, x{}, 0",
                            record.invalidator_helper_registers[6],
                            record.invalidator_helper_registers[0]
                        )
                    };
                    assert!(pre.iter().any(|line| line == &address_setup));
                }
                assert!(pre.iter().any(|line| {
                    line == &format!(
                        "{load_opcode} x{}, 0(x{})",
                        record.old_result_register, record.invalidator_helper_registers[0]
                    )
                }));
                let post = invalidator
                    .post_instructions
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                assert!(post.iter().any(|line| line == "sret"));
                for csr in [
                    "vsatp", "hgatp", "mtinst", "mtval2", "sepc", "hstatus", "vsstatus",
                ] {
                    assert!(
                        post.iter()
                            .any(|line| line.starts_with("csrrw x0, ") && line.contains(csr)),
                        "missing restore {csr}: {post:?}"
                    );
                }
            }

            let mut rejected = empty_program();
            let original = rejected.clone();
            let mut missing_h = capabilities(xlen);
            missing_h.hypervisor_mode = false;
            let error = append_bounded_cross_hart_active_satp_protocols_with_rng(
                &mut rejected,
                &random,
                &config,
                missing_h,
                &mut StdRng::seed_from_u64(seed ^ 0x4e4f_5f48),
            )
            .expect_err("active virtual-translation matrix requires exact H");
            assert!(error.to_string().contains("exact H capability"));
            assert_eq!(rejected, original);
        }

        for (xlen, asid_values, vmid_values, expected) in [
            (XLen::X32, vec![0x0200], vec![1], "ASID value 512"),
            (XLen::X32, vec![1], vec![0x0080], "VMID value 128"),
            (XLen::X64, vec![1], vec![0x4000], "VMID value 16384"),
        ] {
            let mut random = RandomConfig::default();
            random.isa_profile = match xlen {
                XLen::X32 => IsaProfile::rv32(),
                XLen::X64 => IsaProfile::rv64(),
            };
            let config = MultihartSequenceConfig {
                interaction_slot_ratio: 0.0,
                correlated_register_slot_ratio: 0.0,
                poll_budget_range: (64, 64),
                cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
                    pair_count: CrossHartTranslationFenceScope::ALL.len(),
                    scenarios: vec![CrossHartActiveSatpScenario::ValidToValidRemap],
                    targets: vec![CrossHartActiveSatpTarget::TwoStageHfenceVvma],
                    scopes: CrossHartTranslationFenceScope::ALL.to_vec(),
                    machine_mode_csr_access: true,
                    supervisor_mode_execution: true,
                    writable_shared_page_tables: true,
                    identity_mapped_program_region: true,
                    pte_globalities: vec![CrossHartActivePteGlobality::NonGlobal],
                    asid_values,
                    vmid_values,
                    remote_shootdown_ipi: None,
                    virtual_alias_offset_bytes: match xlen {
                        XLen::X32 => 4 * 1024 * 1024,
                        XLen::X64 => 1024 * 1024 * 1024,
                    },
                }),
                ..MultihartSequenceConfig::default()
            };
            let mut rejected = empty_program();
            let original = rejected.clone();
            let error = append_bounded_cross_hart_active_satp_protocols_with_rng(
                &mut rejected,
                &random,
                &config,
                capabilities(xlen),
                &mut StdRng::seed_from_u64(0x4153_4944_564d_4944 ^ u64::from(xlen.bits())),
            )
            .expect_err("out-of-width active translation identifiers must be rejected");
            assert!(error.to_string().contains(expected), "{error}");
            assert!(error.to_string().contains("will not clamp"), "{error}");
            assert_eq!(
                rejected, original,
                "identifier rejection must leave the program transactionally unchanged"
            );
        }
    }

    #[test]
    fn cross_hart_zawrs_family_records_every_reservation_and_handshake_domain() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_slot_ratio = 0.0;
        multihart.correlated_register_slot_ratio = 0.0;
        multihart.poll_budget_range = (9, 9);
        multihart.cross_hart_zawrs_config = Some(CrossHartZawrsConfig {
            pair_count: CrossHartZawrsScenario::ALL.len(),
            scenarios: CrossHartZawrsScenario::ALL.to_vec(),
        });
        let waits = (0..CrossHartZawrsScenario::ALL.len())
            .map(|_| {
                InstructionSequence::new(
                    RiscvInstruction::decode_asm_with_context("wrs.sto", IsaDecodeContext::RV64)
                        .expect("decode typed WRS.STO"),
                )
            })
            .collect::<Vec<_>>();
        let writers = (0..CrossHartZawrsScenario::ALL.len())
            .map(|index| memory_sequence("sw x8, 0(x5)", 0x8080 + index as u64 * 8))
            .collect::<Vec<_>>();
        let mut program = build_multihart_instruction_program_with_rng(
            vec![waits, writers],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x5a41_5752_535f_414c),
        )
        .expect("base family streams");

        append_bounded_cross_hart_zawrs_protocols_with_rng(
            &mut program,
            &random,
            &multihart,
            MultihartIsaCapabilities {
                xlen: XLen::X64,
                zicsr: false,
                zifencei: false,
                zimop: false,
                zicfiss: false,
                supervisor_mode: false,
                hypervisor_mode: false,
                svinval: false,
                zalrsc: true,
                zaamo: false,
                za64rs: false,
                za128rs: false,
                zawrs: true,
            },
            &mut StdRng::seed_from_u64(0x5a41_5752_535f_4d58),
        )
        .expect("complete bounded Zawrs family");

        assert_eq!(
            program.plan.cross_hart_zawrs_protocols.len(),
            CrossHartZawrsScenario::ALL.len()
        );
        let by_scenario = program
            .plan
            .cross_hart_zawrs_protocols
            .iter()
            .map(|record| (record.scenario, record))
            .collect::<HashMap<_, _>>();
        assert_eq!(by_scenario.len(), CrossHartZawrsScenario::ALL.len());

        let no_reservation = by_scenario[&CrossHartZawrsScenario::NoReservationShortTimeout];
        assert_eq!(
            no_reservation.reservation_state_before_wait,
            CrossHartZawrsReservationState::NotEstablished
        );
        let no_reservation_victim =
            &program.harts[no_reservation.victim_hart_id as usize][no_reservation.wait_slot];
        assert!(
            no_reservation_victim
                .pre_instructions
                .iter()
                .all(|instruction| !instruction.to_string().starts_with("lr.w "))
        );

        let invalidated = by_scenario[&CrossHartZawrsScenario::ReservationAlreadyInvalidated];
        assert_eq!(
            invalidated.reservation_state_before_wait,
            CrossHartZawrsReservationState::InvalidatedBeforeWait
        );
        let invalidated_victim =
            &program.harts[invalidated.victim_hart_id as usize][invalidated.wait_slot];
        assert!(
            invalidated_victim
                .pre_instructions
                .iter()
                .any(|instruction| instruction.to_string().starts_with("sc.w x0, x0"))
        );

        let ready = by_scenario[&CrossHartZawrsScenario::ExternalStoreAfterReady];
        assert!(ready.ready_address.is_some());
        assert!(ready.acknowledge_address.is_some());
        assert_ne!(ready.ready_address, ready.acknowledge_address);
        assert_eq!(ready.delay_budget, 0);
        assert_eq!(ready.handshake_poll_budget, 9);
        let ready_victim = &program.harts[ready.victim_hart_id as usize][ready.wait_slot];
        let ready_writer = &program.harts[ready.writer_hart_id as usize][ready.writer_slot];
        assert!(
            ready_victim
                .post_instructions
                .iter()
                .any(|instruction| instruction.to_string().starts_with("bnez "))
        );
        assert!(
            ready_writer
                .pre_instructions
                .iter()
                .any(|instruction| instruction.to_string().starts_with("bnez "))
        );
        assert!(
            ready_writer
                .post_instructions
                .iter()
                .any(|instruction| instruction.to_string().starts_with("sw "))
        );
        assert!(program.plan.generator_loops_are_bounded);
    }

    #[test]
    fn hotspot_scenario_never_reuses_a_slot_or_falls_back_to_plain_loads() {
        let (random, multihart) = hotspot_config(MultihartHotspotScenario::ManyAtomicWriters, 3);
        let error = build_multihart_instruction_program_with_rng(
            (0..3)
                .map(|hart_id| vec![memory_sequence("lw x8, 0(x5)", 0x8080 + hart_id * 0x100)])
                .collect(),
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4e4f_484f_5453_504f),
        )
        .expect_err("plain loads cannot implement an atomic-writer hotspot");
        assert!(error.to_string().contains("no target slot was reused"));
        assert!(error.to_string().contains("no unconfigured scenario"));
    }

    #[test]
    fn hotspot_rendezvous_is_n_way_bounded_and_preserves_every_target() {
        let (random, mut multihart) = hotspot_config(MultihartHotspotScenario::ManyPlainWriters, 4);
        multihart.poll_budget_range = (5, 5);
        multihart
            .hotspot_config
            .as_mut()
            .expect("hotspot config")
            .target_epoch_count_range = (4, 4);
        let requested = [
            "sw x8, 0(x5)",
            "sw x9, 0(x5)",
            "sw x10, 0(x5)",
            "sw x11, 0(x5)",
        ];
        let mut rng = StdRng::seed_from_u64(0x4e57_4159_484f_5453);
        let mut program = build_multihart_instruction_program_with_rng(
            four_hart_memory_program(requested),
            &random,
            &multihart,
            &mut rng,
        )
        .expect("four-hart hotspot");
        append_bounded_hotspot_rendezvous_with_rng(&mut program, &random, &multihart, &mut rng)
            .expect("bounded four-way hotspot launch");

        assert_eq!(program.plan.hotspot_rendezvous.len(), 1);
        let rendezvous = &program.plan.hotspot_rendezvous[0];
        assert_eq!(rendezvous.poll_budget, 5);
        assert_eq!(rendezvous.target_epoch_count, 4);
        assert_eq!(rendezvous.members.len(), 4);
        assert_eq!(
            rendezvous
                .members
                .iter()
                .map(|member| member.hart_id)
                .collect::<HashSet<_>>(),
            HashSet::from([0, 1, 2, 3])
        );
        for (hart_id, target) in requested.into_iter().enumerate() {
            assert_eq!(program.harts[hart_id][0].instruction.to_string(), target);
        }
        let prefixes = program
            .harts
            .iter()
            .flat_map(|hart| &hart[0].pre_instructions)
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        assert!(prefixes.iter().any(
            |line| line.starts_with(".Lriscv_hotspot_launch_") && line.ends_with("_ready_h0:")
        ));
        assert!(
            prefixes
                .iter()
                .any(|line| line.starts_with("li x") && line.ends_with(", 5"))
        );
        assert!(prefixes.iter().all(|line| {
            !(line.starts_with("j .Lriscv_hotspot_launch_") && line.contains("_wait_h"))
        }));
        for hart in &program.harts {
            let sequence = &hart[0];
            assert!(sequence.pre_instructions.iter().any(|instruction| {
                instruction
                    .to_string()
                    .starts_with(".Lriscv_hotspot_epoch_")
            }));
            assert!(sequence.pre_instructions.iter().any(|instruction| {
                instruction.to_string().starts_with("li x")
                    && instruction.to_string().ends_with(", 4")
            }));
            assert!(sequence.post_instructions.iter().any(|instruction| {
                instruction.to_string().starts_with("addi x")
                    && instruction.to_string().ends_with(", -1")
            }));
            assert!(sequence.post_instructions.iter().any(|instruction| {
                instruction.to_string().starts_with("bnez x")
                    && instruction.to_string().contains(".Lriscv_hotspot_epoch_")
            }));
        }
        assert!(program.plan.generator_loops_are_bounded);
    }

    #[test]
    fn failed_hotspot_rendezvous_is_transactional() {
        let (mut random, multihart) = hotspot_config(MultihartHotspotScenario::ManyPlainWriters, 3);
        random.register_operand_config.integer_register_number_range = (8, 11);
        let mut rng = StdRng::seed_from_u64(0x4853_545f_5458_4e4c);
        let mut program = build_multihart_instruction_program_with_rng(
            four_hart_memory_program([
                "sw x8, 0(x5)",
                "sw x8, 0(x5)",
                "sw x8, 0(x5)",
                "lw x8, 0(x5)",
            ]),
            &random,
            &multihart,
            &mut rng,
        )
        .expect("three-hart hotspot");
        let original = program.clone();
        let error =
            append_bounded_hotspot_rendezvous_with_rng(&mut program, &random, &multihart, &mut rng)
                .expect_err("only three unused comparable helpers remain on each member");
        assert!(
            error
                .to_string()
                .contains("four comparable helper registers")
        );
        assert_eq!(program, original, "failed N-way planning must be atomic");
    }

    #[test]
    fn writer_pressure_preference_selects_store_store_before_load_load() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameCacheLine]);
        multihart.interaction_slot_ratio = 0.5;
        multihart.memory_interaction_scenarios = vec![
            MultihartMemoryInteractionScenario::PlainLoadLoad,
            MultihartMemoryInteractionScenario::PlainStoreStore,
        ];
        multihart.prefer_writer_pressure = true;
        let program = build_multihart_instruction_program_with_rng(
            vec![
                vec![
                    memory_sequence("lw x8, 0(x5)", 0x8080),
                    memory_sequence("sw x9, 0(x5)", 0x8088),
                ],
                vec![
                    memory_sequence("lw x10, 0(x5)", 0x8880),
                    memory_sequence("sw x11, 0(x5)", 0x8888),
                ],
            ],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x5752_4954_4552_5052),
        )
        .expect("writer-pressure pair");
        let memory_pair = program
            .plan
            .coupled_slots
            .iter()
            .find(|pair| pair.memory_addresses_related)
            .expect("memory pair");
        assert_eq!(
            memory_pair.memory_scenario,
            Some(MultihartMemoryInteractionScenario::PlainStoreStore)
        );
        assert_eq!(
            memory_pair.address_topology,
            Some(MultihartAddressTopology::SameCacheLine)
        );
    }

    #[test]
    fn same_address_rejects_a_source_that_would_misalign_a_wider_atomic_target() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.memory_interaction_scenarios =
            vec![MultihartMemoryInteractionScenario::AtomicWithPlainStore];
        let error = build_multihart_instruction_program_with_rng_and_constraints(
            vec![
                vec![memory_sequence("sw x8, 0(x5)", 0x8084)],
                vec![memory_sequence("amoadd.d x9, x10, (x6)", 0x8880)],
            ],
            &random,
            &multihart,
            InstructionStreamGenerationConstraints::default(),
            &mut StdRng::seed_from_u64(0x4154_4f4d_414c_4947),
        )
        .expect_err("8-byte atomic target must not be relocated to a 4-byte-only alignment");
        assert!(error.to_string().contains("no target was dropped"));
    }

    #[test]
    fn cache_topologies_use_the_configured_block_size() {
        for block_size in [32u32, 64, 128] {
            let range = (0x8000, 0x81ff);
            let same = target_effective_address(
                0x8080,
                4,
                4,
                4,
                MultihartAddressTopology::SameCacheLine,
                range,
                Some(block_size),
            )
            .expect("same configured cache block");
            let different = target_effective_address(
                0x8080,
                4,
                4,
                4,
                MultihartAddressTopology::DifferentCacheLine,
                range,
                Some(block_size),
            )
            .expect("different configured cache block");
            let mask = !(u64::from(block_size) - 1);
            assert_eq!(same & mask, 0x8080 & mask, "block={block_size}");
            assert_ne!(same, 0x8080);
            assert_ne!(different & mask, 0x8080 & mask, "block={block_size}");
            assert_eq!(same % 4, 0);
            assert_eq!(different % 4, 0);
        }
    }

    #[test]
    fn cache_topology_requires_an_explicit_cache_block_contract() {
        let (mut random, multihart) = config(vec![MultihartAddressTopology::SameCacheLine]);
        random.memory_access_config.cache_block_size_bytes = None;
        let error = build_multihart_instruction_program_with_rng(
            vec![
                vec![memory_sequence("sw x8, 0(x5)", 0x8080)],
                vec![memory_sequence("lw x9, 0(x6)", 0x8880)],
            ],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4341_4348_454e_4f4e),
        )
        .expect_err("cache topology without a block-size contract");
        assert!(error.to_string().contains("cache_block_size_bytes"));
    }

    #[test]
    fn directed_memory_scenarios_preserve_opcodes_and_record_typed_classes() {
        use MultihartMemoryAccessClass as Class;
        use MultihartMemoryInteractionScenario as Scenario;

        let cases = [
            (
                Scenario::PlainLoadLoad,
                "lw x8, 0(x5)",
                "lb x9, 0(x6)",
                Class::PlainLoad,
                Class::PlainLoad,
            ),
            (
                Scenario::PlainStoreStore,
                "sw x8, 0(x5)",
                "sb x9, 0(x6)",
                Class::PlainStore,
                Class::PlainStore,
            ),
            (
                Scenario::PlainLoadStore,
                "lw x8, 0(x5)",
                "sw x9, 0(x6)",
                Class::PlainLoad,
                Class::PlainStore,
            ),
            (
                Scenario::AtomicAtomic,
                "amoadd.w x8, x9, (x5)",
                "amocas.w x10, x11, (x6)",
                Class::AtomicRmw,
                Class::CompareAndSwap,
            ),
            (
                Scenario::AtomicWithPlainLoad,
                "amoadd.w x8, x9, (x5)",
                "lw x10, 0(x6)",
                Class::AtomicRmw,
                Class::PlainLoad,
            ),
            (
                Scenario::AtomicWithPlainStore,
                "amoadd.w x8, x9, (x5)",
                "sw x10, 0(x6)",
                Class::AtomicRmw,
                Class::PlainStore,
            ),
            (
                Scenario::CasWithPlainLoad,
                "amocas.w x8, x9, (x5)",
                "lw x10, 0(x6)",
                Class::CompareAndSwap,
                Class::PlainLoad,
            ),
            (
                Scenario::CasWithPlainStore,
                "amocas.w x8, x9, (x5)",
                "sw x10, 0(x6)",
                Class::CompareAndSwap,
                Class::PlainStore,
            ),
            (
                Scenario::AcquireRelease,
                "lb.aq x8, (x5)",
                "sb.rl x9, (x6)",
                Class::AcquireLoad,
                Class::ReleaseStore,
            ),
            (
                Scenario::PrefetchWithStore,
                "prefetch.r 0(x5)",
                "sw x9, 0(x6)",
                Class::PrefetchHint,
                Class::PlainStore,
            ),
        ];
        for (index, (scenario, left_asm, right_asm, left_class, right_class)) in
            cases.into_iter().enumerate()
        {
            let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
            multihart.memory_interaction_scenarios = vec![scenario];
            let program = build_multihart_instruction_program_with_rng(
                vec![
                    vec![memory_sequence(left_asm, 0x8080)],
                    vec![memory_sequence(right_asm, 0x8880)],
                ],
                &random,
                &multihart,
                &mut StdRng::seed_from_u64(0x5343_454e_4152_4900 | index as u64),
            )
            .unwrap_or_else(|error| panic!("{scenario:?}: {error}"));
            let coupled = &program.plan.coupled_slots[0];
            assert_eq!(coupled.memory_scenario, Some(scenario));
            assert_eq!(coupled.hart_a_memory_class, Some(left_class));
            assert_eq!(coupled.hart_b_memory_class, Some(right_class));
            assert_eq!(program.harts[0][0].instruction.to_string(), left_asm);
            assert_eq!(program.harts[1][0].instruction.to_string(), right_asm);
            assert_eq!(
                program.plan.realized_memory_scenario_counts.get(&scenario),
                Some(&1)
            );
        }
    }

    #[test]
    fn directed_scenario_domain_never_falls_back_to_an_unconfigured_pair() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.memory_interaction_scenarios =
            vec![MultihartMemoryInteractionScenario::AtomicAtomic];
        let error = build_multihart_instruction_program_with_rng(
            vec![
                vec![memory_sequence("sw x8, 0(x5)", 0x8080)],
                vec![memory_sequence("lw x9, 0(x6)", 0x8880)],
            ],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0x4e4f_4641_4c4c_424b),
        )
        .expect_err("plain pair must not replace a requested atomic pair");
        assert!(error.to_string().contains("AtomicAtomic"));
        assert!(error.to_string().contains("no target was dropped"));
    }

    #[test]
    fn four_hart_ring_distributes_coupled_targets_across_every_hart() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_graphs = vec![MultihartInteractionGraph::Ring];
        multihart.coupled_target_rendezvous_ratio = 1.0;
        multihart.poll_budget_range = (5, 5);
        let harts = (0..4)
            .map(|hart_id| {
                (0..4)
                    .map(|slot| {
                        memory_sequence(
                            "sw x8, 0(x5)",
                            0x8080 + (hart_id * 0x100 + slot * 8) as u64,
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let mut rng = StdRng::seed_from_u64(0x4e48_4152_545f_524e);
        let mut program =
            build_multihart_instruction_program_with_rng(harts, &random, &multihart, &mut rng)
                .expect("four-hart ring plan");
        append_bounded_coupled_target_rendezvous_with_rng(
            &mut program,
            &random,
            &multihart,
            &mut rng,
        )
        .expect("four-hart rendezvous");

        assert_eq!(program.plan.hart_count, 4);
        assert_eq!(
            program.plan.interaction_graph,
            Some(MultihartInteractionGraph::Ring)
        );
        assert_eq!(program.harts.len(), 4);
        assert_eq!(program.plan.coupled_slots.len(), 8);
        assert_eq!(
            program
                .plan
                .realized_memory_scenario_counts
                .get(&MultihartMemoryInteractionScenario::PlainStoreStore),
            Some(&8)
        );
        assert_eq!(program.plan.coupled_target_rendezvous.len(), 8);
        let participating = program
            .plan
            .coupled_slots
            .iter()
            .flat_map(|pair| [pair.hart_a_id, pair.hart_b_id])
            .collect::<HashSet<_>>();
        assert_eq!(participating, HashSet::from([0, 1, 2, 3]));
        assert!(
            program
                .plan
                .protected_sequence_indices
                .iter()
                .all(|slots| !slots.is_empty())
        );
        assert!(
            program
                .plan
                .coupled_target_rendezvous
                .iter()
                .all(|record| record.poll_budget == 5)
        );
    }

    #[test]
    fn disjoint_pairs_is_a_finite_even_hart_control_domain() {
        let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        multihart.interaction_graphs = vec![MultihartInteractionGraph::DisjointPairs];
        multihart.interaction_slot_ratio = 1.0;
        multihart.shared_address_ratio = 1.0;
        multihart.memory_interaction_scenarios =
            vec![MultihartMemoryInteractionScenario::PlainStoreStore];
        let harts = (0..4)
            .map(|hart_id| {
                vec![memory_sequence(
                    "sw x8, 0(x5)",
                    0x8080 + (hart_id * 0x100) as u64,
                )]
            })
            .collect::<Vec<_>>();
        let program = build_multihart_instruction_program_with_rng(
            harts,
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0xd15a_5041_4952),
        )
        .expect("even disjoint-pair plan");
        assert_eq!(
            program.plan.interaction_graph,
            Some(MultihartInteractionGraph::DisjointPairs)
        );
        assert_eq!(program.plan.interaction_graph_edges.len(), 2);
        assert!(program.plan.validate_execution_contracts().is_ok());
        let participating = program
            .plan
            .coupled_slots
            .iter()
            .flat_map(|pair| [pair.hart_a_id, pair.hart_b_id])
            .collect::<HashSet<_>>();
        assert_eq!(participating, HashSet::from([0, 1, 2, 3]));

        let odd_harts = (0..3)
            .map(|hart_id| {
                vec![memory_sequence(
                    "sw x8, 0(x5)",
                    0x8080 + (hart_id * 0x100) as u64,
                )]
            })
            .collect::<Vec<_>>();
        let error = build_multihart_instruction_program_with_rng(
            odd_harts,
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(0xd15a_0dd),
        )
        .expect_err("odd disjoint-pair domain must be rejected");
        assert!(error.to_string().contains("even hart count"));
    }

    #[test]
    fn every_interaction_graph_is_unique_connected_and_covers_every_hart() {
        for hart_count in 2..=8 {
            for graph in MultihartInteractionGraph::ALL {
                let edges = interaction_graph_edges(
                    hart_count,
                    graph,
                    &mut StdRng::seed_from_u64(0x4752_4150_485f_0000 | hart_count as u64),
                );
                assert!(edges.iter().all(|(left, right)| left < right));
                assert_eq!(
                    edges.iter().copied().collect::<HashSet<_>>().len(),
                    edges.len()
                );

                let expected_edges = match graph {
                    MultihartInteractionGraph::Path => hart_count - 1,
                    MultihartInteractionGraph::Ring if hart_count == 2 => 1,
                    MultihartInteractionGraph::Ring => hart_count,
                    MultihartInteractionGraph::Star
                    | MultihartInteractionGraph::RandomConnected => hart_count - 1,
                    MultihartInteractionGraph::Bipartite => {
                        let left_count = hart_count.div_ceil(2);
                        left_count * (hart_count - left_count)
                    }
                    MultihartInteractionGraph::AllPairs => hart_count * (hart_count - 1) / 2,
                    MultihartInteractionGraph::Tree
                    | MultihartInteractionGraph::TwoClusterBridge => hart_count - 1,
                    MultihartInteractionGraph::Mesh => {
                        let rows = (hart_count as f64).sqrt().floor() as usize;
                        let rows = rows.max(1);
                        let columns = hart_count.div_ceil(rows);
                        (0..hart_count)
                            .map(|hart| {
                                let row = hart / columns;
                                let column = hart % columns;
                                usize::from(column + 1 < columns && hart + 1 < hart_count)
                                    + usize::from(row + 1 < rows && hart + columns < hart_count)
                            })
                            .sum()
                    }
                    MultihartInteractionGraph::DisjointPairs => unreachable!(
                        "disjoint pairs is intentionally outside the connected default graph domain"
                    ),
                };
                assert_eq!(edges.len(), expected_edges, "{graph:?}, N={hart_count}");

                let mut reached = HashSet::from([0usize]);
                loop {
                    let before = reached.len();
                    for &(left, right) in &edges {
                        if reached.contains(&left) {
                            reached.insert(right);
                        }
                        if reached.contains(&right) {
                            reached.insert(left);
                        }
                    }
                    if reached.len() == before {
                        break;
                    }
                }
                assert_eq!(
                    reached,
                    (0..hart_count).collect::<HashSet<_>>(),
                    "{graph:?}, N={hart_count}"
                );
            }
        }
    }

    #[test]
    fn extended_path_graph_is_available_without_changing_default_graph_domain() {
        assert!(!MultihartInteractionGraph::ALL.contains(&MultihartInteractionGraph::Path));
        assert!(MultihartInteractionGraph::EXTENDED.contains(&MultihartInteractionGraph::Path));
        for hart_count in 2..=8 {
            let edges = interaction_graph_edges(
                hart_count,
                MultihartInteractionGraph::Path,
                &mut StdRng::seed_from_u64(hart_count as u64),
            );
            assert_eq!(edges.len(), hart_count - 1);
            let mut edges = edges;
            edges.sort_unstable();
            assert_eq!(
                edges,
                (0..hart_count - 1)
                    .map(|hart| (hart, hart + 1))
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn extended_disjoint_pairs_graph_is_even_only_and_keeps_default_domain_stable() {
        assert!(
            !MultihartInteractionGraph::ALL.contains(&MultihartInteractionGraph::DisjointPairs)
        );
        assert!(
            MultihartInteractionGraph::EXTENDED.contains(&MultihartInteractionGraph::DisjointPairs)
        );
        for hart_count in [2usize, 4, 6, 8] {
            let edges = interaction_graph_edges(
                hart_count,
                MultihartInteractionGraph::DisjointPairs,
                &mut StdRng::seed_from_u64(0xd15a_0000 | hart_count as u64),
            );
            assert_eq!(edges.len(), hart_count / 2);
            assert_eq!(
                edges.into_iter().collect::<HashSet<_>>(),
                (0..hart_count)
                    .step_by(2)
                    .map(|hart| (hart, hart + 1))
                    .collect::<HashSet<_>>()
            );
        }
        assert!(MultihartInteractionGraph::DisjointPairs.requires_even_hart_count());
        assert!(
            interaction_graph_edges(
                3,
                MultihartInteractionGraph::DisjointPairs,
                &mut StdRng::seed_from_u64(3),
            )
            .is_empty()
        );
    }

    #[test]
    fn hart_local_correlation_preserves_zero_and_record_only_register_roles() {
        let random = RandomConfig::default();
        let left = InstructionSequence::new(
            RiscvInstruction::decode_asm_with_context("add x8, x9, x10", IsaDecodeContext::RV64)
                .expect("left integer instruction"),
        );
        let right = InstructionSequence::new(
            RiscvInstruction::decode_asm_with_context("add x11, x7, x0", IsaDecodeContext::RV64)
                .expect("right integer instruction"),
        );
        let correlated = attempt_register_correlation(&left, &right, &random)
            .expect("ordinary destination can be correlated");
        let operands = correlated.instruction.register_operands();

        assert!(operands.iter().any(|operand| {
            operand.register.bank == RegisterBank::Integer && operand.register.physical_number == 7
        }));
        assert!(operands.iter().any(|operand| {
            operand.register.bank == RegisterBank::Integer && operand.register.physical_number == 0
        }));
        assert!(operands.iter().any(|operand| {
            operand.register.bank == RegisterBank::Integer
                && matches!(operand.register.physical_number, 8..=10)
        }));
    }

    #[test]
    fn stream_constraints_align_effective_addresses_before_coupling() {
        let (random, _) = config(MultihartAddressTopology::ALL.to_vec());
        let mut ordinary = vec![memory_sequence("sw x8, 3(x5)", 0x8080)];
        apply_instruction_stream_generation_constraints(
            &mut ordinary,
            &random,
            InstructionStreamGenerationConstraints {
                required_memory_alignment_bytes: Some(16),
            },
        )
        .expect("explicit target alignment");
        assert_eq!(first_effective_address(&ordinary[0]).unwrap().0, 0x8080);

        let mut atomic = vec![memory_sequence("amoadd.w x8, x9, (x5)", 0x8082)];
        apply_instruction_stream_generation_constraints(
            &mut atomic,
            &random,
            InstructionStreamGenerationConstraints::default(),
        )
        .expect("atomic natural alignment");
        assert_eq!(first_effective_address(&atomic[0]).unwrap().0, 0x8080);
    }

    #[test]
    fn invalid_stream_alignment_is_rejected_without_clamping() {
        let (random, _) = config(MultihartAddressTopology::ALL.to_vec());
        let mut sequences = vec![memory_sequence("sw x8, 0(x5)", 0x8080)];
        let error = apply_instruction_stream_generation_constraints(
            &mut sequences,
            &random,
            InstructionStreamGenerationConstraints {
                required_memory_alignment_bytes: Some(3),
            },
        )
        .expect_err("non-power-of-two alignment must fail");
        assert!(error.to_string().contains("power of two"));
    }

    #[test]
    fn invalid_domains_fail_instead_of_clamping_or_falling_back() {
        let (random, mut multihart) = config(Vec::new());
        multihart.interaction_slot_ratio = 1.0;
        let error = build_multihart_instruction_program_with_rng(
            vec![
                vec![memory_sequence("sw x8, 0(x5)", 0x8080)],
                vec![memory_sequence("lw x9, 0(x6)", 0x8880)],
            ],
            &random,
            &multihart,
            &mut StdRng::seed_from_u64(2),
        )
        .expect_err("empty requested topology domain must fail");
        assert!(error.to_string().contains("address_topologies"));
    }

    #[test]
    fn coupled_targets_receive_reproducible_bounded_rendezvous_capsules() {
        let generate = || {
            let (random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
            multihart.coupled_target_rendezvous_ratio = 1.0;
            multihart.poll_budget_range = (3, 3);
            let mut rng = StdRng::seed_from_u64(0x5245_4e44_455a_564f);
            let mut program = build_multihart_instruction_program_with_rng(
                vec![
                    vec![memory_sequence("sw x8, 0(x5)", 0x8080)],
                    vec![memory_sequence("lw x9, 0(x6)", 0x8880)],
                ],
                &random,
                &multihart,
                &mut rng,
            )
            .expect("same-address pair");
            append_bounded_coupled_target_rendezvous_with_rng(
                &mut program,
                &random,
                &multihart,
                &mut rng,
            )
            .expect("bounded target rendezvous");
            program
        };

        let program = generate();
        assert_eq!(program, generate(), "same seed must reproduce every helper");
        assert_eq!(program.plan.coupled_target_rendezvous.len(), 1);
        let record = &program.plan.coupled_target_rendezvous[0];
        assert_eq!(record.pair_index, 0);
        assert_eq!(record.poll_budget, 3);
        assert_eq!(program.harts[0][0].instruction.to_string(), "sw x8, 0(x5)");
        assert_eq!(program.harts[1][0].instruction.to_string(), "lw x9, 0(x6)");
        let lines = program
            .harts
            .iter()
            .flatten()
            .flat_map(|sequence| sequence.pre_instructions.iter().map(ToString::to_string))
            .collect::<Vec<_>>();
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with(".Lriscv_coupled_launch_")
                    && line.ends_with("_wait_h0:"))
        );
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with(".Lriscv_coupled_launch_")
                    && line.ends_with("_wait_h1:"))
        );
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("li x") && line.ends_with(", 3"))
        );
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("addi x") && line.ends_with(", -1"))
        );
        assert!(lines.iter().all(|line| {
            !(line.starts_with("j .Lriscv_coupled_launch_") && line.contains("_wait_h"))
        }));
        assert!(program.plan.generator_loops_are_bounded);
    }

    #[test]
    fn failed_target_rendezvous_does_not_commit_partial_capsules() {
        let (mut random, mut multihart) = config(vec![MultihartAddressTopology::SameAddress]);
        random.register_operand_config.integer_register_number_range = (8, 11);
        multihart.coupled_target_rendezvous_ratio = 1.0;
        let mut rng = StdRng::seed_from_u64(0x5458_4e5f_5245_4e44);
        let mut program = build_multihart_instruction_program_with_rng(
            vec![
                vec![memory_sequence("sw x8, 0(x5)", 0x8080)],
                vec![memory_sequence("lw x9, 0(x6)", 0x8880)],
            ],
            &random,
            &multihart,
            &mut rng,
        )
        .expect("same-address pair");
        let original = program.clone();
        let error = append_bounded_coupled_target_rendezvous_with_rng(
            &mut program,
            &random,
            &multihart,
            &mut rng,
        )
        .expect_err("only three unused ordinary registers remain on hart 0");
        assert!(
            error
                .to_string()
                .contains("four comparable helper registers")
        );
        assert_eq!(program, original, "failed planning must be transactional");
    }

    #[test]
    fn initialization_rendezvous_has_finite_poll_fallthrough_on_every_hart() {
        let random = RandomConfig::default();
        let harts = build_bounded_multihart_initialization_boundary(&random, 4, 17, 9)
            .expect("bounded rendezvous");
        assert_eq!(harts.len(), 4);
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
        assert!(rendered.iter().all(|hart| {
            hart.iter()
                .any(|line| line.starts_with("bnez x10, .Lriscv_multihart_"))
        }));
    }

    #[test]
    fn every_cross_hart_lr_sc_wait_and_retry_has_a_finite_budget() {
        let random = RandomConfig::default();
        let config = MultihartSequenceConfig {
            interaction_slot_ratio: 0.0,
            correlated_register_slot_ratio: 0.0,
            cross_hart_lr_sc_scenarios: vec![
                CrossHartLrScScenario::ExternalStoreForcesFailure,
                CrossHartLrScScenario::ExternalAmoForcesFailure,
                CrossHartLrScScenario::ExternalStoreConditionalForcesFailure,
            ],
            cross_hart_lr_sc_pair_count: 4,
            lr_sc_reservation_set_strategy: Some(LrScReservationSetStrategy::ExactAccess),
            poll_budget_range: (3, 3),
            ..MultihartSequenceConfig::default()
        };
        let mut program = MultihartInstructionProgram {
            harts: vec![Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            plan: MultihartSequencePlan {
                hart_count: 4,
                interaction_graph: Some(MultihartInteractionGraph::Ring),
                original_slot_counts: vec![0, 0, 0, 0],
                final_slot_counts: vec![0, 0, 0, 0],
                shared_base_address_sequence_indices: vec![BTreeSet::new(); 4],
                protected_sequence_indices: vec![BTreeSet::new(); 4],
                generator_loops_are_bounded: true,
                ..MultihartSequencePlan::default()
            },
        };
        append_bounded_cross_hart_lr_sc_protocols_with_rng(
            &mut program,
            &random,
            &config,
            MultihartIsaCapabilities {
                xlen: XLen::X64,
                zicsr: false,
                zifencei: false,
                zimop: false,
                zicfiss: false,
                supervisor_mode: false,
                hypervisor_mode: false,
                svinval: false,
                zalrsc: true,
                zaamo: true,
                za64rs: false,
                za128rs: false,
                zawrs: false,
            },
            &mut StdRng::seed_from_u64(0x4c52_5343),
        )
        .expect("bounded LR/SC protocols");

        assert_eq!(program.plan.cross_hart_lr_sc_protocols.len(), 4);
        let participating_harts = program
            .plan
            .cross_hart_lr_sc_protocols
            .iter()
            .flat_map(|record| [record.victim_hart_id, record.aggressor_hart_id])
            .collect::<HashSet<_>>();
        assert_eq!(participating_harts, HashSet::from([0, 1, 2, 3]));
        assert!(program.plan.generator_loops_are_bounded);
        assert!(
            program
                .plan
                .cross_hart_lr_sc_protocols
                .iter()
                .all(|record| record.poll_budget == 3)
        );
        let lines = program
            .harts
            .iter()
            .flatten()
            .flat_map(|sequence| {
                sequence
                    .pre_instructions
                    .iter()
                    .chain(std::iter::once(&sequence.instruction))
                    .chain(sequence.post_instructions.iter())
                    .map(ToString::to_string)
            })
            .collect::<Vec<_>>();
        assert!(lines.iter().all(|line| {
            !(line.starts_with("j .Lriscv_cross_hart_lr_sc_")
                && (line.contains("_wait") || line.contains("_retry")))
        }));
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("li x") && line.ends_with(", 3"))
        );
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("addi x") && line.ends_with(", -1"))
        );
    }

    #[test]
    fn cross_hart_lr_sc_progress_and_mixed_width_domains_are_typed_and_bounded() {
        let random = RandomConfig::default();
        let scenarios = CrossHartLrScScenario::ALL_PROGRESS_AND_WIDTH.to_vec();
        let config = MultihartSequenceConfig {
            interaction_slot_ratio: 0.0,
            correlated_register_slot_ratio: 0.0,
            cross_hart_lr_sc_pair_count: scenarios.len(),
            cross_hart_lr_sc_scenarios: scenarios,
            lr_sc_reservation_set_strategy: Some(LrScReservationSetStrategy::ExactAccess),
            poll_budget_range: (5, 5),
            ..MultihartSequenceConfig::default()
        };
        let empty_program = || MultihartInstructionProgram {
            harts: vec![Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            plan: MultihartSequencePlan {
                hart_count: 4,
                interaction_graph: Some(MultihartInteractionGraph::AllPairs),
                original_slot_counts: vec![0; 4],
                final_slot_counts: vec![0; 4],
                shared_base_address_sequence_indices: vec![BTreeSet::new(); 4],
                protected_sequence_indices: vec![BTreeSet::new(); 4],
                generator_loops_are_bounded: true,
                ..MultihartSequencePlan::default()
            },
        };
        let mut program = empty_program();
        append_bounded_cross_hart_lr_sc_protocols_with_rng(
            &mut program,
            &random,
            &config,
            MultihartIsaCapabilities {
                xlen: XLen::X64,
                zicsr: false,
                zifencei: false,
                zimop: false,
                zicfiss: false,
                supervisor_mode: false,
                hypervisor_mode: false,
                svinval: false,
                zalrsc: true,
                zaamo: true,
                za64rs: false,
                za128rs: false,
                zawrs: false,
            },
            &mut StdRng::seed_from_u64(0x4c52_5343_5052_4f47),
        )
        .expect("RV64 progress and mixed-width protocols");

        let by_scenario = program
            .plan
            .cross_hart_lr_sc_protocols
            .iter()
            .map(|record| (record.scenario, record))
            .collect::<HashMap<_, _>>();
        assert_eq!(
            by_scenario.len(),
            CrossHartLrScScenario::ALL_PROGRESS_AND_WIDTH.len()
        );
        for scenario in [
            CrossHartLrScScenario::ExternalMixedWidthStoreForcesFailure,
            CrossHartLrScScenario::ExternalMixedWidthAmoForcesFailure,
        ] {
            let record = by_scenario[&scenario];
            assert_ne!(
                record.victim_access_width_bytes,
                record.writer_access_width_bytes
            );
            assert_eq!(
                [
                    record.victim_access_width_bytes,
                    record.writer_access_width_bytes
                ]
                .into_iter()
                .collect::<HashSet<_>>(),
                HashSet::from([4, 8])
            );
            assert_eq!(record.writer_interference_count, 1);
            assert_eq!(
                record.expected_sc_policy,
                CrossHartScPolicy::SingleAttemptRecordOnly
            );
        }
        let stopped = by_scenario[&CrossHartLrScScenario::ExternalStoreThenFiniteRetry];
        assert!(stopped.writer_stops_before_victim_retry);
        assert_eq!(stopped.writer_interference_count, 1);
        assert_eq!(stopped.victim_retry_budget, 5);
        assert_eq!(
            stopped.expected_sc_policy,
            CrossHartScPolicy::FiniteRetryRecordOnly
        );
        let no_writer = by_scenario[&CrossHartLrScScenario::NoExternalWriterFiniteRetry];
        assert_eq!(no_writer.writer_interference_count, 0);
        assert_eq!(no_writer.aggressor_mnemonic, "fence rw, rw");
        assert_eq!(no_writer.victim_retry_budget, 5);
        assert!(program.plan.generator_loops_are_bounded);

        for record in program.plan.cross_hart_lr_sc_protocols.iter() {
            assert_eq!(record.access_width_bytes, record.victim_access_width_bytes);
            assert_eq!(record.victim_helper_registers.len(), 7);
            assert_eq!(record.aggressor_helper_registers.len(), 7);
            let all_lines = program.harts[record.victim_hart_id as usize][record.victim_slot]
                .pre_instructions
                .iter()
                .chain(std::iter::once(
                    &program.harts[record.victim_hart_id as usize][record.victim_slot].instruction,
                ))
                .chain(
                    program.harts[record.victim_hart_id as usize][record.victim_slot]
                        .post_instructions
                        .iter(),
                )
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            assert!(
                all_lines
                    .iter()
                    .any(|line| line == &format!("{}:", record.request_label))
            );
        }

        let mut rv32_program = empty_program();
        let original = rv32_program.clone();
        let error = append_bounded_cross_hart_lr_sc_protocols_with_rng(
            &mut rv32_program,
            &random,
            &config,
            MultihartIsaCapabilities {
                xlen: XLen::X32,
                zicsr: false,
                zifencei: false,
                zimop: false,
                zicfiss: false,
                supervisor_mode: false,
                hypervisor_mode: false,
                svinval: false,
                zalrsc: true,
                zaamo: true,
                za64rs: false,
                za128rs: false,
                zawrs: false,
            },
            &mut StdRng::seed_from_u64(0x4c52_5343_3332_4d58),
        )
        .expect_err("mixed-width LR/SC pressure is RV64-only");
        assert!(error.to_string().contains("require RV64"));
        assert_eq!(rv32_program, original);
    }
}
