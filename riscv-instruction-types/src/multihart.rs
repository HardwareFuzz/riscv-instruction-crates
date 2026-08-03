use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{
    CrossHartLrScScenario, InstructionSequence, LrScReservationSetStrategy,
    MultihartAddressTopology, MultihartInteractionKind, XLen,
};

/// Exact ISA/property capabilities supplied by the caller for architecture
/// helpers that are not ordinary random targets.  These flags are validated;
/// the instruction crate never turns one on to make a scenario buildable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartIsaCapabilities {
    pub xlen: XLen,
    pub zalrsc: bool,
    pub zaamo: bool,
    pub za64rs: bool,
    pub za128rs: bool,
}

/// One pair of slots that the instruction generator deliberately related.
/// Slot numbers refer to the final, block-scheduled streams returned in
/// [`MultihartInstructionProgram`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartCoupledSlot {
    pub hart0_slot: usize,
    pub hart1_slot: usize,
    pub interaction_kind: MultihartInteractionKind,
    pub address_topology: Option<MultihartAddressTopology>,
    pub register_numbers_correlated: bool,
    pub memory_addresses_related: bool,
}

/// Stable description of one generated cross-hart LR/SC invalidation
/// protocol.  The executable instructions live in the corresponding slots;
/// this record makes the relationship reportable without parsing assembly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartLrScProtocolRecord {
    pub pair_index: usize,
    pub scenario: CrossHartLrScScenario,
    pub reservation_set_strategy: Option<LrScReservationSetStrategy>,
    pub writer_address_offset: u16,
    pub hart0_slot: usize,
    pub hart1_slot: usize,
    pub access_width_bytes: u16,
    pub victim_mnemonic: String,
    pub aggressor_mnemonic: String,
    pub poll_budget: u32,
}

/// Machine-readable plan produced together with the instruction streams.
///
/// A consumer uses `shared_base_address_sequence_indices` only to relocate
/// those `BaseAddress` setup pseudos onto a shared object.  It must not infer
/// sharing by looking for equal register numbers across harts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MultihartSequencePlan {
    pub hart_count: u32,
    pub original_slot_counts: Vec<usize>,
    pub final_slot_counts: Vec<usize>,
    pub target_interaction_count: usize,
    pub realized_shared_memory_count: usize,
    pub realized_false_sharing_count: usize,
    pub realized_disjoint_control_count: usize,
    pub realized_correlated_register_count: usize,
    pub coupled_slots: Vec<MultihartCoupledSlot>,
    pub cross_hart_lr_sc_protocols: Vec<CrossHartLrScProtocolRecord>,
    pub shared_base_address_sequence_indices: Vec<BTreeSet<usize>>,
    /// Slots that downstream register-dependency rewriting must leave intact.
    pub protected_sequence_indices: Vec<BTreeSet<usize>>,
    /// True only when every generator-owned polling/retry loop has an explicit
    /// local countdown and a finite fallthrough path.
    pub generator_loops_are_bounded: bool,
}

impl MultihartSequencePlan {
    pub fn shared_sequence_indices(&self, hart_id: usize) -> &BTreeSet<usize> {
        self.shared_base_address_sequence_indices
            .get(hart_id)
            .unwrap_or_else(|| {
                static EMPTY: std::sync::LazyLock<BTreeSet<usize>> =
                    std::sync::LazyLock::new(BTreeSet::new);
                &EMPTY
            })
    }

    pub fn protected_sequence_indices(&self, hart_id: usize) -> &BTreeSet<usize> {
        self.protected_sequence_indices
            .get(hart_id)
            .unwrap_or_else(|| {
                static EMPTY: std::sync::LazyLock<BTreeSet<usize>> =
                    std::sync::LazyLock::new(BTreeSet::new);
                &EMPTY
            })
    }
}

/// Complete provider-neutral multi-hart workload produced by the instruction
/// crate.  Harness-specific startup, trap plumbing, ELF layout, and final
/// `tohost` ownership are intentionally not represented here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartInstructionProgram<T> {
    pub harts: Vec<Vec<InstructionSequence<T>>>,
    pub plan: MultihartSequencePlan,
}

impl<T> MultihartInstructionProgram<T> {
    pub fn hart(&self, hart_id: usize) -> Option<&[InstructionSequence<T>]> {
        self.harts.get(hart_id).map(Vec::as_slice)
    }

    pub fn into_harts(self) -> Vec<Vec<InstructionSequence<T>>> {
        self.harts
    }
}
