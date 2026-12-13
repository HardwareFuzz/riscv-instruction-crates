//! Actual effects and seals of one complete paired instance.

use riscv_instruction_types::{
    FragmentHartSealRecord, FragmentInstructionRole, FragmentPollRecord,
};

use super::emitter::{LocalAccess, LocalEffect, SceneEmissionSpan, SyncPoint};
use super::resource::{ByteSet, RegSet, ResourceCfg};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntryRequirements {
    pub defined_registers: Vec<RegSet>,
    pub initialized_bytes: ByteSet,
    pub stable_regions: ByteSet,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FragmentEffects {
    pub register_reads: Vec<RegSet>,
    pub normal_register_writes: Vec<RegSet>,
    /// Relocatable address scratch is record-only, but never protocol TEMP.
    pub address_register_writes: Vec<RegSet>,
    pub temp_clobbers: Vec<RegSet>,
    pub memory_reads: Vec<ByteSet>,
    pub memory_writes: Vec<ByteSet>,
    pub invariant_writes: Vec<ByteSet>,
    pub resources: ResourceCfg,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PairFragment {
    pub instance_id: u64,
    pub kind: riscv_instruction_types::FragmentKind,
    pub variant: String,
    pub code: Vec<Vec<crate::RiscvInstruction>>,
    pub local_effects: Vec<Vec<LocalEffect>>,
    pub local_accesses: Vec<Vec<LocalAccess>>,
    pub entry_requirements: EntryRequirements,
    pub effects: FragmentEffects,
    pub traceable_counts: Vec<usize>,
    pub control_words: Vec<u32>,
    pub ready_words: [u32; 2],
    pub done_words: [u32; 2],
    pub protected_windows: Vec<super::resource::ByteRange>,
    pub poll_sites: Vec<PollSite>,
    pub internal_joins: Vec<Vec<SyncPoint>>,
    pub seals: Vec<FragmentHartSealRecord>,
    pub instruction_roles: Vec<Vec<FragmentInstructionRole>>,
    /// Emitted slot ranges recorded at emission time, per hart. This includes
    /// internal evidence boundaries that are not logical protocol stages.
    pub scene_spans: Vec<Vec<SceneEmissionSpan>>,
    pub polls: Vec<FragmentPollRecord>,
    pub retries: Vec<riscv_instruction_types::FragmentRetryRecord>,
    pub system: Option<riscv_instruction_types::FragmentSystemRecord>,
    /// Actual RNG streams opened by the builder, in call order.
    pub random_streams: Option<Vec<riscv_instruction_types::FragmentRandomStreamRecord>>,
}

impl PairFragment {
    pub fn has_internal_join(&self) -> bool {
        self.internal_joins.iter().any(|joins| joins.len() > 2)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollSite {
    pub hart: u32,
    pub offset: u64,
    pub width_bytes: u8,
    pub published_value: u64,
}
