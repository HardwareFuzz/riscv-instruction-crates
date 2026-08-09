//! Contracts shared by multi-hart generators and execution harnesses.
//!
//! The instruction generator deliberately does not guess platform behaviour from an
//! address or from a mnemonic.  These types make the memory object, PMA and finite
//! lifecycle assumptions explicit in a serialized plan.  A harness may provide a
//! stronger contract, but it must never silently upgrade one of the conservative
//! defaults below.
//! A harness must validate these contracts before materializing addresses or
//! launching harts. Scenario reports use mutually exclusive final states and
//! invariant checks so missing rows cannot be mistaken for passes.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// PMA/address domain for a shared object used by a multi-hart capsule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MultihartPmaDomain {
    /// Cacheable, coherent main memory.  This is the only default domain in
    /// which AMO/LRSC and ordinary RVWMO data observations may be requested.
    CacheableCoherentMainMemory,
    /// Cacheable memory for which coherence is not promised by the platform.
    CacheableNonCoherentMemory,
    /// Device/MMIO space.  CPU stores to this domain are not interchangeable
    /// with a RAM store and require a platform agent to give them meaning.
    Mmio,
    /// Writable/executable code storage used by an explicit self-modifying
    /// code contract.
    ExecutableCode,
    /// Page-table or translation metadata storage.
    PageTable,
}

impl MultihartPmaDomain {
    pub const fn is_main_memory(self) -> bool {
        matches!(
            self,
            Self::CacheableCoherentMainMemory | Self::CacheableNonCoherentMemory
        )
    }

    pub const fn is_cacheable(self) -> bool {
        !matches!(self, Self::Mmio)
    }

    pub const fn requires_platform_agent(self) -> bool {
        matches!(self, Self::Mmio | Self::ExecutableCode)
    }
}

impl Default for MultihartPmaDomain {
    fn default() -> Self {
        Self::CacheableCoherentMainMemory
    }
}

/// Ownership of a memory object.  A matching register number in two harts is
/// never enough to make an object shared; the object ownership must say so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MultihartMemoryOwnership {
    Shared,
    HartLocal,
    ExternalAgent,
}

impl Default for MultihartMemoryOwnership {
    fn default() -> Self {
        Self::Shared
    }
}

/// Relation between this object's virtual address and another object's
/// physical storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MultihartAliasRelation {
    NoAlias,
    SamePhysicalObject,
    VirtualSynonym,
    DistinctPhysicalObject,
}

impl Default for MultihartAliasRelation {
    fn default() -> Self {
        Self::NoAlias
    }
}

/// One typed memory object in a generated multi-hart layout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartMemoryObject {
    /// Stable identifier used by plans, reports and replay artifacts.
    pub object_id: String,
    /// `None` means that the provider has not supplied a virtual address for
    /// this metadata-only object yet.  It is intentionally not treated as
    /// zero.
    #[serde(default)]
    pub virtual_address: Option<u64>,
    /// Physical address is optional until the platform supplies a translation
    /// contract.  A virtual address is never silently reused as a physical
    /// address.
    #[serde(default)]
    pub physical_address: Option<u64>,
    pub size_bytes: u64,
    pub alignment_bytes: u32,
    #[serde(default)]
    pub pma: MultihartPmaDomain,
    #[serde(default)]
    pub ownership: MultihartMemoryOwnership,
    #[serde(default)]
    pub owner_hart: Option<u32>,
    #[serde(default)]
    pub alias_relation: MultihartAliasRelation,
    pub readable: bool,
    pub writable: bool,
    pub executable: bool,
    pub cacheable: bool,
    pub coherent: bool,
}

/// Conservative platform facts used to validate the object table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartMemoryLayoutContract {
    #[serde(default = "default_page_size")]
    pub page_size_bytes: u32,
    /// A cache-line relation is not legal without a caller-provided size.
    #[serde(default)]
    pub cache_block_size_bytes: Option<u32>,
    /// Whether the caller has supplied a VA-to-PA mapping for the objects.
    #[serde(default)]
    pub physical_addresses_declared: bool,
    /// Whether shared main memory is coherent for CPU harts.
    #[serde(default = "default_true")]
    pub shared_main_memory_coherent: bool,
    /// Whether a writable shared executable-text agent exists.
    #[serde(default)]
    pub writable_shared_text: bool,
    /// Whether an MMIO/device agent is available to give I/O accesses effects.
    #[serde(default)]
    pub mmio_agent: bool,
    /// Whether the harness provides a writable page-table object and its
    /// ordering/visibility contract.
    #[serde(default)]
    pub writable_page_tables: bool,
}

const fn default_page_size() -> u32 {
    4096
}

const fn default_true() -> bool {
    true
}

impl Default for MultihartMemoryLayoutContract {
    fn default() -> Self {
        Self {
            page_size_bytes: default_page_size(),
            cache_block_size_bytes: None,
            physical_addresses_declared: false,
            shared_main_memory_coherent: true,
            writable_shared_text: false,
            mmio_agent: false,
            writable_page_tables: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MultihartMemoryContractError {
    InvalidPageSize(u32),
    InvalidCacheBlockSize(u32),
    EmptyObjectId,
    InvalidObjectSize,
    InvalidObjectAlignment(u32),
    PhysicalAddressMissing(String),
    OwnerHartMissing(String),
    DomainRequiresAgent(String),
    DomainPropertyMismatch(String),
}

impl std::fmt::Display for MultihartMemoryContractError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidPageSize(value) => write!(
                f,
                "page_size_bytes must be a power of two >= 4096, got {value}"
            ),
            Self::InvalidCacheBlockSize(value) => write!(
                f,
                "cache_block_size_bytes must be a power of two >= 16, got {value}"
            ),
            Self::EmptyObjectId => f.write_str("memory object id must not be empty"),
            Self::InvalidObjectSize => f.write_str("memory object size must be nonzero"),
            Self::InvalidObjectAlignment(value) => write!(
                f,
                "memory object alignment must be a nonzero power of two, got {value}"
            ),
            Self::PhysicalAddressMissing(id) => {
                write!(f, "object `{id}` requires a declared physical address")
            }
            Self::OwnerHartMissing(id) => {
                write!(f, "hart-local object `{id}` must name its owner hart")
            }
            Self::DomainRequiresAgent(id) => {
                write!(f, "object `{id}` requires an explicit platform agent")
            }
            Self::DomainPropertyMismatch(id) => write!(
                f,
                "object `{id}` has properties incompatible with its PMA domain"
            ),
        }
    }
}

impl std::error::Error for MultihartMemoryContractError {}

impl MultihartMemoryLayoutContract {
    pub fn validate(&self) -> Result<(), MultihartMemoryContractError> {
        if self.page_size_bytes < 4096 || !self.page_size_bytes.is_power_of_two() {
            return Err(MultihartMemoryContractError::InvalidPageSize(
                self.page_size_bytes,
            ));
        }
        if let Some(bytes) = self.cache_block_size_bytes
            && (bytes < 16 || !bytes.is_power_of_two())
        {
            return Err(MultihartMemoryContractError::InvalidCacheBlockSize(bytes));
        }
        Ok(())
    }

    pub fn validate_object(
        &self,
        object: &MultihartMemoryObject,
    ) -> Result<(), MultihartMemoryContractError> {
        self.validate()?;
        if object.object_id.trim().is_empty() {
            return Err(MultihartMemoryContractError::EmptyObjectId);
        }
        if object.size_bytes == 0 {
            return Err(MultihartMemoryContractError::InvalidObjectSize);
        }
        if object.alignment_bytes == 0 || !object.alignment_bytes.is_power_of_two() {
            return Err(MultihartMemoryContractError::InvalidObjectAlignment(
                object.alignment_bytes,
            ));
        }
        if self.physical_addresses_declared && object.physical_address.is_none() {
            return Err(MultihartMemoryContractError::PhysicalAddressMissing(
                object.object_id.clone(),
            ));
        }
        if object.ownership == MultihartMemoryOwnership::HartLocal && object.owner_hart.is_none() {
            return Err(MultihartMemoryContractError::OwnerHartMissing(
                object.object_id.clone(),
            ));
        }
        if object.pma.requires_platform_agent()
            && !match object.pma {
                MultihartPmaDomain::Mmio => self.mmio_agent,
                MultihartPmaDomain::ExecutableCode => self.writable_shared_text,
                _ => true,
            }
        {
            return Err(MultihartMemoryContractError::DomainRequiresAgent(
                object.object_id.clone(),
            ));
        }
        let properties_match = match object.pma {
            MultihartPmaDomain::CacheableCoherentMainMemory => {
                object.cacheable && object.coherent && !object.executable
            }
            MultihartPmaDomain::CacheableNonCoherentMemory => object.cacheable && !object.coherent,
            MultihartPmaDomain::Mmio => !object.cacheable && !object.executable,
            MultihartPmaDomain::ExecutableCode => object.executable && object.writable,
            MultihartPmaDomain::PageTable => {
                object.readable && object.writable && !object.executable
            }
        };
        if !properties_match {
            return Err(MultihartMemoryContractError::DomainPropertyMismatch(
                object.object_id.clone(),
            ));
        }
        Ok(())
    }
}

/// One finite lifecycle phase for a generated hart.  The labels are stable
/// metadata; a harness may render them differently but must preserve ordering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartHartLifecycle {
    pub hart_id: u32,
    pub target_slot: Option<usize>,
    pub trace_id: u64,
    pub boot_label: String,
    pub pre_target_label: String,
    pub target_label: String,
    pub publish_done_label: String,
    pub post_barrier_observer_label: String,
    pub marker_label: String,
    pub park_label: String,
}

/// One explicit wait-for edge in the generated lifecycle.  The edge is not a
/// promise about memory ordering: it records only that the waiter may poll a
/// peer-owned progress word before continuing.  Every edge carries its own
/// finite budget, so even a cyclic rendezvous graph has a deterministic
/// timeout escape instead of becoming a generator-created deadlock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartWaitEdge {
    pub waiter_hart_id: u32,
    pub awaited_hart_id: u32,
    pub poll_budget: u32,
    pub timeout_label: String,
}

/// Reusable finite barrier/lifecycle description.  It is intentionally
/// independent of a simulator and can therefore be embedded in replay files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartLifecyclePlan {
    pub schema_version: u32,
    pub hart_count: u32,
    pub poll_budget: u32,
    pub completion_owner_hart: u32,
    pub barrier_object_id: String,
    pub completion_object_id: String,
    pub all_harts_must_publish_done: bool,
    pub generator_waits_are_bounded: bool,
    /// Every hart is listed explicitly to make the independent escape path
    /// auditable by a renderer.  A renderer must never infer a missing hart
    /// or silently park it in another hart's completion path.
    #[serde(default)]
    pub independent_exit_harts: Vec<u32>,
    /// Finite wait-for edges used by the start/completion rendezvous.
    /// `poll_budget > 0` is part of the type-level execution contract.
    #[serde(default)]
    pub wait_edges: Vec<MultihartWaitEdge>,
    pub harts: Vec<MultihartHartLifecycle>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MultihartLifecycleError {
    InvalidHartCount(u32),
    InvalidPollBudget,
    InvalidOwner { owner: u32, hart_count: u32 },
    HartTableMismatch { expected: usize, actual: usize },
    InvalidWaitEdge,
    InvalidHartRecord,
    DuplicateTraceId(u64),
    DuplicateLifecycleLabel(String),
}

impl std::fmt::Display for MultihartLifecycleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidHartCount(count) => write!(f, "hart_count must be in 1..=64, got {count}"),
            Self::InvalidPollBudget => f.write_str("poll_budget must be nonzero"),
            Self::InvalidOwner { owner, hart_count } => write!(
                f,
                "completion owner hart {owner} is outside 0..{hart_count}"
            ),
            Self::HartTableMismatch { expected, actual } => write!(
                f,
                "lifecycle hart table has {actual} entries, expected {expected}"
            ),
            Self::InvalidWaitEdge => f.write_str(
                "lifecycle wait edge must name two distinct in-range harts, use a nonzero finite poll budget, and provide a timeout label",
            ),
            Self::InvalidHartRecord => f.write_str(
                "lifecycle hart records must cover every hart exactly once and use non-empty labels",
            ),
            Self::DuplicateTraceId(trace_id) => {
                write!(f, "lifecycle trace id {trace_id} appears more than once")
            }
            Self::DuplicateLifecycleLabel(label) => {
                write!(f, "lifecycle label `{label}` appears more than once")
            }
        }
    }
}

impl std::error::Error for MultihartLifecycleError {}

impl MultihartLifecyclePlan {
    pub const SCHEMA_VERSION: u32 = 1;

    pub fn new(
        hart_count: u32,
        poll_budget: u32,
        completion_owner_hart: u32,
    ) -> Result<Self, MultihartLifecycleError> {
        if !(1..=64).contains(&hart_count) {
            return Err(MultihartLifecycleError::InvalidHartCount(hart_count));
        }
        if poll_budget == 0 {
            return Err(MultihartLifecycleError::InvalidPollBudget);
        }
        if completion_owner_hart >= hart_count {
            return Err(MultihartLifecycleError::InvalidOwner {
                owner: completion_owner_hart,
                hart_count,
            });
        }
        let harts = (0..hart_count)
            .map(|hart_id| MultihartHartLifecycle {
                hart_id,
                target_slot: None,
                trace_id: hart_id as u64 + 1,
                boot_label: format!(".Lriscv_lifecycle_h{hart_id}_boot"),
                pre_target_label: format!(".Lriscv_lifecycle_h{hart_id}_pre_target"),
                target_label: format!(".Lriscv_lifecycle_h{hart_id}_target"),
                publish_done_label: format!(".Lriscv_lifecycle_h{hart_id}_publish_done"),
                post_barrier_observer_label: format!(
                    ".Lriscv_lifecycle_h{hart_id}_post_barrier_observer"
                ),
                marker_label: format!(".Lriscv_lifecycle_h{hart_id}_marker"),
                park_label: format!(".Lriscv_lifecycle_h{hart_id}_park"),
            })
            .collect();
        let independent_exit_harts = (0..hart_count).collect::<Vec<_>>();
        // Build the completion graph relative to the actual owner.  The
        // owner is not required to be hart 0: iterating `1..hart_count`
        // would make the owner wait on itself when a non-zero owner is
        // selected, which is rejected by the lifecycle validator and would
        // make otherwise valid plans impossible to replay.
        let non_owner_harts = (0..hart_count).filter(|hart_id| *hart_id != completion_owner_hart);
        let wait_edges = non_owner_harts
            .flat_map(|hart_id| {
                [
                    MultihartWaitEdge {
                        waiter_hart_id: hart_id,
                        awaited_hart_id: completion_owner_hart,
                        poll_budget,
                        timeout_label: format!(".Lriscv_lifecycle_h{hart_id}_start_timeout"),
                    },
                    MultihartWaitEdge {
                        waiter_hart_id: completion_owner_hart,
                        awaited_hart_id: hart_id,
                        poll_budget,
                        timeout_label: format!(
                            ".Lriscv_lifecycle_h{completion_owner_hart}_done_timeout_h{hart_id}"
                        ),
                    },
                ]
            })
            .collect();
        Ok(Self {
            schema_version: Self::SCHEMA_VERSION,
            hart_count,
            poll_budget,
            completion_owner_hart,
            barrier_object_id: "multihart.start_barrier".to_string(),
            completion_object_id: "multihart.completion".to_string(),
            all_harts_must_publish_done: true,
            generator_waits_are_bounded: true,
            independent_exit_harts,
            wait_edges,
            harts,
        })
    }

    pub fn validate(&self) -> Result<(), MultihartLifecycleError> {
        let expected = Self::new(
            self.hart_count,
            self.poll_budget,
            self.completion_owner_hart,
        )?;
        if self.harts.len() != expected.harts.len() {
            return Err(MultihartLifecycleError::HartTableMismatch {
                expected: expected.harts.len(),
                actual: self.harts.len(),
            });
        }
        let mut trace_ids = std::collections::BTreeSet::new();
        let mut labels = std::collections::BTreeSet::new();
        for (expected_hart_id, hart) in self.harts.iter().enumerate() {
            if hart.hart_id != expected_hart_id as u32 || hart.trace_id == 0 {
                return Err(MultihartLifecycleError::InvalidHartRecord);
            }
            if !trace_ids.insert(hart.trace_id) {
                return Err(MultihartLifecycleError::DuplicateTraceId(hart.trace_id));
            }
            for label in [
                &hart.boot_label,
                &hart.pre_target_label,
                &hart.target_label,
                &hart.publish_done_label,
                &hart.post_barrier_observer_label,
                &hart.marker_label,
                &hart.park_label,
            ] {
                if label.trim().is_empty() {
                    return Err(MultihartLifecycleError::InvalidHartRecord);
                }
                if !labels.insert(label.clone()) {
                    return Err(MultihartLifecycleError::DuplicateLifecycleLabel(
                        label.clone(),
                    ));
                }
            }
        }
        if !self.generator_waits_are_bounded {
            return Err(MultihartLifecycleError::InvalidPollBudget);
        }
        // `independent_exit_harts` was added after schema version 1 plans had
        // already been persisted.  An absent field deserializes to an empty
        // vector and is accepted for backwards compatibility; a present,
        // non-empty vector must still be exact so a malformed new plan cannot
        // hide an exit path.
        let expected_independent_exit_harts = (0..self.hart_count).collect::<Vec<_>>();
        if !self.independent_exit_harts.is_empty()
            && self.independent_exit_harts != expected_independent_exit_harts
        {
            return Err(MultihartLifecycleError::HartTableMismatch {
                expected: self.hart_count as usize,
                actual: self.independent_exit_harts.len(),
            });
        }
        for edge in &self.wait_edges {
            if edge.waiter_hart_id >= self.hart_count
                || edge.awaited_hart_id >= self.hart_count
                || edge.waiter_hart_id == edge.awaited_hart_id
                || edge.poll_budget == 0
                || edge.timeout_label.trim().is_empty()
            {
                return Err(MultihartLifecycleError::InvalidWaitEdge);
            }
        }
        // A new lifecycle generated for N>1 harts has exactly two finite
        // edges per non-owner: one bounded start observation by the
        // secondary hart and one bounded completion observation by the owner.
        // This rejects accidentally missing escape paths while preserving
        // backwards compatibility for legacy one-hart or explicitly empty
        // wait-edge records.
        if self.hart_count > 1 && !self.wait_edges.is_empty() {
            let expected_edge_count = (self.hart_count as usize - 1) * 2;
            if self.wait_edges.len() != expected_edge_count {
                return Err(MultihartLifecycleError::InvalidWaitEdge);
            }
            let mut edge_keys = std::collections::BTreeSet::new();
            let mut timeout_labels = std::collections::BTreeSet::new();
            for edge in &self.wait_edges {
                if !edge_keys.insert((edge.waiter_hart_id, edge.awaited_hart_id))
                    || !timeout_labels.insert(edge.timeout_label.clone())
                {
                    return Err(MultihartLifecycleError::InvalidWaitEdge);
                }
            }
            for hart_id in 0..self.hart_count {
                if hart_id == self.completion_owner_hart {
                    continue;
                }
                let secondary_waits_for_owner =
                    edge_keys.contains(&(hart_id, self.completion_owner_hart));
                let owner_waits_for_secondary =
                    edge_keys.contains(&(self.completion_owner_hart, hart_id));
                if !secondary_waits_for_owner || !owner_waits_for_secondary {
                    return Err(MultihartLifecycleError::InvalidWaitEdge);
                }
            }
        }
        Ok(())
    }
}

impl Default for MultihartLifecyclePlan {
    fn default() -> Self {
        Self::new(1, 1, 0).expect("default lifecycle plan is valid")
    }
}

/// Stable final state for a multi-hart/property scenario report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MultihartScenarioStatus {
    Pass,
    CapabilityUnsupported,
    MissingPlatformContract,
    ModelOrPlatformUnavailable,
    ExpectedExceptionObserved,
    ForbiddenOutcome,
    HarnessProtocolFailed,
    AssemblerUnsupported,
    SpikeUnsupported,
    TimeoutOrHang,
    NormalExitFailed,
    NonfunctionalNotMeasured,
}

impl MultihartScenarioStatus {
    pub const ALL: [Self; 12] = [
        Self::Pass,
        Self::CapabilityUnsupported,
        Self::MissingPlatformContract,
        Self::ModelOrPlatformUnavailable,
        Self::ExpectedExceptionObserved,
        Self::ForbiddenOutcome,
        Self::HarnessProtocolFailed,
        Self::AssemblerUnsupported,
        Self::SpikeUnsupported,
        Self::TimeoutOrHang,
        Self::NormalExitFailed,
        Self::NonfunctionalNotMeasured,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::CapabilityUnsupported => "CAPABILITY_UNSUPPORTED",
            Self::MissingPlatformContract => "MISSING_PLATFORM_CONTRACT",
            Self::ModelOrPlatformUnavailable => "MODEL_OR_PLATFORM_UNAVAILABLE",
            Self::ExpectedExceptionObserved => "EXPECTED_EXCEPTION_OBSERVED",
            Self::ForbiddenOutcome => "FORBIDDEN_OUTCOME",
            Self::HarnessProtocolFailed => "HARNESS_PROTOCOL_FAILED",
            Self::AssemblerUnsupported => "ASSEMBLER_UNSUPPORTED",
            Self::SpikeUnsupported => "SPIKE_UNSUPPORTED",
            Self::TimeoutOrHang => "TIMEOUT_OR_HANG",
            Self::NormalExitFailed => "NORMAL_EXIT_FAILED",
            Self::NonfunctionalNotMeasured => "NONFUNCTIONAL_NOT_MEASURED",
        }
    }
}

/// One machine-readable multi-hart scenario result.  The instruction catalog
/// audit remains a separate denominator; this record is for concurrency and
/// platform-property capsules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartScenarioRecord {
    pub stable_id: String,
    pub family: String,
    pub instruction: Option<String>,
    pub hart_count: u32,
    pub generation_seed: u64,
    pub schedule_seed: u64,
    pub exact_extension_set: Vec<String>,
    pub status: MultihartScenarioStatus,
    pub target_markers_reached: Vec<bool>,
    pub final_normal_exit: bool,
    #[serde(default)]
    pub artifact_paths: Vec<String>,
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartScenarioSummary {
    pub catalog_total: usize,
    pub reported_total: usize,
    pub silently_omitted: usize,
    pub status_counts: BTreeMap<MultihartScenarioStatus, usize>,
    pub normal_exit: usize,
    pub mutually_exclusive_status_total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartScenarioReport {
    pub schema_version: u32,
    pub summary: MultihartScenarioSummary,
    pub records: Vec<MultihartScenarioRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MultihartScenarioInvariantError {
    CatalogTotalMismatch {
        expected: usize,
        actual: usize,
    },
    DuplicateStableId(String),
    ReportedTotalMismatch {
        expected: usize,
        actual: usize,
    },
    SilentlyOmitted(usize),
    StatusTotalMismatch {
        expected: usize,
        actual: usize,
    },
    StatusCountsMismatch,
    NormalExitCountMismatch {
        expected: usize,
        actual: usize,
    },
    TargetMarkerCountMismatch {
        stable_id: String,
        expected: usize,
        actual: usize,
    },
}

impl std::fmt::Display for MultihartScenarioInvariantError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CatalogTotalMismatch { expected, actual } => {
                write!(f, "catalog_total must be {expected}, got {actual}")
            }
            Self::DuplicateStableId(id) => {
                write!(f, "scenario stable id `{id}` appears more than once")
            }
            Self::ReportedTotalMismatch { expected, actual } => {
                write!(f, "reported_total must be {expected}, got {actual}")
            }
            Self::SilentlyOmitted(count) => write!(f, "silently_omitted must be zero, got {count}"),
            Self::StatusTotalMismatch { expected, actual } => write!(
                f,
                "mutually exclusive status total must be {expected}, got {actual}"
            ),
            Self::StatusCountsMismatch => {
                f.write_str("status_counts does not match the records' final statuses")
            }
            Self::NormalExitCountMismatch { expected, actual } => {
                write!(f, "normal_exit count must be {expected}, got {actual}")
            }
            Self::TargetMarkerCountMismatch {
                stable_id,
                expected,
                actual,
            } => write!(
                f,
                "scenario `{stable_id}` has {actual} marker results, expected {expected}"
            ),
        }
    }
}

impl std::error::Error for MultihartScenarioInvariantError {}

impl MultihartScenarioReport {
    pub const SCHEMA_VERSION: u32 = 1;

    pub fn from_records(
        catalog_total: usize,
        records: Vec<MultihartScenarioRecord>,
    ) -> Result<Self, MultihartScenarioInvariantError> {
        let mut ids = std::collections::BTreeSet::new();
        for record in &records {
            if !ids.insert(record.stable_id.clone()) {
                return Err(MultihartScenarioInvariantError::DuplicateStableId(
                    record.stable_id.clone(),
                ));
            }
        }
        let reported_total = records.len();
        let silently_omitted = catalog_total.saturating_sub(ids.len());
        let mut status_counts = BTreeMap::new();
        let mut normal_exit = 0;
        for record in &records {
            *status_counts.entry(record.status).or_insert(0) += 1;
            if record.final_normal_exit {
                normal_exit += 1;
            }
        }
        let report = Self {
            schema_version: Self::SCHEMA_VERSION,
            summary: MultihartScenarioSummary {
                catalog_total,
                reported_total,
                silently_omitted,
                status_counts,
                normal_exit,
                mutually_exclusive_status_total: reported_total,
            },
            records,
        };
        report.validate()?;
        Ok(report)
    }

    pub fn validate(&self) -> Result<(), MultihartScenarioInvariantError> {
        if self.summary.catalog_total != self.records.len() {
            return Err(MultihartScenarioInvariantError::CatalogTotalMismatch {
                expected: self.records.len(),
                actual: self.summary.catalog_total,
            });
        }
        if self.summary.reported_total != self.records.len() {
            return Err(MultihartScenarioInvariantError::ReportedTotalMismatch {
                expected: self.records.len(),
                actual: self.summary.reported_total,
            });
        }
        let mut ids = std::collections::BTreeSet::new();
        for record in &self.records {
            if !ids.insert(record.stable_id.clone()) {
                return Err(MultihartScenarioInvariantError::DuplicateStableId(
                    record.stable_id.clone(),
                ));
            }
            if record.target_markers_reached.len() != record.hart_count as usize {
                return Err(MultihartScenarioInvariantError::TargetMarkerCountMismatch {
                    stable_id: record.stable_id.clone(),
                    expected: record.hart_count as usize,
                    actual: record.target_markers_reached.len(),
                });
            }
        }
        if self.summary.silently_omitted != 0 {
            return Err(MultihartScenarioInvariantError::SilentlyOmitted(
                self.summary.silently_omitted,
            ));
        }
        let mut expected_status_counts = BTreeMap::new();
        let mut expected_normal_exit = 0;
        for record in &self.records {
            *expected_status_counts.entry(record.status).or_insert(0) += 1;
            if record.final_normal_exit {
                expected_normal_exit += 1;
            }
        }
        if self.summary.status_counts != expected_status_counts {
            return Err(MultihartScenarioInvariantError::StatusCountsMismatch);
        }
        if self.summary.normal_exit != expected_normal_exit {
            return Err(MultihartScenarioInvariantError::NormalExitCountMismatch {
                expected: expected_normal_exit,
                actual: self.summary.normal_exit,
            });
        }
        let status_total = self.summary.status_counts.values().sum::<usize>();
        if status_total != self.summary.mutually_exclusive_status_total
            || status_total != self.summary.reported_total
        {
            return Err(MultihartScenarioInvariantError::StatusTotalMismatch {
                expected: self.summary.reported_total,
                actual: status_total,
            });
        }
        Ok(())
    }

    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn to_markdown(&self) -> String {
        let mut out = String::from("# Multi-hart scenario report\n\n");
        out.push_str("| Field | Value |\n| --- | ---: |\n");
        out.push_str(&format!(
            "| catalog_total | {} |\n",
            self.summary.catalog_total
        ));
        out.push_str(&format!(
            "| reported_total | {} |\n",
            self.summary.reported_total
        ));
        out.push_str(&format!(
            "| silently_omitted | {} |\n",
            self.summary.silently_omitted
        ));
        out.push_str(&format!(
            "| normal_exit | {} |\n\n",
            self.summary.normal_exit
        ));
        out.push_str("## Status counts\n\n| Status | Count |\n| --- | ---: |\n");
        for status in MultihartScenarioStatus::ALL {
            let count = self
                .summary
                .status_counts
                .get(&status)
                .copied()
                .unwrap_or(0);
            out.push_str(&format!("| {} | {count} |\n", status.as_str()));
        }
        out.push_str("\n## Records\n\n| Stable ID | Family | Harts | Status | Exit |\n| --- | --- | ---: | --- | --- |\n");
        for record in &self.records {
            out.push_str(&format!(
                "| `{}` | `{}` | {} | {:?} | {} |\n",
                record.stable_id,
                record.family,
                record.hart_count,
                record.status.as_str(),
                record.final_normal_exit
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, status: MultihartScenarioStatus) -> MultihartScenarioRecord {
        MultihartScenarioRecord {
            stable_id: id.to_string(),
            family: "amo".to_string(),
            instruction: Some("amoadd.w".to_string()),
            hart_count: 2,
            generation_seed: 1,
            schedule_seed: 2,
            exact_extension_set: vec!["I".to_string(), "Zaamo".to_string()],
            status,
            target_markers_reached: vec![true, true],
            final_normal_exit: status == MultihartScenarioStatus::Pass,
            artifact_paths: Vec::new(),
            detail: None,
        }
    }

    #[test]
    fn memory_contract_rejects_identity_physical_assumption() {
        let contract = MultihartMemoryLayoutContract {
            physical_addresses_declared: true,
            ..MultihartMemoryLayoutContract::default()
        };
        let object = MultihartMemoryObject {
            object_id: "shared.data".to_string(),
            virtual_address: Some(0x8000),
            physical_address: None,
            size_bytes: 8,
            alignment_bytes: 8,
            pma: MultihartPmaDomain::CacheableCoherentMainMemory,
            ownership: MultihartMemoryOwnership::Shared,
            owner_hart: None,
            alias_relation: MultihartAliasRelation::NoAlias,
            readable: true,
            writable: true,
            executable: false,
            cacheable: true,
            coherent: true,
        };
        assert!(matches!(
            contract.validate_object(&object),
            Err(MultihartMemoryContractError::PhysicalAddressMissing(_))
        ));
    }

    #[test]
    fn lifecycle_labels_and_budget_are_stable_and_finite() {
        let plan = MultihartLifecyclePlan::new(4, 17, 0).expect("valid lifecycle");
        plan.validate().expect("lifecycle validates");
        assert_eq!(plan.harts.len(), 4);
        assert_eq!(plan.harts[2].target_label, ".Lriscv_lifecycle_h2_target");
        assert!(plan.generator_waits_are_bounded);
        assert_eq!(plan.independent_exit_harts, vec![0, 1, 2, 3]);
        assert_eq!(plan.wait_edges.len(), 6);
        assert!(plan.wait_edges.iter().all(|edge| edge.poll_budget == 17));
    }

    #[test]
    fn lifecycle_supports_a_nonzero_completion_owner_without_self_wait_edges() {
        let plan = MultihartLifecyclePlan::new(4, 17, 2).expect("valid nonzero owner");
        plan.validate().expect("nonzero owner lifecycle validates");
        assert_eq!(plan.completion_owner_hart, 2);
        assert_eq!(plan.wait_edges.len(), 6);
        assert!(
            plan.wait_edges
                .iter()
                .all(|edge| edge.waiter_hart_id != edge.awaited_hart_id)
        );
        assert!(
            plan.wait_edges
                .iter()
                .any(|edge| { edge.waiter_hart_id == 2 && edge.awaited_hart_id == 0 })
        );
        assert!(
            plan.wait_edges
                .iter()
                .any(|edge| { edge.waiter_hart_id == 0 && edge.awaited_hart_id == 2 })
        );
    }

    #[test]
    fn lifecycle_rejects_duplicate_trace_ids_and_labels() {
        let mut duplicate_trace = MultihartLifecyclePlan::new(2, 17, 0).expect("valid lifecycle");
        duplicate_trace.harts[1].trace_id = duplicate_trace.harts[0].trace_id;
        assert_eq!(
            duplicate_trace.validate(),
            Err(MultihartLifecycleError::DuplicateTraceId(1))
        );

        let mut duplicate_label = MultihartLifecyclePlan::new(2, 17, 0).expect("valid lifecycle");
        duplicate_label.harts[1].marker_label = duplicate_label.harts[0].marker_label.clone();
        assert_eq!(
            duplicate_label.validate(),
            Err(MultihartLifecycleError::DuplicateLifecycleLabel(
                ".Lriscv_lifecycle_h0_marker".to_string()
            ))
        );

        let mut malformed_record = MultihartLifecyclePlan::new(2, 17, 0).expect("valid lifecycle");
        malformed_record.harts[1].hart_id = 7;
        assert_eq!(
            malformed_record.validate(),
            Err(MultihartLifecycleError::InvalidHartRecord)
        );
    }

    #[test]
    fn lifecycle_accepts_legacy_json_without_new_exit_hart_field() {
        let plan = MultihartLifecyclePlan::new(3, 9, 1).expect("valid lifecycle");
        let mut value = serde_json::to_value(&plan).expect("serialize lifecycle");
        value
            .as_object_mut()
            .expect("lifecycle object")
            .remove("independent_exit_harts");
        let legacy: MultihartLifecyclePlan =
            serde_json::from_value(value).expect("legacy lifecycle JSON remains readable");
        assert!(legacy.independent_exit_harts.is_empty());
        legacy
            .validate()
            .expect("legacy lifecycle remains structurally valid");
    }

    #[test]
    fn lifecycle_rejects_unbounded_or_malformed_wait_edges() {
        let mut plan = MultihartLifecyclePlan::new(2, 7, 0).expect("valid lifecycle");
        plan.wait_edges[0].poll_budget = 0;
        assert_eq!(
            plan.validate(),
            Err(MultihartLifecycleError::InvalidWaitEdge)
        );

        let mut plan = MultihartLifecyclePlan::new(2, 7, 0).expect("valid lifecycle");
        plan.independent_exit_harts = vec![0];
        assert!(matches!(
            plan.validate(),
            Err(MultihartLifecycleError::HartTableMismatch { .. })
        ));

        let mut incomplete = MultihartLifecyclePlan::new(3, 7, 0).expect("valid lifecycle");
        incomplete.wait_edges.pop();
        assert_eq!(
            incomplete.validate(),
            Err(MultihartLifecycleError::InvalidWaitEdge)
        );

        let mut duplicate = MultihartLifecyclePlan::new(2, 7, 0).expect("valid lifecycle");
        duplicate.wait_edges[1].waiter_hart_id = duplicate.wait_edges[0].waiter_hart_id;
        duplicate.wait_edges[1].awaited_hart_id = duplicate.wait_edges[0].awaited_hart_id;
        assert_eq!(
            duplicate.validate(),
            Err(MultihartLifecycleError::InvalidWaitEdge)
        );
    }

    #[test]
    fn scenario_report_requires_one_record_per_denominator_entry() {
        let report = MultihartScenarioReport::from_records(
            2,
            vec![
                record("amo/0", MultihartScenarioStatus::Pass),
                record("amo/1", MultihartScenarioStatus::SpikeUnsupported),
            ],
        )
        .expect("complete report");
        report.validate().expect("report invariants");
        assert_eq!(report.summary.silently_omitted, 0);
        assert_eq!(report.summary.status_counts.values().sum::<usize>(), 2);
        assert!(
            report
                .to_json_pretty()
                .expect("json")
                .contains("silently_omitted")
        );
        assert!(report.to_markdown().contains("SPIKE_UNSUPPORTED"));
    }

    #[test]
    fn scenario_report_rejects_duplicate_stable_ids() {
        let error = MultihartScenarioReport::from_records(
            2,
            vec![
                record("duplicate", MultihartScenarioStatus::Pass),
                record("duplicate", MultihartScenarioStatus::Pass),
            ],
        )
        .expect_err("duplicate ids must be rejected");
        assert!(matches!(
            error,
            MultihartScenarioInvariantError::DuplicateStableId(_)
        ));
    }

    #[test]
    fn scenario_report_rejects_tampered_counts_and_marker_shape() {
        let mut report = MultihartScenarioReport::from_records(
            1,
            vec![record("amo/0", MultihartScenarioStatus::Pass)],
        )
        .expect("complete report");
        report.summary.normal_exit = 0;
        assert!(matches!(
            report.validate(),
            Err(MultihartScenarioInvariantError::NormalExitCountMismatch { .. })
        ));

        let mut report = MultihartScenarioReport::from_records(
            1,
            vec![record("amo/0", MultihartScenarioStatus::Pass)],
        )
        .expect("complete report");
        report.summary.status_counts.clear();
        assert!(matches!(
            report.validate(),
            Err(MultihartScenarioInvariantError::StatusCountsMismatch)
        ));

        let mut report = MultihartScenarioReport::from_records(
            1,
            vec![record("amo/0", MultihartScenarioStatus::Pass)],
        )
        .expect("complete report");
        report.records[0].target_markers_reached.clear();
        assert!(matches!(
            report.validate(),
            Err(MultihartScenarioInvariantError::TargetMarkerCountMismatch { .. })
        ));
    }
}
