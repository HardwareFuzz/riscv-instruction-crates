//! Persisted contracts for sealed, jointly permuted dual-hart fragments.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    MultihartAliasRelation, MultihartMemoryObject, MultihartMemoryOwnership, MultihartPmaDomain,
    XLen,
};

/// The single symbol-relative, ordinary-RAM object used by sealed fragments.
pub const FRAGMENT_DATA_SYMBOL: &str = ".Lriscv_fragment_data";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FragmentKind {
    Reg,
    PrivateMem,
    SharedRead,
    StableUpdate,
    OrderedShared,
}

impl FragmentKind {
    pub const ALL: [Self; 5] = [
        Self::Reg,
        Self::PrivateMem,
        Self::SharedRead,
        Self::StableUpdate,
        Self::OrderedShared,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Reg => "REG",
            Self::PrivateMem => "PRIVATE_MEM",
            Self::SharedRead => "SHARED_READ",
            Self::StableUpdate => "STABLE_UPDATE",
            Self::OrderedShared => "ORDERED_SHARED",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FragmentSharedAccess {
    None,
    StableRead,
    InvariantUpdate,
    ClosedProtocol,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FragmentInterleaving {
    BytePrivate,
    StableReadOnly,
    InvariantContent,
    ProtocolOrdered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
/// Provenance for a traceable source instruction in one sealed hart stream.
/// Every retireable role keeps ordinary register and architectural-memory
/// effects in comparison. `MustNotRetire` is the sole exception: it is bound
/// to an explicit guarded path, owns no normal effects, and any runtime
/// observation of its site is a protocol failure rather than a comparison
/// exclusion.
pub enum FragmentInstructionRole {
    /// Ordinary ALU work selected for a validated randomized BODY slot.
    RandomBody,
    /// A statically declared wrong-path instruction that must not retire.
    /// It contributes no architectural state/effect to the sealed plan, and
    /// runtime evidence rejects any observation attributed to this site.
    MustNotRetire,
    /// Fixed protocol, initialization, scenario, or restore step.
    RequiredStep,
    Poll,
    ExpectedTrap,
    Retry,
}

/// A source instruction that is present only on a statically unreachable
/// path in one sealed BODY.  The guard is an immediately preceding,
/// statically-taken `beq x0, x0, resume` and the resume ordinal is the source
/// position directly after the one non-retiring instruction.  Runtime
/// consumers can bind this identity to the final linked PC and must reject
/// any execution event attributed to `instruction_ordinal`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentMustNotRetirePathRecord {
    pub guard_ordinal: usize,
    pub instruction_ordinal: usize,
    pub resume_ordinal: usize,
}

/// Local logical ordinals delimiting INIT, READY, BODY and DONE.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentHartSealRecord {
    pub init_end: usize,
    pub body_start: usize,
    pub body_end: usize,
    pub end: usize,
    /// Explicit source-level guards for MUST_NOT_RETIRE body nodes. A role
    /// without one of these paths is invalid; legacy manifests default to no
    /// paths and therefore cannot silently authorize the role.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub must_not_retire_paths: Vec<FragmentMustNotRetirePathRecord>,
}

/// Only this load/branch pair may have a variable repetition count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentPollRecord {
    pub hart_id: u32,
    pub load_ordinal: usize,
    pub branch_ordinal: usize,
    pub byte_offset: u64,
    pub width_bytes: u8,
    pub destination_register: u8,
    pub published_value: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentRetryRecord {
    pub hart_id: u32,
    pub lr_ordinal: usize,
    pub sc_ordinal: usize,
    pub branch_ordinal: usize,
    pub exit_ordinal: usize,
    pub byte_offset: u64,
    pub width_bytes: u8,
    pub old_register: u8,
    pub status_register: u8,
    pub new_value_register: u8,
    /// Explicit common-provider guarantee that this retry unit succeeds no
    /// later than this one-based LR/SC attempt. `None` is retained only for
    /// decoding old manifests; it is not evidence of finite completion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guaranteed_success_attempt_bound: Option<u16>,
}

/// One concrete random stream opened while building a fragment descriptor.
///
/// The record keeps the tuple (or legacy salt) and the resulting seed so a
/// replay tool can identify every independently seeded builder stream without
/// depending on call-order reconstruction. `hart_id == u32::MAX` denotes a
/// stream intentionally shared by both harts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FragmentRandomStreamRecord {
    /// Call order within this fragment build; repeated tuples are distinct
    /// streams and therefore retain separate ordinals.
    pub ordinal: u32,
    /// Seed derivation family used by the builder.
    pub derivation: FragmentRandomStreamDerivation,
    /// Root request seed for isolated streams.
    pub request_seed: u64,
    /// Descriptor seed used by legacy salt-based streams.
    pub descriptor_seed: u64,
    pub fragment_id: u64,
    pub hart_id: u32,
    pub slot_id: u64,
    pub attempt: u32,
    /// Present only for legacy streams, whose concrete seed is
    /// `descriptor_seed ^ legacy_salt`.
    pub legacy_salt: Option<u64>,
    /// Exact seed passed to the pseudo-random stream constructor.
    pub derived_seed: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FragmentRandomStreamDerivation {
    LegacySalt,
    IsolatedSlot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentAccessRecord {
    pub hart_id: u32,
    pub fragment_index: usize,
    pub local_order: u32,
    pub traceable_ordinal: usize,
    pub object_id: String,
    pub byte_offset: u64,
    pub width_bytes: u8,
    pub write: bool,
    pub poll: bool,
    pub invariant: bool,
}

/// Schema version for a bounded, dynamically addressed architectural access.
///
/// Dynamic accesses are kept separate from [`FragmentAccessRecord`] because
/// their address envelope is an ownership proof, not an exact set of bytes
/// touched by the instruction. The address range describes the symbol-relative
/// value of `base_register` before `displacement`; the half-open ownership
/// envelope includes the displacement and complete access width.
pub const FRAGMENT_DYNAMIC_ACCESS_RECORD_VERSION: u16 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentDynamicAccessRecord {
    /// Must equal [`FRAGMENT_DYNAMIC_ACCESS_RECORD_VERSION`].
    pub record_version: u16,
    pub hart_id: u32,
    pub fragment_index: usize,
    pub local_order: u32,
    pub traceable_ordinal: usize,
    pub object_id: String,
    pub base_register: u8,
    pub displacement: i64,
    pub width_bytes: u8,
    pub write: bool,
    pub poll: bool,
    pub invariant: bool,
    /// Conservative symbol-relative address domain held by `base_register`.
    pub address_minimum_offset: u64,
    pub address_maximum_offset: u64,
    pub address_step_bytes: u64,
    /// Permission envelope `[ownership_start, ownership_end)`, including the
    /// displacement and full width at every address admitted above.
    pub ownership_start: u64,
    pub ownership_end: u64,
}

/// Replayable binding for an access through a platform-established VA. The
/// address remains part of the observable event; the offset identifies its
/// complete physical footprint inside FRAGMENT_DATA_SYMBOL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentSystemAccessRecord {
    pub hart_id: u32,
    pub instruction_ordinal: usize,
    pub virtual_address: u64,
    pub byte_offset: u64,
    pub width_bytes: u8,
    pub expected_trap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentCodeCallRecord {
    pub hart_id: u32,
    pub call_ordinal: usize,
    pub resume_ordinal: usize,
    pub return_register: u8,
    pub result_register: u8,
}

/// Whether a published code version contains an actual randomized ALU chain.
///
/// `LegacyUnspecified` is the serde default for manifests written before S17
/// recorded this distinction. New generators must write `Fixed` or `Random`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FragmentCodeVersionMode {
    Fixed,
    Random,
    #[default]
    LegacyUnspecified,
}

/// Smallest S17 slot: one body word followed by the permanent return word.
pub const FRAGMENT_CODE_SLOT_MIN_BYTES: u32 = 8;
/// Bound S17 dynamic execution and artifact size to at most sixteen words.
pub const FRAGMENT_CODE_SLOT_MAX_BYTES: u32 = 64;

/// A toolchain-produced code version, installed by architectural stores and
/// consumed only after the execution hart's local fence.i. Dynamic retires
/// retain their own identities even though the slot is absent from source PC
/// ranges. The final version reinstalls the baseline before DONE.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentCodeVersionRecord {
    pub version: u32,
    /// Actual program class in the installed slot. Older serialized records
    /// omit this field and deserialize as `LegacyUnspecified`.
    #[serde(default)]
    pub mode: FragmentCodeVersionMode,
    /// Number of request-supported binary ALU instructions in the randomized
    /// body. Fixed and legacy-unspecified records default to zero.
    #[serde(default)]
    pub random_alu_instruction_count: usize,
    /// The testcase requested a randomized S17 code body for this emitted
    /// version. This is generation intent, independent of whether a valid
    /// random artifact was ultimately emitted.
    #[serde(default)]
    pub randomization_planned: bool,
    /// A randomized code artifact was actually emitted and installed for
    /// this version. `mode` remains the authoritative RANDOM/FIXED class.
    #[serde(default)]
    pub randomization_emitted: bool,
    /// Legacy diagnostic for older manifests that substituted the fixed code
    /// capsule for an enabled request. New positive-budget requests reject the
    /// candidate instead of emitting such a fallback.
    #[serde(default)]
    pub randomization_fallback_reason: Option<String>,
    pub slot_offset: u64,
    pub size_bytes: u32,
    pub instructions: Vec<String>,
    pub bytes: Vec<u8>,
    pub toolchain_fingerprint: String,
    pub artifact_symbol: String,
    pub installation_hart: u32,
    pub installation_ordinals: Vec<usize>,
    pub execution_hart: u32,
    pub fence_i_ordinal: usize,
    pub calls: Vec<FragmentCodeCallRecord>,
    pub restores_baseline: bool,
}

/// A faulting instruction has no destination write. Existing handler events
/// remain observable; this metadata constrains the cause, preserved old value
/// and exact continuation after the handler skips a four-byte load.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentExpectedTrapRecord {
    pub hart_id: u32,
    pub instruction_ordinal: usize,
    pub cause: u64,
    pub tval: u64,
    pub instruction_bytes: u8,
    pub destination_register: u8,
    pub old_value: i64,
    /// Sealed ordinary GPR producer that establishes `old_value` before the
    /// trap. `None` retains the fixed legacy S19 sentinel contract.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_producer_ordinal: Option<usize>,
    pub resume_ordinal: usize,
    pub post_ordinal: usize,
    pub post_register: u8,
    pub post_value: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentEnvironmentRestoreRecord {
    pub hart_id: u32,
    pub instruction_ordinal: usize,
    pub operation: String,
    pub byte_offset: Option<u64>,
    pub value: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentSystemRecord {
    /// The complete bound descriptor is replayed to verify the entire system
    /// skeleton, including all restoration steps and actual effects.
    pub descriptor_json: String,
    pub access_bindings: Vec<FragmentSystemAccessRecord>,
    pub code_versions: Vec<FragmentCodeVersionRecord>,
    pub expected_traps: Vec<FragmentExpectedTrapRecord>,
    pub restoration: Vec<FragmentEnvironmentRestoreRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentInstanceRecord {
    pub instance_id: u64,
    pub order_index: usize,
    pub kind: FragmentKind,
    pub variant: String,
    /// Serialized descriptive Scene/Slot IR annotation for this concrete
    /// builder shape. Optional for schema-2 manifests created before scene
    /// metadata was persisted; new generators always populate it.
    #[serde(default)]
    pub scene_ir_json: Option<String>,
    pub seed: u64,
    /// Exact independently opened streams used during descriptor construction.
    /// `None` identifies an older manifest that predates stream-ledger capture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub random_streams: Option<Vec<FragmentRandomStreamRecord>>,
    pub body_length: usize,
    pub rounds: u32,
    /// Reconstructs the sealed skeleton without relying on an observed result.
    pub descriptor_json: String,
    pub private_bases: Vec<u64>,
    pub shared_rw_base: u64,
    pub shared_rw_size: u64,
    pub shared_access: FragmentSharedAccess,
    pub interleaving: FragmentInterleaving,
    pub internal_join: bool,
    /// All words owned by this instance, including READY and DONE.
    pub control_words: Vec<u32>,
    pub ready_words: [u32; 2],
    pub done_words: [u32; 2],
    pub writable_registers: Vec<Vec<u8>>,
    /// Independently bound address-only registers, excluded from ordinary data and TEMP.
    #[serde(default)]
    pub address_registers: Vec<Vec<u8>>,
    pub readonly_registers: Vec<Vec<u8>>,
    pub temp_registers: Vec<Vec<u8>>,
    pub memory_writes: Vec<Vec<(String, u64, u64)>>,
    pub memory_reads: Vec<Vec<(String, u64, u64)>>,
    pub accesses: Vec<FragmentAccessRecord>,
    /// Bounded dynamic accesses are not folded into `accesses` or the exact
    /// read/write effect ranges. Older manifests omit this additive table.
    #[serde(default)]
    pub dynamic_accesses: Vec<FragmentDynamicAccessRecord>,
    /// Number of traceable source sites used for stable ordinal binding.
    /// This is not a retired-instruction count: sites listed in the hart
    /// seal's `must_not_retire_paths` remain present here for identity but
    /// must never be included in ordinary execution/retirement totals.
    pub traceable_instructions: Vec<usize>,
    /// Start in each hart's independently numbered pre stream.
    pub start_ordinals: Vec<usize>,
    pub seals: Vec<FragmentHartSealRecord>,
    /// Static instructions and labels, not predicted architectural results.
    pub instruction_manifest: Vec<Vec<String>>,
    pub instruction_roles: Vec<Vec<FragmentInstructionRole>>,
    pub polls: Vec<FragmentPollRecord>,
    #[serde(default)]
    pub retries: Vec<FragmentRetryRecord>,
    #[serde(default)]
    pub system: Option<FragmentSystemRecord>,
}

/// Kept as an explicit record type for offline consumers. Sealed programs do
/// not allocate additional between-fragment boundaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentBoundaryRecord {
    pub boundary_id: u64,
    pub order_index: usize,
    pub reason: String,
    pub done_objects: [String; 2],
}

/// Generation and observation evidence for one scheduler-selected fragment
/// target. `None` means that the corresponding stage has not been observed;
/// it must never be interpreted as a successful stage.
/// Exact target set derived from the architecture/provider request before a
/// coverage scheduler selects one or more targets. It is kept separate from
/// the selected-target observation lifecycle so unselected eligible targets
/// remain visible in generated coverage reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartCoverageEligibleTargetInventory {
    pub schema_version: u32,
    /// Stable identity for the scheduler derivation that produced this set.
    pub source: String,
    /// Sorted, deduplicated IDs from the complete pre-selection candidate set.
    pub target_ids: Vec<String>,
}

impl MultihartCoverageEligibleTargetInventory {
    pub fn target_count(&self) -> usize {
        self.target_ids.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartCoverageScheduleRecord {
    pub target_id: String,
    /// Complete request-eligible target inventory captured before selection.
    /// Older records omit it and therefore have unknown eligibility counts,
    /// rather than an inferred count of one selected target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eligible_target_inventory: Option<MultihartCoverageEligibleTargetInventory>,
    /// Successful observations for this target before selection. Failure
    /// feedback is stored separately and never folded into this count.
    pub previous_count: u64,
    /// Consecutive construction failures before selection. Defaults to zero
    /// when reading schedule records written before retry feedback existed.
    #[serde(default)]
    pub previous_failure_count: u64,
    /// Bounded retry-failure penalty actually included in the scheduler score.
    #[serde(default)]
    pub failure_penalty: u64,
    /// Saturating `previous_count + failure_penalty` used to rank this target.
    #[serde(default)]
    pub scheduling_score: u64,
    pub selection_seed: u64,
    pub request_seed: u64,
    /// Root request seed before the coverage scheduler derived this target's
    /// candidate-attempt request seed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_seed: Option<u64>,
    /// Zero-based deterministic candidate attempt that produced this program.
    /// `None` in older schedule records or when the producer did not retain it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate_attempt: Option<u32>,
    /// Stable provider-profile key and the exact target-count snapshot used
    /// for this scheduling decision.  These fields make target selection
    /// replayable without relying on mutable process-global feedback.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage_profile_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub previous_counts: Vec<MultihartCoverageCountRecord>,
    /// Exact consecutive-failure snapshot used alongside `previous_counts`.
    /// Entries use the same stable target IDs and default to empty when
    /// deserializing records written before retry feedback existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub previous_failure_counts: Vec<MultihartCoverageCountRecord>,
    /// Meaning of `previous_counts`; this deliberately names the observed
    /// stage and does not label whole-program evidence as target retirement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feedback_snapshot_stage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_fully_observed_target_program_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_compared_match_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_compared_mismatch_count: Option<u64>,
    pub selected: bool,
    pub constructed: bool,
    #[serde(default)]
    pub emitted: Option<bool>,
    #[serde(default)]
    pub retired: Option<bool>,
    /// Whether the complete sealed fragment protocol reached normal
    /// completion. Target-specific normal retirement is recorded separately
    /// in lifecycle feedback and in `retired` when that target is an opcode.
    #[serde(default)]
    pub normal_completed: Option<bool>,
    #[serde(default)]
    pub fully_observed: Option<bool>,
    #[serde(default)]
    pub compared: Option<bool>,
    /// Result of the completed differential comparison; `None` means the
    /// comparison stage has not run or did not produce a classification.
    #[serde(default)]
    pub comparison_match: Option<bool>,
    #[serde(default)]
    pub reason: Option<String>,
}

/// One entry from the deterministic snapshot consumed by the coverage
/// scheduler. `target_id` uses the instruction crate's stable target ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartCoverageCountRecord {
    pub target_id: String,
    pub count: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentHartProgramRecord {
    pub pre: Vec<String>,
    pub target: String,
    pub post: Vec<String>,
}

/// Bounded diagnostics for fragment descriptors that were rejected while
/// composing an otherwise usable program. `total_count` includes every
/// rejection; `details` keeps the first few concrete reasons for replay/debug.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentCandidateRejectionSummary {
    pub total_count: usize,
    #[serde(default)]
    pub details: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentPlanRecord {
    pub schema_version: u32,
    pub xlen: XLen,
    pub hart_count: u32,
    pub shuffle_seed: u64,
    pub descriptor_seed: u64,
    pub generator_request: String,
    /// Coverage scheduler evidence, present only when a target was selected
    /// through coverage-guided generation. Older manifests omit this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage_schedule: Option<MultihartCoverageScheduleRecord>,
    /// Bounded reasons why optional fragment descriptors were skipped during
    /// composition. Older manifests omit this additive diagnostic field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate_rejections: Option<FragmentCandidateRejectionSummary>,
    pub fragments: Vec<FragmentInstanceRecord>,
    pub boundaries: Vec<FragmentBoundaryRecord>,
    pub objects: Vec<MultihartMemoryObject>,
    pub initial_data: Vec<u8>,
    pub control_word_count: u32,
    pub control_base: u64,
    pub control_word_stride: u64,
    pub temp_registers: Vec<u8>,
    /// Record-only address roles. These are not variable-wait protocol TEMP.
    #[serde(default)]
    pub address_registers: Vec<u8>,
    pub hart_programs: Vec<FragmentHartProgramRecord>,
    pub comparison_effects: Vec<crate::MultihartComparisonEffectRecord>,
}

impl Default for FragmentPlanRecord {
    fn default() -> Self {
        Self {
            schema_version: 3,
            xlen: XLen::X64,
            hart_count: 2,
            shuffle_seed: 0,
            descriptor_seed: 0,
            generator_request: String::new(),
            coverage_schedule: None,
            candidate_rejections: None,
            fragments: Vec::new(),
            boundaries: Vec::new(),
            objects: Vec::new(),
            initial_data: Vec::new(),
            control_word_count: 0,
            control_base: 0,
            control_word_stride: 8,
            temp_registers: Vec::new(),
            address_registers: Vec::new(),
            hart_programs: Vec::new(),
            comparison_effects: Vec::new(),
        }
    }
}

fn traceable(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty()
        && !text.starts_with('.')
        && !text.ends_with(':')
        && !text.starts_with('#')
        && !text.starts_with("//")
        && !text.starts_with(';')
}

/// Decode the scalar memory shape needed to bind a bounded-address manifest
/// entry to its actual assembly site. The sealed fragment emitter renders
/// architectural GPRs as `xN` and puts the address in the final operand.
fn dynamic_manifest_access_shape(text: &str) -> Option<(u8, bool, bool, u8, i64)> {
    let text = text.trim();
    let mnemonic = text.split_whitespace().next()?;
    let operands = text.strip_prefix(mnemonic)?.trim_start();
    let address = operands.rsplit(',').next()?.trim();
    let address = address.strip_suffix(')')?;
    let (displacement, base) = address.rsplit_once('(')?;
    let base_register = base.trim().strip_prefix('x')?.parse::<u8>().ok()?;
    let displacement = if displacement.trim().is_empty() {
        0
    } else {
        displacement.trim().parse::<i64>().ok()?
    };

    let shape = match mnemonic {
        "lb" | "lb.aq" | "lb.aqrl" => (1, true, false),
        "lbu" => (1, true, false),
        "lh" | "lh.aq" | "lh.aqrl" => (2, true, false),
        "lhu" => (2, true, false),
        "lw" | "lw.aq" | "lw.aqrl" => (4, true, false),
        "lwu" => (4, true, false),
        "ld" | "ld.aq" | "ld.aqrl" => (8, true, false),
        "sb" | "sb.rl" | "sb.aqrl" => (1, false, true),
        "sh" | "sh.rl" | "sh.aqrl" => (2, false, true),
        "sw" | "sw.rl" | "sw.aqrl" => (4, false, true),
        "sd" | "sd.rl" | "sd.aqrl" => (8, false, true),
        "lr.w" | "lr.w.aq" | "lr.w.rl" | "lr.w.aqrl" => (4, true, false),
        "lr.d" | "lr.d.aq" | "lr.d.rl" | "lr.d.aqrl" => (8, true, false),
        "sc.w" | "sc.w.aq" | "sc.w.rl" | "sc.w.aqrl" => (4, false, true),
        "sc.d" | "sc.d.aq" | "sc.d.rl" | "sc.d.aqrl" => (8, false, true),
        _ if mnemonic.starts_with("amo") => {
            let width = if [".b", ".b.aq", ".b.rl", ".b.aqrl"]
                .iter()
                .any(|suffix| mnemonic.ends_with(suffix))
            {
                1
            } else if [".h", ".h.aq", ".h.rl", ".h.aqrl"]
                .iter()
                .any(|suffix| mnemonic.ends_with(suffix))
            {
                2
            } else if [".w", ".w.aq", ".w.rl", ".w.aqrl"]
                .iter()
                .any(|suffix| mnemonic.ends_with(suffix))
            {
                4
            } else if [".d", ".d.aq", ".d.rl", ".d.aqrl"]
                .iter()
                .any(|suffix| mnemonic.ends_with(suffix))
            {
                8
            } else {
                return None;
            };
            (width, true, true)
        }
        _ => return None,
    };
    Some((shape.0, shape.1, shape.2, base_register, displacement))
}

/// Derive the sealed layout's per-hart private-window size. The two windows
/// are equal-sized and contiguous immediately before the shared RW area.
fn sealed_private_window_size(fragment: &FragmentInstanceRecord) -> Option<u64> {
    if fragment.private_bases.len() != 2 || fragment.private_bases[0] == fragment.private_bases[1] {
        return None;
    }
    let lower = fragment.private_bases[0].min(fragment.private_bases[1]);
    let upper = fragment.private_bases[0].max(fragment.private_bases[1]);
    let size = fragment.shared_rw_base.checked_sub(upper)?;
    (size != 0
        && lower.checked_add(size) == Some(upper)
        && upper.checked_add(size) == Some(fragment.shared_rw_base))
    .then_some(size)
}

/// Metadata validation is deliberately separate from checking the finalized
/// instruction streams. A matching seed or scenario name is not a certificate.
pub fn validate_fragment_plan_record(
    record: &FragmentPlanRecord,
    hart_count: u32,
) -> Result<(), String> {
    if record.schema_version != 3 {
        return Err(format!(
            "unsupported fragment schema {}; dedicated address roles require schema 3",
            record.schema_version
        ));
    }
    if record.hart_count != 2 || hart_count != 2 {
        return Err("sealed paired fragments require exactly two harts".into());
    }
    if record.fragments.is_empty() || record.hart_programs.len() != 2 {
        return Err(
            "a fragment plan needs nonempty sealed instances and both hart manifests".into(),
        );
    }
    if !record.boundaries.is_empty() {
        return Err("sealed fragments must not carry optional between-fragment boundaries".into());
    }
    if record.control_word_stride < 4 || record.control_word_stride % 4 != 0 {
        return Err("invalid one-shot control-word stride".into());
    }
    let control_end = u64::from(record.control_word_count)
        .checked_mul(record.control_word_stride)
        .and_then(|bytes| record.control_base.checked_add(bytes))
        .ok_or("control-word range overflow")?;
    if control_end > record.initial_data.len() as u64 {
        return Err("control words extend beyond the initialized object".into());
    }
    if record.initial_data[record.control_base as usize..control_end as usize]
        .iter()
        .any(|byte| *byte != 0)
    {
        return Err("one-shot control words must start at zero".into());
    }
    let temps: BTreeSet<_> = record.temp_registers.iter().copied().collect();
    if temps.len() != record.temp_registers.len()
        || temps.len() < 3
        || temps.iter().any(|r| *r < 5 || *r > 31)
    {
        return Err("invalid permanent TEMP register domain".into());
    }
    let addresses: BTreeSet<_> = record.address_registers.iter().copied().collect();
    if addresses.len() != 1
        || record.address_registers.len() != 1
        || !addresses.is_disjoint(&temps)
        || addresses.iter().any(|r| *r < 5 || *r > 31)
    {
        return Err("invalid dedicated address register domain or overlap with protocol TEMP".into());
    }
    let mut objects = BTreeMap::new();
    for object in &record.objects {
        if object.size_bytes == 0 || objects.insert(object.object_id.as_str(), object).is_some() {
            return Err("empty or duplicate fragment memory object".into());
        }
    }
    if record.objects.len() != 1 || record.objects[0].size_bytes != record.initial_data.len() as u64
    {
        return Err("the fragment data image must match its single declared memory object".into());
    }
    let object = &record.objects[0];
    if object.object_id != FRAGMENT_DATA_SYMBOL
        || object.alignment_bytes != 4096
        || object.pma != MultihartPmaDomain::CacheableCoherentMainMemory
        || object.ownership != MultihartMemoryOwnership::Shared
        || object.owner_hart.is_some()
        || object.alias_relation != MultihartAliasRelation::NoAlias
        || !object.readable
        || !object.writable
        || object.executable
        || !object.cacheable
        || !object.coherent
        || [object.virtual_address, object.physical_address]
            .into_iter()
            .flatten()
            .any(|address| {
                address % u64::from(object.alignment_bytes) != 0
                    || address.checked_add(object.size_bytes).is_none()
            })
    {
        return Err(
            "sealed data must retain its bound, aligned, coherent ordinary-RAM object contract"
                .into(),
        );
    }
    let mut instances = BTreeSet::new();
    let mut words = BTreeSet::new();
    let mut expected_starts = [0usize; 2];
    for (index, fragment) in record.fragments.iter().enumerate() {
        if !instances.insert(fragment.instance_id) || fragment.order_index != index {
            return Err("duplicate instance or inconsistent common permutation".into());
        }
        if fragment.variant.is_empty() {
            return Err(format!(
                "instance {} has no concrete variant",
                fragment.instance_id
            ));
        }
        if fragment.writable_registers.len() != 2
            || fragment.address_registers.len() != 2
            || fragment.readonly_registers.len() != 2
            || fragment.temp_registers.len() != 2
            || fragment.memory_reads.len() != 2
            || fragment.memory_writes.len() != 2
            || fragment.traceable_instructions.len() != 2
            || fragment.start_ordinals.len() != 2
            || fragment.seals.len() != 2
            || fragment.instruction_manifest.len() != 2
            || fragment.instruction_roles.len() != 2
        {
            return Err(format!(
                "instance {} lacks complete per-hart tables",
                fragment.instance_id
            ));
        }
        let mut owned = BTreeSet::new();
        for word in &fragment.control_words {
            if *word >= record.control_word_count || !owned.insert(*word) || !words.insert(*word) {
                return Err(format!("invalid or reused one-shot word {word}"));
            }
        }
        let shell_words: BTreeSet<_> = fragment
            .ready_words
            .iter()
            .chain(fragment.done_words.iter())
            .copied()
            .collect();
        if shell_words.len() != 4 || !shell_words.is_subset(&owned) {
            return Err(format!(
                "instance {} does not own four fresh READY/DONE words",
                fragment.instance_id
            ));
        }
        for hart in 0..2 {
            let writable: BTreeSet<_> = fragment.writable_registers[hart].iter().copied().collect();
            let readonly: BTreeSet<_> = fragment.readonly_registers[hart].iter().copied().collect();
            let local_temps: BTreeSet<_> = fragment.temp_registers[hart].iter().copied().collect();
            let local_addresses: BTreeSet<_> =
                fragment.address_registers[hart].iter().copied().collect();
            if !writable.is_disjoint(&readonly)
                || !writable.is_disjoint(&addresses)
                || !readonly.is_disjoint(&addresses)
                || local_addresses != addresses
                || local_addresses.len() != fragment.address_registers[hart].len()
                || !readonly.is_disjoint(&temps)
                || !writable.is_disjoint(&temps)
                || local_temps != temps
                || writable.len() != fragment.writable_registers[hart].len()
                || readonly.len() != fragment.readonly_registers[hart].len()
                || local_temps.len() != fragment.temp_registers[hart].len()
                || writable
                    .iter()
                    .chain(readonly.iter())
                    .any(|r| *r < 5 || *r > 31)
            {
                return Err(format!(
                    "instance {} hart {hart} violates register ownership",
                    fragment.instance_id
                ));
            }
            let count = fragment.instruction_manifest[hart]
                .iter()
                .filter(|text| traceable(text))
                .count();
            let seal = &fragment.seals[hart];
            if count != fragment.traceable_instructions[hart]
                || count != fragment.instruction_roles[hart].len()
                || seal.init_end >= seal.body_start
                || seal.body_start > seal.body_end
                || seal.body_end >= seal.end
                || seal.end != count
                || fragment.start_ordinals[hart] != expected_starts[hart]
            {
                return Err(format!(
                    "instance {} hart {hart} has an invalid INIT/READY/BODY/DONE seal",
                    fragment.instance_id
                ));
            }
            let non_retiring_sites = fragment.instruction_roles[hart]
                .iter()
                .enumerate()
                .filter_map(|(ordinal, role)| {
                    (*role == FragmentInstructionRole::MustNotRetire).then_some(ordinal)
                })
                .collect::<BTreeSet<_>>();
            if non_retiring_sites.len() != seal.must_not_retire_paths.len() {
                return Err(format!(
                    "instance {} hart {hart} has {} MUST_NOT_RETIRE roles but {} explicit guarded-path records",
                    fragment.instance_id,
                    non_retiring_sites.len(),
                    seal.must_not_retire_paths.len()
                ));
            }
            let mut guarded_sites = BTreeSet::new();
            let mut guards = BTreeSet::new();
            for path in &seal.must_not_retire_paths {
                if path.instruction_ordinal < seal.body_start
                    || path.instruction_ordinal >= seal.body_end
                    || path.guard_ordinal < seal.body_start
                    || path.guard_ordinal >= seal.body_end
                    || path.guard_ordinal.checked_add(1) != Some(path.instruction_ordinal)
                    || path.instruction_ordinal.checked_add(1) != Some(path.resume_ordinal)
                    || path.resume_ordinal > seal.body_end
                    || fragment.instruction_roles[hart].get(path.guard_ordinal)
                        != Some(&FragmentInstructionRole::RequiredStep)
                    || fragment.instruction_roles[hart].get(path.instruction_ordinal)
                        != Some(&FragmentInstructionRole::MustNotRetire)
                    || !guarded_sites.insert(path.instruction_ordinal)
                    || !guards.insert(path.guard_ordinal)
                {
                    return Err(format!(
                        "instance {} hart {hart} has an invalid or overlapping MUST_NOT_RETIRE path annotation",
                        fragment.instance_id
                    ));
                }
            }
            if guarded_sites != non_retiring_sites {
                return Err(format!(
                    "instance {} hart {hart} MUST_NOT_RETIRE role sites are not exactly the declared guarded nodes",
                    fragment.instance_id
                ));
            }
            for (ordinal, role) in fragment.instruction_roles[hart].iter().enumerate() {
                if *role != FragmentInstructionRole::MustNotRetire {
                    continue;
                }
                if ordinal < seal.body_start || ordinal >= seal.body_end {
                    return Err(format!(
                        "instance {} hart {hart} MUST_NOT_RETIRE site {ordinal} escapes the sealed BODY",
                        fragment.instance_id
                    ));
                }
                if fragment.accesses.iter().any(|access| {
                    access.hart_id as usize == hart && access.traceable_ordinal == ordinal
                }) || fragment.dynamic_accesses.iter().any(|access| {
                    access.hart_id as usize == hart && access.traceable_ordinal == ordinal
                }) {
                    return Err(format!(
                        "instance {} hart {hart} MUST_NOT_RETIRE site {ordinal} has a declared normal memory read/write effect",
                        fragment.instance_id
                    ));
                }
                if fragment.polls.iter().any(|poll| {
                    poll.hart_id as usize == hart
                        && (poll.load_ordinal == ordinal || poll.branch_ordinal == ordinal)
                }) || fragment.retries.iter().any(|retry| {
                    retry.hart_id as usize == hart
                        && retry.lr_ordinal <= ordinal
                        && ordinal <= retry.branch_ordinal
                }) || fragment.system.as_ref().is_some_and(|system| {
                    system.expected_traps.iter().any(|trap| {
                        trap.hart_id as usize == hart && trap.instruction_ordinal == ordinal
                    })
                }) {
                    return Err(format!(
                        "instance {} hart {hart} MUST_NOT_RETIRE site {ordinal} conflicts with a poll, retry, or expected-trap contract",
                        fragment.instance_id
                    ));
                }
            }
            expected_starts[hart] = expected_starts[hart]
                .checked_add(count)
                .ok_or("instruction ordinal overflow")?;
            for (object_id, start, end) in fragment.memory_reads[hart]
                .iter()
                .chain(fragment.memory_writes[hart].iter())
            {
                let object = objects
                    .get(object_id.as_str())
                    .ok_or("unknown memory range object")?;
                if start >= end || *end > object.size_bytes {
                    return Err("invalid full-byte memory resource range".into());
                }
            }
        }
        let mut access_sites: [Vec<(u32, usize)>; 2] = [Vec::new(), Vec::new()];
        for access in &fragment.accesses {
            let hart = access.hart_id as usize;
            if hart >= 2 || access.fragment_index != index {
                return Err("access has an invalid instance or hart identity".into());
            }
            // RV32D permits eight-byte FLD/FSD footprints even though the
            // effective address register is XLEN-wide. Keep this exception
            // specific to the manifested operation and direction in the FP
            // capsule; the full byte-range checks below still apply.
            let manifest_instruction =
                fragment
                    .instruction_manifest
                    .get(hart)
                    .and_then(|instructions| {
                        instructions
                            .iter()
                            .filter(|text| traceable(text))
                            .nth(access.traceable_ordinal)
                    });
            let rv32_double_fp_store = record.xlen == XLen::X32
                && fragment.variant == "fp-rounding"
                && access.write
                && access.width_bytes == 8
                && manifest_instruction
                    .is_some_and(|instruction| instruction.trim_start().starts_with("fsd "));
            let rv32_double_fp_load = record.xlen == XLen::X32
                && fragment.variant == "fp-rounding"
                && !access.write
                && access.width_bytes == 8
                && manifest_instruction
                    .is_some_and(|instruction| instruction.trim_start().starts_with("fld "));
            let object = objects
                .get(access.object_id.as_str())
                .ok_or("access names an unknown object")?;
            if !matches!(access.width_bytes, 1 | 2 | 4 | 8 | 16)
                || (record.xlen == XLen::X32
                    && access.width_bytes == 8
                    && !rv32_double_fp_store
                    && !rv32_double_fp_load)
                || access
                    .byte_offset
                    .checked_add(u64::from(access.width_bytes))
                    .is_none_or(|end| end > object.size_bytes)
                || access.traceable_ordinal >= fragment.traceable_instructions[hart]
                || (access.poll && (access.write || access.invariant))
            {
                return Err("access footprint, occurrence order or poll role is invalid".into());
            }
            access_sites[hart].push((access.local_order, access.traceable_ordinal));
            let ranges = if access.write {
                &fragment.memory_writes[hart]
            } else {
                &fragment.memory_reads[hart]
            };
            if !ranges.iter().any(|(object_id, start, end)| {
                *object_id == access.object_id
                    && *start <= access.byte_offset
                    && access.byte_offset + u64::from(access.width_bytes) <= *end
            }) {
                return Err(
                    "access footprint escapes its declared full-byte effect summary".into(),
                );
            }
        }
        for access in &fragment.dynamic_accesses {
            let hart = access.hart_id as usize;
            let supported_dynamic_kind = fragment.kind == FragmentKind::PrivateMem
                || (fragment.kind == FragmentKind::SharedRead && !access.write);
            if access.record_version != FRAGMENT_DYNAMIC_ACCESS_RECORD_VERSION
                || !supported_dynamic_kind
                || hart >= 2
                || access.fragment_index != index
            {
                return Err("dynamic access has an unsupported version or invalid identity".into());
            }
            let object = objects
                .get(access.object_id.as_str())
                .ok_or("dynamic access names an unknown object")?;
            let manifest_instruction = fragment.instruction_manifest[hart]
                .iter()
                .filter(|text| traceable(text))
                .nth(access.traceable_ordinal);
            let private_window_size = if fragment.kind == FragmentKind::PrivateMem {
                Some(
                    sealed_private_window_size(fragment)
                        .ok_or("dynamic access has no reconstructible pair of private windows")?,
                )
            } else {
                None
            };
            let private_start = fragment.private_bases.get(hart).copied();
            let private_end = private_window_size
                .zip(private_start)
                .and_then(|(size, start)| start.checked_add(size));
            let shared_rw_end = fragment
                .shared_rw_base
                .checked_add(fragment.shared_rw_size);
            let manifest_shape = manifest_instruction
                .and_then(|instruction| dynamic_manifest_access_shape(instruction));
            let manifest_role = fragment.instruction_roles[hart]
                .get(access.traceable_ordinal)
                .copied();
            let rv32_double_fp_store = record.xlen == XLen::X32
                && fragment.variant == "fp-rounding"
                && access.write
                && access.width_bytes == 8
                && manifest_instruction
                    .is_some_and(|instruction| instruction.trim_start().starts_with("fsd "));
            let rv32_double_fp_load = record.xlen == XLen::X32
                && fragment.variant == "fp-rounding"
                && !access.write
                && access.width_bytes == 8
                && manifest_instruction
                    .is_some_and(|instruction| instruction.trim_start().starts_with("fld "));
            let effective_start = if access.displacement >= 0 {
                access
                    .address_minimum_offset
                    .checked_add(access.displacement as u64)
            } else {
                access
                    .address_minimum_offset
                    .checked_sub(access.displacement.unsigned_abs())
            };
            let effective_maximum = if access.displacement >= 0 {
                access
                    .address_maximum_offset
                    .checked_add(access.displacement as u64)
            } else {
                access
                    .address_maximum_offset
                    .checked_sub(access.displacement.unsigned_abs())
            };
            let expected_end = effective_maximum
                .and_then(|start| start.checked_add(u64::from(access.width_bytes)));
            let domain_delta = access
                .address_maximum_offset
                .checked_sub(access.address_minimum_offset);
            if !matches!(access.width_bytes, 1 | 2 | 4 | 8 | 16)
                || (record.xlen == XLen::X32
                    && access.width_bytes == 8
                    && !rv32_double_fp_store
                    && !rv32_double_fp_load)
                || access.traceable_ordinal >= fragment.traceable_instructions[hart]
                || access.base_register == 0
                || access.base_register > 31
                || access.address_minimum_offset > access.address_maximum_offset
                || (access.address_minimum_offset == access.address_maximum_offset)
                    != (access.address_step_bytes == 0)
                || domain_delta.is_none_or(|delta| {
                    access.address_step_bytes != 0 && delta % access.address_step_bytes != 0
                })
                || effective_start != Some(access.ownership_start)
                || expected_end != Some(access.ownership_end)
                || access.ownership_start >= access.ownership_end
                || access.ownership_end > object.size_bytes
                || access.ownership_end > record.control_base
                || access.object_id != FRAGMENT_DATA_SYMBOL
                || (match fragment.kind {
                    FragmentKind::PrivateMem => {
                        private_start.is_none_or(|start| access.ownership_start < start)
                            || private_end.is_none_or(|end| access.ownership_end > end)
                            || private_end.is_some_and(|end| end > fragment.shared_rw_base)
                    }
                    FragmentKind::SharedRead => {
                        access.ownership_start < fragment.shared_rw_base
                            || shared_rw_end.is_none_or(|end| access.ownership_end > end)
                    }
                    _ => true,
                })
                || access.traceable_ordinal < fragment.seals[hart].body_start
                || access.traceable_ordinal >= fragment.seals[hart].body_end
                || !matches!(
                    manifest_role,
                    Some(FragmentInstructionRole::RequiredStep)
                        | Some(FragmentInstructionRole::RandomBody)
                )
                || manifest_shape.is_none_or(|(width, reads, writes, base, displacement)| {
                    width != access.width_bytes
                        || base != access.base_register
                        || displacement != access.displacement
                        || (access.write && !writes)
                        || (!access.write && !reads)
                })
                || fragment.accesses.iter().any(|exact| {
                    exact.hart_id == access.hart_id
                        && exact.traceable_ordinal == access.traceable_ordinal
                })
                || access.poll
                || access.invariant
            {
                return Err(
                    "dynamic access domain, permission envelope, or role is invalid".into(),
                );
            }
            // Dynamic target effects intentionally do not add their envelope
            // to the exact memory read/write summary. INIT stores may overlap
            // that envelope to initialize every possible read; the envelope
            // above is checked only as owner-private permission evidence.
            access_sites[hart].push((access.local_order, access.traceable_ordinal));
        }
        for sites in &mut access_sites {
            sites.sort_unstable_by_key(|(local_order, _)| *local_order);
            let mut previous_ordinal = 0;
            for (expected_order, (local_order, ordinal)) in sites.iter().enumerate() {
                if *local_order != expected_order as u32
                    || (expected_order > 0 && *ordinal < previous_ordinal)
                {
                    return Err(
                        "memory accesses have a duplicate, missing, or reversed local identity"
                            .into(),
                    );
                }
                previous_ordinal = *ordinal;
            }
        }
        let mut variable_sites = [BTreeSet::new(), BTreeSet::new()];
        for retry in &fragment.retries {
            let hart = retry.hart_id as usize;
            let width_valid =
                retry.width_bytes == 4 || (record.xlen == XLen::X64 && retry.width_bytes == 8);
            if hart >= 2
                || !width_valid
                || retry.sc_ordinal != retry.lr_ordinal + 1
                || retry.branch_ordinal != retry.lr_ordinal + 2
                || retry.exit_ordinal != retry.lr_ordinal + 3
                || retry.exit_ordinal >= fragment.traceable_instructions[hart]
                || retry.lr_ordinal < fragment.seals[hart].body_start
                || retry.exit_ordinal > fragment.seals[hart].body_end
                || !temps.contains(&retry.old_register)
                || !temps.contains(&retry.status_register)
                || retry.old_register == retry.status_register
                || temps.contains(&retry.new_value_register)
                || !fragment.writable_registers[hart].contains(&retry.new_value_register)
                || !matches!(retry.new_value_register, 5..=31)
                || !(retry.lr_ordinal..=retry.branch_ordinal).all(|site| {
                    fragment.instruction_roles[hart].get(site)
                        == Some(&FragmentInstructionRole::Retry)
                })
            {
                return Err("invalid constrained LR/SC success-unit record".into());
            }
            for site in retry.lr_ordinal..=retry.branch_ordinal {
                if !variable_sites[hart].insert(site) {
                    return Err("overlapping variable poll/retry windows".into());
                }
            }
            for (site, write) in [(retry.lr_ordinal, false), (retry.sc_ordinal, true)] {
                if fragment
                    .accesses
                    .iter()
                    .filter(|access| {
                        access.hart_id == retry.hart_id && access.traceable_ordinal == site
                    })
                    .count()
                    != 1
                    || !fragment.accesses.iter().any(|access| {
                        access.hart_id == retry.hart_id
                            && access.traceable_ordinal == site
                            && access.byte_offset == retry.byte_offset
                            && access.width_bytes == retry.width_bytes
                            && access.write == write
                            && !access.poll
                            && !access.invariant
                    })
                {
                    return Err(
                        "a constrained retry lacks its exact LR/SC architectural footprint".into(),
                    );
                }
            }
        }
        for poll in &fragment.polls {
            let hart = poll.hart_id as usize;
            if hart >= 2
                || poll.width_bytes != 4
                || poll.published_value != 1
                || !temps.contains(&poll.destination_register)
                || poll.branch_ordinal != poll.load_ordinal + 1
                || fragment.instruction_roles[hart].get(poll.load_ordinal)
                    != Some(&FragmentInstructionRole::Poll)
                || fragment.instruction_roles[hart].get(poll.branch_ordinal)
                    != Some(&FragmentInstructionRole::Poll)
                || fragment
                    .accesses
                    .iter()
                    .filter(|access| {
                        access.hart_id == poll.hart_id
                            && access.traceable_ordinal == poll.load_ordinal
                    })
                    .count()
                    != 1
                || !fragment.accesses.iter().any(|access| {
                    access.hart_id == poll.hart_id
                        && access.traceable_ordinal == poll.load_ordinal
                        && access.poll
                        && access.byte_offset == poll.byte_offset
                        && access.width_bytes == poll.width_bytes
                })
            {
                return Err("a declared poll is not an exact TEMP-only load/branch pair".into());
            }
            for site in [poll.load_ordinal, poll.branch_ordinal] {
                if !variable_sites[hart].insert(site) {
                    return Err("overlapping variable poll/retry windows".into());
                }
            }
            if fragment.accesses.iter().any(|access| {
                access.hart_id == poll.hart_id && access.traceable_ordinal == poll.branch_ordinal
            }) {
                return Err("a declared poll branch cannot carry a memory effect".into());
            }
        }
        let system_shape = matches!(
            fragment.variant.as_str(),
            "static-va-alias" | "code-version-publish" | "leaf-pte-publish" | "expected-page-fault"
        );
        if system_shape != fragment.system.is_some() {
            return Err("system shape and replayable environment metadata disagree".into());
        }
        if let Some(system) = &fragment.system {
            if fragment.kind != FragmentKind::OrderedShared
                || system.descriptor_json != fragment.descriptor_json
            {
                return Err("system descriptor identity differs from the sealed instance".into());
            }
            let mut bindings = BTreeSet::new();
            for binding in &system.access_bindings {
                let hart = binding.hart_id as usize;
                if hart >= 2
                    || !bindings.insert((hart, binding.instruction_ordinal))
                    || !matches!(binding.width_bytes, 4 | 8)
                    || binding
                        .virtual_address
                        .checked_add(u64::from(binding.width_bytes))
                        .is_none()
                    || binding
                        .byte_offset
                        .checked_add(u64::from(binding.width_bytes))
                        .is_none_or(|end| end > object.size_bytes)
                    || !fragment.accesses.iter().any(|access| {
                        access.hart_id == binding.hart_id
                            && access.traceable_ordinal == binding.instruction_ordinal
                            && access.byte_offset == binding.byte_offset
                            && access.width_bytes == binding.width_bytes
                            && !access.poll
                            && !access.invariant
                    })
                    || binding.expected_trap
                        != system.expected_traps.iter().any(|trap| {
                            trap.hart_id == binding.hart_id
                                && trap.instruction_ordinal == binding.instruction_ordinal
                        })
                {
                    return Err(
                        "system VA binding lacks one exact architectural physical access".into(),
                    );
                }
            }
            if (fragment.variant == "expected-page-fault") != (system.expected_traps.len() == 1)
                || (fragment.variant != "expected-page-fault" && !system.expected_traps.is_empty())
            {
                return Err("expected page-fault shape has an invalid trap manifest".into());
            }
            for trap in &system.expected_traps {
                let hart = trap.hart_id as usize;
                if hart >= 2
                    || trap.cause != 13
                    || trap.instruction_bytes != 4
                    || trap.instruction_ordinal < fragment.seals[hart].body_start
                    || trap.post_ordinal >= fragment.seals[hart].body_end
                    || trap.resume_ordinal
                        != trap
                            .instruction_ordinal
                            .checked_add(1)
                            .ok_or("trap ordinal overflow")?
                    || trap.post_ordinal != trap.resume_ordinal
                    || temps.contains(&trap.destination_register)
                    || temps.contains(&trap.post_register)
                    || !fragment.writable_registers[hart].contains(&trap.destination_register)
                    || !fragment.writable_registers[hart].contains(&trap.post_register)
                    || !system.access_bindings.iter().any(|binding| {
                        binding.hart_id == trap.hart_id
                            && binding.instruction_ordinal == trap.instruction_ordinal
                            && binding.expected_trap
                            && binding.virtual_address == trap.tval
                            && binding.width_bytes == 8
                    })
                {
                    return Err("expected load-fault identity, old destination or continuation is malformed".into());
                }
            }
            if fragment.variant == "code-version-publish" {
                if system.code_versions.len() != 3 {
                    return Err(
                        "code patching needs old, new and baseline-restored versions".into(),
                    );
                }
                for (index, version) in system.code_versions.iter().enumerate() {
                    let hart = version.execution_hart as usize;
                    let slot_word_count = (version.size_bytes / 4) as usize;
                    let body_word_count = slot_word_count.saturating_sub(1);
                    let actual_random_alu_count = version
                        .instructions
                        .iter()
                        .take(body_word_count)
                        .take_while(|instruction| instruction.as_str() != "addi x0, x0, 0")
                        .count();
                    let random_mode_metadata_invalid = match version.mode {
                        FragmentCodeVersionMode::Random => {
                            version.random_alu_instruction_count < 2
                                || version.random_alu_instruction_count != actual_random_alu_count
                                || version.randomization_fallback_reason.is_some()
                        }
                        FragmentCodeVersionMode::Fixed => version.random_alu_instruction_count != 0,
                        FragmentCodeVersionMode::LegacyUnspecified => false,
                    } || version
                        .randomization_fallback_reason
                        .as_ref()
                        .is_some_and(|reason| reason.trim().is_empty());
                    if version.version != index as u32
                        || random_mode_metadata_invalid
                        || version.installation_hart != 0
                        || hart != 1
                        || !(FRAGMENT_CODE_SLOT_MIN_BYTES..=FRAGMENT_CODE_SLOT_MAX_BYTES)
                            .contains(&version.size_bytes)
                        || version.size_bytes % 4 != 0
                        || version.bytes.len() != version.size_bytes as usize
                        || version.instructions.len() != slot_word_count
                        || version.slot_offset != system.code_versions[0].slot_offset
                        || version.size_bytes != system.code_versions[0].size_bytes
                        || version
                            .slot_offset
                            .checked_add(u64::from(version.size_bytes))
                            .is_none_or(|end| end > object.size_bytes)
                        || version.instructions.iter().any(|text| !traceable(text))
                        || version.toolchain_fingerprint.trim().is_empty()
                        || version.artifact_symbol
                            != format!(
                                "riscv_fragment_{}_code_v{}",
                                fragment.instance_id,
                                if index == 1 { 1 } else { 0 }
                            )
                        || version.installation_ordinals.len() != slot_word_count
                        || version.fence_i_ordinal < fragment.seals[hart].body_start
                        || version.fence_i_ordinal >= fragment.seals[hart].body_end
                        || version.restores_baseline != (index == 2)
                        || version.calls.len() != if index == 2 { 0 } else { 1 }
                    {
                        return Err("dynamic code version lacks its exact artifact, installation and execution identity".into());
                    }
                    for (word, site) in version.installation_ordinals.iter().enumerate() {
                        if !fragment.accesses.iter().any(|access| {
                            access.hart_id == 0
                                && access.traceable_ordinal == *site
                                && access.byte_offset == version.slot_offset + word as u64 * 4
                                && access.width_bytes == 4
                                && access.write
                                && !access.invariant
                                && !access.poll
                        }) || (index == 0 && *site >= fragment.seals[0].init_end)
                            || (index > 0
                                && (*site < fragment.seals[0].body_start
                                    || *site >= fragment.seals[0].body_end))
                        {
                            return Err(
                                "code version lacks its full fixed-slot architectural installation"
                                    .into(),
                            );
                        }
                    }
                    for call in &version.calls {
                        if call.hart_id != version.execution_hart
                            || call.call_ordinal <= version.fence_i_ordinal
                            || call.resume_ordinal
                                != call
                                    .call_ordinal
                                    .checked_add(1)
                                    .ok_or("code call ordinal overflow")?
                            || call.resume_ordinal >= fragment.seals[hart].body_end
                            || !temps.contains(&call.return_register)
                            || temps.contains(&call.result_register)
                            || !fragment.writable_registers[hart].contains(&call.result_register)
                        {
                            return Err("dynamic code call cannot return into its precise protected source continuation".into());
                        }
                    }
                }
                let baseline = &system.code_versions[0];
                let restored = &system.code_versions[2];
                if baseline.bytes != restored.bytes
                    || baseline.instructions != restored.instructions
                    || baseline.artifact_symbol != restored.artifact_symbol
                    || baseline.bytes == system.code_versions[1].bytes
                {
                    return Err(
                        "code publication does not restore its exact baseline version".into(),
                    );
                }
            } else if !system.code_versions.is_empty() {
                return Err("non-code system shape carries dynamic code versions".into());
            }
            for step in &system.restoration {
                let hart = step.hart_id as usize;
                if hart >= 2
                    || step.instruction_ordinal < fragment.seals[hart].body_start
                    || step.instruction_ordinal >= fragment.seals[hart].body_end
                    || !matches!(
                        step.operation.as_str(),
                        "code-baseline-store"
                            | "fence.i"
                            | "leaf-pte-baseline-store"
                            | "parent-pte-baseline-store"
                            | "sfence.vma-all"
                    )
                {
                    return Err(
                        "environment restoration is outside BODY or has an unknown effect".into(),
                    );
                }
            }
        }
        for hart in 0..2 {
            for (site, role) in fragment.instruction_roles[hart].iter().enumerate() {
                if (matches!(role, FragmentInstructionRole::ExpectedTrap)
                    != fragment.system.as_ref().is_some_and(|system| {
                        system.expected_traps.iter().any(|trap| {
                            trap.hart_id as usize == hart && trap.instruction_ordinal == site
                        })
                    }))
                    || matches!(
                        role,
                        FragmentInstructionRole::Poll | FragmentInstructionRole::Retry
                    ) != variable_sites[hart].contains(&site)
                {
                    return Err(
                        "a variable instruction role has no unique certified poll/retry window"
                            .into(),
                    );
                }
            }
            if fragment.accesses.iter().any(|access| {
                access.hart_id as usize == hart
                    && access.poll
                    && !fragment.polls.iter().any(|poll| {
                        poll.hart_id as usize == hart
                            && poll.load_ordinal == access.traceable_ordinal
                    })
            }) {
                return Err(
                    "a polling access has no declared variable-length protocol window".into(),
                );
            }
        }
    }
    for hart in 0..2 {
        let concatenated: Vec<_> = record
            .fragments
            .iter()
            .flat_map(|fragment| fragment.instruction_manifest[hart].iter())
            .collect();
        let pre = &record.hart_programs[hart].pre;
        if pre.len() < concatenated.len()
            || !concatenated
                .iter()
                .zip(pre.iter())
                .all(|(expected, actual)| *expected == actual)
        {
            return Err(format!(
                "hart {hart} does not contain the common sealed permutation"
            ));
        }
    }
    Ok(())
}
