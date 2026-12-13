//! Request-facing inventory of the randomized slots and protected cores for
//! the B0-B4/S01-S22 handbook scenes.
//!
//! This registry describes current generator seams and supplies the contracts
//! enforced against materialized sealed spans. It does not authorize new
//! insertion points. Runtime exercise remains unknown to this generator-side
//! report.

use std::collections::{BTreeMap, BTreeSet};

use riscv_instruction_schema::MemoryConcurrencyClass;
use riscv_instruction_types::{
    FragmentCodeVersionMode, FragmentInstructionRole, FragmentKind,
    FragmentPlanRecord, RegisterBank, RuntimeOperandAccess, RuntimeOperandUsage,
};
use serde::{Deserialize, Serialize};

use crate::RiscvInstruction;
use crate::march_util::InstructionMetadataLookup;

use super::coverage::FragmentShapeCoverage;
use super::effect::PairFragment;
use super::kinds::system::{
    EXPECTED_PAGE_FAULT_RECOVERY_SPAN_ID, S19_FAULT_VALUE_PRODUCER_SPAN_ID,
    S19_RESTORED_PAGE_POSTLOAD_SPAN_ID,
};
use super::emitter::{
    B2_TABLE_INIT_PRODUCER_SPAN_PREFIX,
    BYTE_LANE_RANDOM_ITERATION_SPAN_PREFIX, BYTE_LANE_RANDOM_PRODUCER_SPAN_PREFIX,
    INTEGER_DATAFLOW_SPAN_ID,
    ORDERED_SHARED_LOAD_CONSUMER_STEP_SPAN_ID,
    ORDERED_SHARED_STORE_PAYLOAD_CONSUMER_SPAN_ID,
    ORDERED_SHARED_STORE_PAYLOAD_CONSUMER_STEP_SPAN_ID,
    REG_LOCAL_CALL_V23_SPAN_ID, REG_LOCAL_INDIRECT_CALL_V31_SPAN_ID,
    REGISTER_CHAIN_BODY_SPAN_ID,
    S07_KNOWN_IMAGE_ITERATION_SPAN_PREFIX, S07_KNOWN_IMAGE_RANDOM_FLOW_SPAN_ID,
    S07_KNOWN_IMAGE_RESULT_CONSUMER_SPAN_ID,
    S15_LRSC_AUX_CONSUMER_SPAN_ID, S15_LRSC_AUX_PRELUDE_SPAN_ID,
    S16_CAS_PAYLOAD_PRODUCER_SPAN_ID, S16_CAS_PAYLOAD_PRODUCER_STEP_SPAN_PREFIX,
    S16_CAS_READBACK_CONSUMER_SPAN_ID, S16_CAS_READBACK_CONSUMER_STEP_SPAN_PREFIX,
    S16_CAS_RESULT_CONSUMER_SPAN_ID, S16_CAS_RESULT_CONSUMER_STEP_SPAN_PREFIX,
    S12_PPO13_PRODUCER_V34_SPAN_ID,
    S04_STATIC_ALIAS_CONSUMER_SPAN_PREFIX, SceneEmissionSpan,
    FALSE_SHARING_OWNER_STEP_SPAN_PREFIX,
    FALSE_SHARING_SCRATCH_CONSUMER_SPAN_PREFIX,
    FALSE_SHARING_SCRATCH_LOAD_SPAN_PREFIX,
    FALSE_SHARING_PEER_CONSUMER_SPAN_PREFIX, VECTOR_POST_RESTORE_GPR_CONSUMER_SPAN_ID,
    VECTOR_CSR_ALIAS_DATAFLOW_SPAN_ID,
    VECTOR_PRIVATE_ROUNDTRIP_SPAN_ID,
    SHARED_TABLE_READ_ITERATION_SPAN_PREFIX,
};
use super::scenarios::FragmentScenario;
use super::spec::{
    FragmentProgramRequest, FragmentRandomization, FragmentRngScheme, FragmentSpec,
    IntegerAluShape, integer_alu_shape, randomized_focused_integer_alu_shape,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FragmentRandomSlotCategory {
    Dataflow,
    PrivateRw,
    Producer,
    Ppo13AddressProducer,
    Consumer,
    Interference,
    SystemTest,
    NoRandom,
    EdgeRewrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FragmentRandomSlotStatus {
    Open,
    CapabilityGated,
    Locked,
}

/// Architectural effect families permitted by a slot contract and checked
/// against every architectural instruction in that slot's sealed range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FragmentScenarioSlotEffectFamily {
    GprArithmetic,
    ScalarLoad,
    ScalarStore,
    Atomic,
    FloatingPoint,
    Vector,
    CsrState,
    SystemCode,
    PageTable,
    ControlFlow,
    MemoryOrdering,
}

/// Evidence status for a slot contract.
///
/// Generation-time structural enforcement and runtime exercise are separate
/// evidence levels. `SealedGenerationContractEnforced` means the canonical
/// fragment validator rebound every randomized site to one materialized slot
/// and checked its permitted architectural effect families, GPR destinations,
/// and byte-write ranges. `SealedSceneRuntimeAttested` is reserved for
/// downstream reports that have replayed the sealed typed stream, rebound the
/// concrete Scene slot sites to the linked image, and observed every bound
/// site normally on every provider and hart. Missing or legacy evidence
/// remains `Unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FragmentScenarioSlotEnforcementStatus {
    /// The evidence needed to decide whether this concrete slot contract was
    /// enforced is absent, stale, or incomplete.
    Unknown,
    #[default]
    /// A policy annotation exists, but there is no concrete sealed/runtime
    /// evidence that it was enforced for this instance.
    AnnotationOnlyNotAttested,
    /// Every materialized randomized source site was uniquely bound to an
    /// open contract and passed the canonical sealed-fragment structural
    /// effect/frame/range checks. Runtime exercise is still unobserved.
    SealedGenerationContractEnforced,
    /// The persisted Scene contract was replay-validated against the typed
    /// stream and all concrete slot sites were bound and normally observed.
    SealedSceneRuntimeAttested,
}

/// Trap/termination policy declared for one concrete slot category. This is
/// serialized contract input for sealed validators and coverage reports; it
/// does not by itself authorize the existing exception-skip mechanism.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FragmentScenarioSlotTrapPolicy {
    RequiredNormal,
    ExistingRandomSkipPolicy,
    FixedExpectedFaultWithNormalRecovery,
    NoRandomInstruction,
}

/// Stable machine-readable identity of the proof/dataflow relation owned by
/// a handbook scenario. This identifies the obligation; it does not claim
/// that a trace observed a particular RVWMO reads-from edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FragmentScenarioProtectedRelationship {
    FixedSuccessorLiveIns,
    PrivateAddressAndStoreData,
    SharedTableInitAndLoadConsumer,
    FrozenSharedImageLoadConsumer,
    StableUpdateImage,
    PeerRoundTripPayload,
    ByteLaneOwnershipAndJoin,
    StoreMergeReadFrom,
    ForwardingGuardReadFrom,
    VaToPaAlias,
    SplitAccessImage,
    PeerWordAfterJoin,
    CorrPublicationAndObservation,
    DataDependencyCycle,
    ControlDependencyCycle,
    Ppo13AddressDependency,
    Ppo12StoreForward,
    AmoReadbackDependency,
    LrScSuccessfulReadback,
    SuccessfulCasResults,
    CodePublicationRestore,
    TranslationLifecycle,
    ExpectedFaultRecovery,
    CmoImagePreservation,
    FloatingPointStateFlow,
    VectorStateFlow,
}

/// Per-slot import/export and frame-condition contract. String facts are
/// stable logical names; concrete register, instruction, and byte bindings
/// are reconstructed from the sealed typed stream before this contract is
/// admitted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FragmentScenarioSlotContract {
    /// Stable scenario/variant/category key for this annotation.
    #[serde(default)]
    pub slot_id: String,
    /// Abstract facts/resources that must be available on slot entry.
    #[serde(default)]
    pub imports: Vec<String>,
    /// Abstract facts/resources promised on slot exit for the next fixed node.
    #[serde(default)]
    pub exports: Vec<String>,
    /// Effect families permitted for every instruction in this materialized
    /// slot range. Any unclassified or undeclared effect rejects the fragment.
    #[serde(default)]
    pub allowed_effect_families: Vec<FragmentScenarioSlotEffectFamily>,
    /// Logical register roles a slot may define. Each concrete destination is
    /// checked against these roles and the request's bound register resources.
    #[serde(default)]
    pub allowed_register_write_roles: Vec<String>,
    /// Logical memory roles a slot may write. Every actual byte write in the
    /// sealed slot range must fall within one of these roles; empty forbids
    /// writes.
    #[serde(default)]
    pub writable_memory_roles: Vec<String>,
    /// Logical memory roles a slot may read. Every sealed read byte range,
    /// including the read half of an AMO, must fall within one of these roles;
    /// empty forbids reads. Kept separate from writes because an acquired or
    /// frozen payload can be readable without being writable, while an
    /// INIT-only writer role must not implicitly become a read permission.
    #[serde(default)]
    pub readable_memory_roles: Vec<String>,
    /// Logical address/value alias relationships forbidden by the slot.
    #[serde(default)]
    pub forbidden_aliases: Vec<String>,
    /// Data/control dependencies whose typed source versions must remain
    /// connected across this slot or its adjacent fixed node.
    #[serde(default)]
    pub protected_dependencies: Vec<String>,
    /// Stable machine-readable owner for the protected relation above.
    #[serde(default)]
    pub protected_relationships: Vec<FragmentScenarioProtectedRelationship>,
    /// Required static reads-from owners for source relationships protected
    /// by the scenario. These are not dynamic RVWMO observations.
    #[serde(default)]
    pub protected_reads_from: Vec<String>,
    /// Whether adding stronger ordering inside the protected window is
    /// forbidden by the scenario's memory-model shape.
    #[serde(default)]
    pub forbid_extra_ordering: bool,
    /// Exception/normal-completion contract for instructions in the slot.
    #[serde(default)]
    pub trap_policy: Option<FragmentScenarioSlotTrapPolicy>,
    /// Human-readable finite budget; the request and sealed emitter stream
    /// provide the concrete per-instance bound.
    #[serde(default)]
    pub termination_budget: Option<String>,
    /// Facts that must hold when the slot exits before the next fixed node.
    #[serde(default)]
    pub required_exit_facts: Vec<String>,
    /// True for a protocol window in which general randomized instructions
    /// are never inserted by the scene contract.
    #[serde(default)]
    pub no_random_window: bool,
    /// True when the scene's fixed/proof-critical core is locked against
    /// general random mutation, including locked edge-rewrite regions.
    #[serde(default)]
    pub core_locked: bool,
}

/// One current slot category in a handbook scene. `Open` is evidence-based:
/// the request must support the scene and its final persisted stream must
/// contain a randomized instruction in a contract-validated emitted span.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentScenarioRandomSlotCoverage {
    pub category: FragmentRandomSlotCategory,
    pub status: FragmentRandomSlotStatus,
    /// Contract used by the sealed fragment validator. Runtime attestation,
    /// when available, is reported separately from this generation-time
    /// structural enforcement.
    #[serde(default)]
    pub contract: FragmentScenarioSlotContract,
    #[serde(default)]
    pub enforcement_status: FragmentScenarioSlotEnforcementStatus,
    /// Runtime enforcement evidence is owned by downstream validators or
    /// runners; this registry currently supplies no such evidence.
    #[serde(default)]
    pub runtime_enforcement_evidence: Option<String>,
    /// Number of unique randomized traceable instruction ordinals recovered
    /// from the persisted emitted spans. This is static emission evidence.
    pub emitted_span_instruction_count: usize,
    /// Runtime retirement/exercise is owned by the downstream runner.
    #[serde(default)]
    pub runtime_exercised: Option<bool>,
    pub status_reason: String,
}

/// Request- or record-scoped policy for one B0-B4/S01-S22 scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentScenarioSlotPolicyCoverage {
    pub scenario: FragmentScenario,
    pub kind: FragmentKind,
    pub variant: String,
    pub supported_by_request: bool,
    pub enabled_for_sampling: bool,
    pub randomization_requested: bool,
    /// Explains how fixed compatibility works: randomization-off and a
    /// zero-budget slot emit no random instructions and preserve the existing
    /// fixed protocol/core. Contracts reject out-of-slot effects; they never
    /// rewrite builder output.
    #[serde(default)]
    pub randomization_off_zero_budget_semantics: String,
    /// Distinguishes generation-time contract enforcement from runtime proof.
    #[serde(default)]
    pub contract_metadata_scope: String,
    /// Stable names of the protected protocol/core facts. These are the
    /// scenario boundaries that random slots must preserve.
    pub protected_core_boundaries: Vec<String>,
    pub slots: Vec<FragmentScenarioRandomSlotCoverage>,
    /// Independently rebound named emitter spans from every persisted
    /// instance of this scene. These source-ordinal identities can be joined
    /// to per-instruction execution evidence without guessing from assembly
    /// text; they remain static emission evidence.
    #[serde(default)]
    pub emitted_spans: Vec<FragmentScenarioEmitterSpanCoverage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentScenarioEmitterSpanCoverage {
    pub instance_id: u64,
    pub slot_id: String,
    pub hart_id: u32,
    pub first_ordinal: usize,
    pub end_ordinal: usize,
    pub traceable_instruction_count: usize,
    pub body_instruction_count: usize,
    pub random_body_instruction_count: usize,
    pub required_step_instruction_count: usize,
    pub poll_instruction_count: usize,
    pub expected_trap_instruction_count: usize,
    pub retry_instruction_count: usize,
}

/// Return the registered slot categories for one handbook scenario. Runtime
/// consumers use this to keep an unavailable/older Scene manifest explicit
/// instead of silently omitting categories whose emitted spans cannot be
/// reconstructed.
pub fn registered_slot_categories(
    scenario: FragmentScenario,
) -> Vec<FragmentRandomSlotCategory> {
    RULES
        .iter()
        .find(|rule| rule.scenario == scenario)
        .map(|rule| rule.slots.iter().map(|slot| slot.category).collect())
        .unwrap_or_default()
}

/// Return the policy lock state for every registered slot in one handbook
/// scenario. This is used by the sealed Scene registry audit to ensure its
/// descriptive grants do not reopen a slot that the fragment policy keeps
/// locked (or omit a slot that the policy promises to manage).
pub(super) fn registered_slot_lock_states(
    scenario: FragmentScenario,
) -> Vec<(FragmentRandomSlotCategory, bool)> {
    RULES
        .iter()
        .find(|rule| rule.scenario == scenario)
        .map(|rule| {
            rule.slots
                .iter()
                .map(|slot| (slot.category, slot.locked))
                .collect()
        })
        .unwrap_or_default()
}

/// Return the slot lock state for the concrete registered builder shape.
/// A few compact variants share a handbook scenario identity while exposing
/// a narrower slot set than the canonical scenario row (for example,
/// `shared-stable-read` is a read-only B2 alias with no INIT producer). Scene
/// permission validation must compare against that concrete rule rather than
/// widening the alias back to the handbook row.
pub(super) fn registered_slot_lock_states_for_fragment(
    kind: FragmentKind,
    variant: &str,
) -> Vec<(FragmentRandomSlotCategory, bool)> {
    rule_for_fragment(kind, variant)
        .map(|rule| {
            rule.slots
                .iter()
                .map(|slot| (slot.category, slot.locked))
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Debug, Clone, Copy)]
struct SlotRule {
    category: FragmentRandomSlotCategory,
    locked: bool,
}

impl SlotRule {
    const fn openable(category: FragmentRandomSlotCategory) -> Self {
        Self {
            category,
            locked: false,
        }
    }

    const fn locked(category: FragmentRandomSlotCategory) -> Self {
        Self {
            category,
            locked: true,
        }
    }
}

struct ScenarioRule {
    scenario: FragmentScenario,
    kind: FragmentKind,
    variant: &'static str,
    slots: &'static [SlotRule],
    protected_core_boundaries: &'static [&'static str],
}

use FragmentRandomSlotCategory as C;
use FragmentScenario as S;
const fn openable(category: C) -> SlotRule { SlotRule::openable(category) }
const fn locked(category: C) -> SlotRule { SlotRule::locked(category) }

const B0_SLOTS: &[SlotRule] = &[openable(C::Dataflow), locked(C::NoRandom)];
const B1_SLOTS: &[SlotRule] = &[openable(C::Dataflow), openable(C::PrivateRw), locked(C::NoRandom)];
const B2_SLOTS: &[SlotRule] = &[
    openable(C::Producer),
    openable(C::Dataflow),
    openable(C::Consumer),
    locked(C::NoRandom),
];
// `shared-stable-read` reuses B2's scene identity, but its body has no table
// producer or private writeback. Keep this alias outside RULES so the
// handbook inventory still contains exactly one B2 row.
const B2_STABLE_READ_SLOTS: &[SlotRule] = &[
    openable(C::Dataflow),
    openable(C::Consumer),
    locked(C::NoRandom),
];
// The shared-image update body is still fixed core; only its named result
// consumer and the common GPR tail are independent randomized spans.
const B3_SLOTS: &[SlotRule] = &[
    openable(C::Dataflow),
    locked(C::PrivateRw),
    locked(C::NoRandom),
];
const B4_SLOTS: &[SlotRule] = &[
    openable(C::Producer),
    openable(C::Interference),
    openable(C::Consumer),
    openable(C::Dataflow),
    locked(C::NoRandom),
];
const S01_SLOTS: &[SlotRule] = &[
    openable(C::Producer),
    openable(C::Consumer),
    openable(C::PrivateRw),
    openable(C::Dataflow),
    locked(C::NoRandom),
];
const S02_SLOTS: &[SlotRule] = &[
    openable(C::Producer),
    openable(C::Consumer),
    openable(C::Dataflow),
    openable(C::PrivateRw),
    locked(C::NoRandom),
];
const S03_SLOTS: &[SlotRule] = &[openable(C::Dataflow), openable(C::PrivateRw), locked(C::NoRandom)];
const S04_SLOTS: &[SlotRule] = &[
    openable(C::Producer),
    openable(C::Consumer),
    openable(C::Dataflow),
    locked(C::NoRandom),
];
const S05_SLOTS: &[SlotRule] = &[
    openable(C::Producer),
    openable(C::PrivateRw),
    openable(C::Consumer),
    openable(C::Dataflow),
    locked(C::NoRandom),
];
const S06_SLOTS: &[SlotRule] = &[
    openable(C::Interference),
    openable(C::Consumer),
    openable(C::Dataflow),
    locked(C::NoRandom),
];
const S07_SLOTS: &[SlotRule] = &[openable(C::Dataflow), openable(C::PrivateRw), locked(C::NoRandom)];
const S08_SLOTS: &[SlotRule] = &[
    openable(C::Producer),
    openable(C::Interference),
    openable(C::Consumer),
    openable(C::Dataflow),
    locked(C::NoRandom),
];
const S09_SLOTS: &[SlotRule] = &[
    openable(C::Dataflow),
    openable(C::Producer),
    openable(C::Consumer),
    locked(C::EdgeRewrite),
    locked(C::NoRandom),
];
const S10_SLOTS: &[SlotRule] = &[
    openable(C::Dataflow),
    openable(C::Producer),
    openable(C::Consumer),
    locked(C::EdgeRewrite),
    locked(C::NoRandom),
];
const S11_SLOTS: &[SlotRule] = &[
    openable(C::Dataflow),
    openable(C::Producer),
    openable(C::Consumer),
    locked(C::EdgeRewrite),
    locked(C::NoRandom),
];
const S12_SLOTS: &[SlotRule] = &[
    openable(C::Dataflow),
    // General S12 producer mutation remains locked; V34 has its own narrowly
    // typed value-chain slot whose final verifier preserves the proof edge.
    locked(C::Producer),
    openable(C::Ppo13AddressProducer),
    openable(C::Consumer),
    locked(C::EdgeRewrite),
    locked(C::NoRandom),
];
const S13_SLOTS: &[SlotRule] = &[
    openable(C::Dataflow),
    openable(C::Producer),
    openable(C::Consumer),
    locked(C::EdgeRewrite),
    locked(C::NoRandom),
];
const S14_SLOTS: &[SlotRule] = &[
    openable(C::Dataflow),
    // The control-load/AMO producer sequence remains fixed proof core.
    locked(C::Producer),
    openable(C::Consumer),
    locked(C::EdgeRewrite),
    locked(C::NoRandom),
];
// The LR/SC reservation object is part of the protected retry core. S15 only
// exposes the auxiliary GPR work before and after that core; there is no
// independently writable memory slot around the reservation window.
const S15_SLOTS: &[SlotRule] = &[locked(C::PrivateRw), openable(C::Dataflow), locked(C::NoRandom)];
const S16_SLOTS: &[SlotRule] = &[
    openable(C::Producer),
    locked(C::PrivateRw),
    openable(C::Consumer),
    openable(C::Dataflow),
    locked(C::NoRandom),
];
const S17_SLOTS: &[SlotRule] = &[
    openable(C::SystemTest),
    openable(C::Dataflow),
    locked(C::NoRandom),
];
const S18_SLOTS: &[SlotRule] = &[
    openable(C::Producer),
    openable(C::Consumer),
    openable(C::Dataflow),
    locked(C::SystemTest),
    locked(C::NoRandom),
];
const S19_SLOTS: &[SlotRule] = &[
    openable(C::Producer),
    openable(C::Consumer),
    openable(C::Dataflow),
    locked(C::SystemTest),
    locked(C::NoRandom),
];
const S20_SLOTS: &[SlotRule] = &[
    openable(C::Producer),
    openable(C::Consumer),
    openable(C::Dataflow),
    locked(C::NoRandom),
];
const S21_SLOTS: &[SlotRule] = &[
    openable(C::Dataflow),
    openable(C::Producer),
    openable(C::Consumer),
    locked(C::NoRandom),
];
const S22_SLOTS: &[SlotRule] = &[
    openable(C::Dataflow),
    openable(C::Producer),
    openable(C::Consumer),
    // The current named private-vector span is the fixed full-register
    // save/load/consume round trip. It has no randomized body instruction
    // slot, and admitting arbitrary writes there could change the certified
    // vector image or its complete-register observation.
    locked(C::PrivateRw),
    locked(C::NoRandom),
];

const RULES: &[ScenarioRule] = &[
    ScenarioRule { scenario: S::B0, kind: FragmentKind::Reg, variant: "register-chain", slots: B0_SLOTS, protected_core_boundaries: &["gpr-inputs-initialized-before-local-chain", "randomized-final-gpr-version-remains-live", "ready-done-protocol-order"] },
    ScenarioRule { scenario: S::B1, kind: FragmentKind::PrivateMem, variant: "private-memory-mix", slots: B1_SLOTS, protected_core_boundaries: &["private-memory-byte-footprints-are-disjoint", "private-memory-loads-have-initialized-sources", "ready-done-protocol-order"] },
    ScenarioRule { scenario: S::B2, kind: FragmentKind::SharedRead, variant: "shared-table-read", slots: B2_SLOTS, protected_core_boundaries: &["shared-table-is-initialized-before-ready", "shared-table-remains-read-only-through-done", "ready-done-protocol-order"] },
    ScenarioRule { scenario: S::B3, kind: FragmentKind::StableUpdate, variant: "runtime-init-invariant", slots: B3_SLOTS, protected_core_boundaries: &["single-initializer-publishes-the-invariant-image", "invariant-updates-preserve-the-published-image", "ready-done-protocol-order"] },
    ScenarioRule { scenario: S::B4, kind: FragmentKind::OrderedShared, variant: "bidirectional-snapshot", slots: B4_SLOTS, protected_core_boundaries: &["both-request-payloads-are-produced-and-frozen-after-publication", "each-request-load-is-acquired-and-feeds-response-computation", "request-and-response-use-disjoint-single-writer-outboxes", "each-response-is-published-after-consuming-the-peer-request", "each-response-is-acquired-and-consumed-before-done"] },
    ScenarioRule { scenario: S::S01, kind: FragmentKind::SharedRead, variant: "byte-lane-split", slots: S01_SLOTS, protected_core_boundaries: &["each-byte-lane-has-one-writer-before-join", "wide-read-occurs-after-both-lane-writers-join", "final-per-lane-byte-writers-feed-each-post-join-wide-read"] },
    ScenarioRule { scenario: S::S02, kind: FragmentKind::PrivateMem, variant: "store-merge", slots: S02_SLOTS, protected_core_boundaries: &["store-merge-load-byte-provenance-is-fixed", "store-merge-accesses-stay-within-owned-object"] },
    ScenarioRule { scenario: S::S03, kind: FragmentKind::PrivateMem, variant: "forwarding-guard", slots: S03_SLOTS, protected_core_boundaries: &["forwarding-guard-load-and-store-ranges-do-not-overlap", "guard-load-retains-initial-memory-source"] },
    ScenarioRule { scenario: S::S04, kind: FragmentKind::OrderedShared, variant: "static-va-alias", slots: S04_SLOTS, protected_core_boundaries: &["virtual-address-aliases-resolve-to-the-same-physical-bytes", "aliasing-address-space-is-static-through-done"] },
    ScenarioRule { scenario: S::S05, kind: FragmentKind::PrivateMem, variant: "cross-page-access", slots: S05_SLOTS, protected_core_boundaries: &["cross-page-access-footprint-is-contained", "both-page-translations-remain-valid-through-access"] },
    ScenarioRule { scenario: S::S06, kind: FragmentKind::OrderedShared, variant: "false-sharing", slots: S06_SLOTS, protected_core_boundaries: &["false-sharing-lanes-have-distinct-byte-owners", "shared-control-is-disjoint-from-test-data"] },
    ScenarioRule { scenario: S::S07, kind: FragmentKind::StableUpdate, variant: "known-image-mirror", slots: S07_SLOTS, protected_core_boundaries: &["known-byte-image-is-preserved-by-every-update", "wide-mirror-read-follows-all-byte-updates"] },
    ScenarioRule { scenario: S::S08, kind: FragmentKind::OrderedShared, variant: "warm-handoff", slots: S08_SLOTS, protected_core_boundaries: &["handoff-owner-finishes-before-peer-consumption", "each-handoff-version-is-consumed-once"] },
    ScenarioRule { scenario: S::S09, kind: FragmentKind::OrderedShared, variant: "corr", slots: S09_SLOTS, protected_core_boundaries: &["same-address-read-cannot-regress-after-observing-new-value", "corr-publication-and-consumption-are-ordered"] },
    ScenarioRule { scenario: S::S10, kind: FragmentKind::OrderedShared, variant: "data-dependency-cycle", slots: S10_SLOTS, protected_core_boundaries: &["load-data-dependency-forbids-the-cyclic-new-value", "cycle-loads-retain-the-required-initial-source"] },
    ScenarioRule { scenario: S::S11, kind: FragmentKind::OrderedShared, variant: "control-dependency-cycle", slots: S11_SLOTS, protected_core_boundaries: &["control-dependency-orders-the-guarded-store", "cycle-control-loads-retain-the-required-source"] },
    ScenarioRule { scenario: S::S12, kind: FragmentKind::OrderedShared, variant: "ppo13", slots: S12_SLOTS, protected_core_boundaries: &["address-dependency-orders-the-following-store", "ppo13-intermediate-load-source-is-fixed"] },
    ScenarioRule { scenario: S::S13, kind: FragmentKind::OrderedShared, variant: "ppo12", slots: S13_SLOTS, protected_core_boundaries: &["dependent-store-precedes-its-own-location-load", "ppo12-load-source-is-the-dependent-store-version"] },
    ScenarioRule { scenario: S::S14, kind: FragmentKind::OrderedShared, variant: "control-amo", slots: S14_SLOTS, protected_core_boundaries: &["control-dependency-orders-the-amo", "amo-readback-and-published-payload-source-are-fixed"] },
    ScenarioRule { scenario: S::S15, kind: FragmentKind::PrivateMem, variant: "lr-sc-retry", slots: S15_SLOTS, protected_core_boundaries: &["lr-sc-reservation-window-is-bounded", "successful-sc-is-the-only-committed-update"] },
    ScenarioRule { scenario: S::S16, kind: FragmentKind::StableUpdate, variant: "guaranteed-cas", slots: S16_SLOTS, protected_core_boundaries: &["cas-expected-value-matches-before-the-operation", "cas-replacement-preserves-the-shared-image"] },
    ScenarioRule { scenario: S::S17, kind: FragmentKind::OrderedShared, variant: "code-version-publish", slots: S17_SLOTS, protected_core_boundaries: &["code-bytes-are-published-before-execution", "executing-hart-performs-local-fencei-for-new-version"] },
    ScenarioRule { scenario: S::S18, kind: FragmentKind::OrderedShared, variant: "leaf-pte-publish", slots: S18_SLOTS, protected_core_boundaries: &["leaf-pte-version-is-published-before-translation-use", "consumer-performs-targeted-local-sfence-vma"] },
    ScenarioRule { scenario: S::S19, kind: FragmentKind::OrderedShared, variant: "expected-page-fault", slots: S19_SLOTS, protected_core_boundaries: &["expected-page-fault-is-precise-and-resumes", "page-table-restoration-and-local-sfence-precede-done"] },
    ScenarioRule { scenario: S::S20, kind: FragmentKind::OrderedShared, variant: "cmo-preserve", slots: S20_SLOTS, protected_core_boundaries: &["entire-cache-block-is-owned-by-the-scene", "cmo-operation-preserves-the-architectural-byte-image", "V8-update-store-payload-is-produced-and-read-back-after-CMO"] },
    ScenarioRule { scenario: S::S21, kind: FragmentKind::OrderedShared, variant: "fp-rounding", slots: S21_SLOTS, protected_core_boundaries: &["rounding-mode-is-fixed-per-hart-before-fp-operation", "fp-flags-and-environment-are-restored-before-done"] },
    ScenarioRule { scenario: S::S22, kind: FragmentKind::OrderedShared, variant: "vector-frozen", slots: S22_SLOTS, protected_core_boundaries: &["vector-input-array-is-frozen-after-ready", "vector-tail-and-mask-state-is-fully-initialized"] },
];

static B2_STABLE_READ_RULE: ScenarioRule = ScenarioRule {
    scenario: S::B2,
    kind: FragmentKind::SharedRead,
    variant: "shared-stable-read",
    slots: B2_STABLE_READ_SLOTS,
    protected_core_boundaries: &[
        "immutable shared image is established before READY",
        "shared image remains read-only through DONE",
        "ready-done protocol order",
    ],
};

/// `shared-stable-read` is the compact B2 read-only variant. It has a
/// specialized consumer contract, but remains an alias of the handbook
/// scenario rather than adding a second policy-registry row.
fn rule_for_fragment(kind: FragmentKind, variant: &str) -> Option<&'static ScenarioRule> {
    RULES
        .iter()
        .find(|rule| rule.kind == kind && rule.variant == variant)
        .or_else(|| {
            (kind == FragmentKind::SharedRead && variant == "shared-stable-read")
                .then_some(&B2_STABLE_READ_RULE)
        })
}

struct ScenarioSlotSemantics {
    imports: &'static [&'static str],
    exports: &'static [&'static str],
    writable_scene_role: &'static str,
    private_scratch_role: &'static str,
    forbidden_aliases: &'static [&'static str],
    required_exit_facts: &'static [&'static str],
}

/// Scene-specific logical facts used to make every slot row more concrete
/// than its category label. Imports, exports, and protected relations remain
/// descriptive logical names; the canonical sealed validator separately
/// enforces materialized instruction effects, register destinations, and
/// byte-write ranges against the selected slot contract.
fn scenario_slot_semantics(scenario: FragmentScenario) -> ScenarioSlotSemantics {
    match scenario {
        S::B0 => ScenarioSlotSemantics {
            imports: &["initialized GPR source versions selected for this hart"],
            exports: &["final GPR version consumed by the sealed register-chain exit"],
            writable_scene_role: "",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["reserved runtime registers", "READY/DONE control words"],
            required_exit_facts: &["all fixed post-BODY reads see the final allocated GPR versions"],
        },
        S::B1 => ScenarioSlotSemantics {
            imports: &["initialized private-memory bytes", "checked private base and address range"],
            exports: &["deterministic load results", "updated bytes in the same hart-owned object"],
            writable_scene_role: "PRIVATE_RW(hart)",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["peer-private byte ranges", "READY/DONE control words", "out-of-object full-width accesses"],
            required_exit_facts: &["every actual access stays within the assigned private object"],
        },
        S::B2 => ScenarioSlotSemantics {
            imports: &["initialized shared-table snapshot frozen before READY", "consumer GPR live-ins"],
            exports: &["ordinary consumer result", "private writeback derived from the frozen snapshot"],
            writable_scene_role: "PRIVATE_RW(hart)",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["shared-table snapshot writes", "peer-private bytes", "control words"],
            required_exit_facts: &["the shared input remains read-only through DONE"],
        },
        S::B3 => ScenarioSlotSemantics {
            imports: &["published shared byte image K", "deterministic update operands"],
            exports: &["update result consumed by the next fixed node", "same shared byte image K"],
            writable_scene_role: "STABLE_BYTE_IMAGE_PRESERVING_ONLY",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["shared byte image may not change", "peer-private bytes", "control words"],
            required_exit_facts: &["all shared writes preserve every byte of K"],
        },
        S::B4 => ScenarioSlotSemantics {
            imports: &["deterministic request/response operands for this hart"],
            exports: &["payload value consumed by its fixed outbox store", "response derived from acquired peer payload"],
            writable_scene_role: "PRIVATE_SCRATCH(hart)",
            private_scratch_role: "PRIVATE_INTERFERENCE_SCRATCH(hart)",
            forbidden_aliases: &["either frozen outbox after publication", "peer-owned outbox before acquire", "all control words"],
            required_exit_facts: &["each published payload remains frozen until its paired consumer completes"],
        },
        S::S01 => ScenarioSlotSemantics {
            imports: &["the hart-owned byte lane and its initialized byte value"],
            exports: &["final lane byte consumed after JOIN", "wide readback assembled only after both lane writers join"],
            writable_scene_role: "OWN_BYTE_LANE(hart)",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["the other hart's byte lane", "a wide read before the lane-writer JOIN", "control words"],
            required_exit_facts: &["post-JOIN consumers retain the designated per-lane byte sources"],
        },
        S::S02 => ScenarioSlotSemantics {
            imports: &["initialized private bytes", "address/data versions for every planned store width"],
            exports: &["per-byte merged-load provenance", "load result consumed by an ordinary GPR instruction"],
            writable_scene_role: "PRIVATE_RW(hart)",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["unowned bytes in the merged access footprint", "peer-private bytes", "control words"],
            required_exit_facts: &["the merged load reads exactly the designated store versions for every byte"],
        },
        S::S03 => ScenarioSlotSemantics {
            imports: &["guard's initialized memory version", "store payload and disjoint access ranges"],
            exports: &["store data version", "unchanged guard-load result consumed by a GPR instruction"],
            writable_scene_role: "PRIVATE_RW(hart)",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["guard-load bytes and store bytes", "peer-private bytes", "control words"],
            required_exit_facts: &["guard load retains its initial-memory read source"],
        },
        S::S04 => ScenarioSlotSemantics {
            imports: &["stable VA-to-PA mapping and initialized aliased object"],
            exports: &["value read through the designated VA alias", "ordinary consumer result"],
            writable_scene_role: "SCENE_ALIAS_OBJECT_ONLY",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["a different PA object through an untracked alias", "control words"],
            required_exit_facts: &["all intentional VA aliases normalize to the same physical bytes"],
        },
        S::S05 => ScenarioSlotSemantics {
            imports: &["valid mappings for both adjacent pages", "bounded address wholly inside the two-page fixture", "initialized GPR producer input"],
            exports: &["producer version used as the crossing store payload", "completed full-width readback consumed by a GPR operation", "full-width byte effects within the page-pair object"],
            writable_scene_role: "TWO_PAGE_PRIVATE_OBJECTS(hart)",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["bytes outside the two-page fixture", "page-table and control objects"],
            required_exit_facts: &["the access completes normally and every byte effect is accounted for"],
        },
        S::S06 => ScenarioSlotSemantics {
            imports: &["initialized false-sharing line and per-hart lane ownership"],
            exports: &[
                "computed value and same-hart lane readback",
                "private scratch carry readback consumed by the next owner step",
            ],
            writable_scene_role: "OWN_FALSE_SHARING_LANE(hart)",
            private_scratch_role: "PRIVATE_INTERFERENCE_SCRATCH(hart)",
            forbidden_aliases: &["peer-owned lane bytes", "shared control bytes", "unowned line bytes"],
            required_exit_facts: &[
                "false-sharing writes stay in the assigned byte lanes",
                "every nonterminal private scratch carry has a next-step ordinary GPR consumer",
            ],
        },
        S::S07 => ScenarioSlotSemantics {
            imports: &["certified initial byte image K", "legal image-preserving update operands"],
            exports: &["wide mirror readback equal to K", "ordinary consumer of the readback"],
            writable_scene_role: "STABLE_BYTE_IMAGE_PRESERVING_ONLY",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["any update that changes a byte of K", "control words"],
            required_exit_facts: &["the complete shared image still equals K after every actual write"],
        },
        S::S08 => ScenarioSlotSemantics {
            imports: &["current handoff owner/version", "deterministic version payload inputs"],
            exports: &["payload for the next fixed handoff store", "readback-derived ordinary result"],
            writable_scene_role: "PRIVATE_HANDOFF_SCRATCH(hart)",
            private_scratch_role: "PRIVATE_INTERFERENCE_SCRATCH(hart)",
            forbidden_aliases: &["outbox versions already published", "peer-owned handoff object", "control words"],
            required_exit_facts: &["each consumed handoff version is written by its designated single owner"],
        },
        S::S09 => ScenarioSlotSemantics {
            imports: &["same-address CoRR object", "successful observation token"],
            exports: &[
                "final same-address observation load result",
                "budgeted request-supported GPR target and its accumulator consumer chain",
            ],
            writable_scene_role: "PRIVATE_SCRATCH(hart)",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["CoRR publication address", "fixed protocol control words"],
            required_exit_facts: &[
                "same-address reads do not regress after the designated observation",
                "the first positive-budget GPR step consumes the final CoRR load and each later step consumes the preceding accumulator version",
            ],
        },
        S::S10 => ScenarioSlotSemantics {
            imports: &["certified initial values for the dependency-cycle locations"],
            exports: &["data-dependent result consumed after the proof region"],
            writable_scene_role: "PRIVATE_SCRATCH(hart)",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["cycle source locations", "designated initial read sources", "control words"],
            required_exit_facts: &["the fixed dependency chain and required initial sources remain unchanged"],
        },
        S::S11 => ScenarioSlotSemantics {
            imports: &["branch parameter in the certified local domain", "fixed control-load source"],
            exports: &["post-diamond joined result consumed by the fixed cycle body"],
            writable_scene_role: "PRIVATE_SCRATCH(hart)",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["guarded store location", "control-load source", "READY/DONE words"],
            required_exit_facts: &["the load-to-branch-to-store control dependency is preserved"],
        },
        S::S12 => ScenarioSlotSemantics {
            imports: &["certified intermediate load value", "bounded address-chain inputs"],
            exports: &["address-chain result for the designated following store"],
            writable_scene_role: "PRIVATE_SCRATCH(hart)",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["PPO13 intermediate-load source", "designated following-store object"],
            required_exit_facts: &["the intermediate load-to-address dependency remains syntactically present"],
        },
        S::S13 => ScenarioSlotSemantics {
            imports: &["raw ready value", "designated dependent-store data version", "designated Z read source"],
            exports: &["load-derived address for the designated Data access"],
            writable_scene_role: "PRIVATE_SCRATCH(hart)",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["Z location before protected read", "same-value replacement store to Z", "control words"],
            required_exit_facts: &["ready-to-store data dependency and designated Z read-from relation remain intact"],
        },
        S::S14 => ScenarioSlotSemantics {
            imports: &["control-load result", "AMO operand in the successful readback domain"],
            exports: &["AMO old-value result consumed by the designated dependent operation"],
            writable_scene_role: "PRIVATE_SCRATCH(hart)",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["AMO readback object", "published payload source", "control words"],
            required_exit_facts: &["the control dependency, AMO readback, and published source stay paired"],
        },
        S::S15 => ScenarioSlotSemantics {
            imports: &["initialized LR/SC reservation object", "bounded retry template state"],
            exports: &["successful SC committed value", "ordinary consumer after the successful SC"],
            writable_scene_role: "LRSC_RESERVATION_OBJECT(hart)",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["reservation object during LR/SC window", "retry counter and protocol control"],
            required_exit_facts: &["only the certified successful SC commits the reservation update"],
        },
        S::S16 => ScenarioSlotSemantics {
            imports: &["OLD value and matching CAS compare operand", "deterministic replacement value NEW"],
            exports: &["CAS old-value result", "stable replacement image consumed by the next fixed node"],
            writable_scene_role: "GUARANTEED_CAS_OBJECT_ONLY",
            private_scratch_role: "PRIVATE_SCRATCH(hart)",
            forbidden_aliases: &["CAS compare and target must not drift apart", "other shared stable-image bytes"],
            required_exit_facts: &["CAS succeeds and preserves the certified shared image"],
        },
        S::S17 => ScenarioSlotSemantics {
            imports: &["bounded old/new code-version bytes", "quiescent executable code slot"],
            exports: &["installed version executes on the intended hart", "baseline code version restored before DONE"],
            writable_scene_role: "EXECUTABLE_CODE_SLOT_ONLY",
            private_scratch_role: "PRIVATE_CODE_CONSTRUCTION_SCRATCH",
            forbidden_aliases: &["test data and control memory", "unowned executable bytes", "other hart's active code slot"],
            required_exit_facts: &["new code is published before execution and local FENCE.I precedes its use"],
        },
        S::S18 => ScenarioSlotSemantics {
            imports: &["profile-bound Sv39 page-table state", "stable old/new leaf PTEs"],
            exports: &["translation use after local SFENCE.VMA", "original translation and page tables restored"],
            writable_scene_role: "PROFILE_BOUND_PAGE_TABLE_OBJECTS_ONLY",
            private_scratch_role: "PRIVATE_SYSTEM_SCRATCH(hart)",
            forbidden_aliases: &["test data pages", "root page table", "control words", "unmapped PTE bytes"],
            required_exit_facts: &["leaf-PTE publication and targeted local translation invalidation precede use"],
        },
        S::S19 => ScenarioSlotSemantics {
            imports: &["fixed page-fault point and resume contract", "deterministic producer inputs", "page-table state"],
            exports: &["producer-established destination value preserved by the skipped fault", "normal continuation after expected fault", "restored mappings before DONE"],
            writable_scene_role: "",
            private_scratch_role: "PRIVATE_SYSTEM_SCRATCH(hart)",
            forbidden_aliases: &["handler save area", "protected test object", "READY/DONE control words"],
            required_exit_facts: &["the expected fault preserves the sealed producer result and page-table mappings are restored before local invalidation"],
        },
        S::S20 => ScenarioSlotSemantics {
            imports: &["complete owned cache block with certified initial image", "CMO operation domain"],
            exports: &["block readback equal to the architectural image", "ordinary consumer of readback"],
            writable_scene_role: "CMO_BLOCK_IMAGE_PRESERVING_ONLY",
            private_scratch_role: "PRIVATE_CMO_SCRATCH(hart)",
            forbidden_aliases: &["any byte outside the complete block", "control memory", "peer-owned block"],
            required_exit_facts: &["CMO leaves the full architectural byte image unchanged"],
        },
        S::S21 => ScenarioSlotSemantics {
            imports: &["initialized FP register operands", "fixed legal rounding mode and FP state"],
            exports: &["FP result consumed through the declared GPR/FP edge", "cleared/restored flags before DONE"],
            writable_scene_role: "",
            private_scratch_role: "PRIVATE_FP_SCRATCH(hart)",
            forbidden_aliases: &["unmodeled FCSR fields", "incomplete FP register groups", "control words"],
            required_exit_facts: &["the complete observed FP/CSR environment matches its required exit state"],
        },
        S::S22 => ScenarioSlotSemantics {
            imports: &["initialized vector group, VL/VTYPE, mask/tail state", "frozen vector input array"],
            exports: &["vector result consumed by the declared scalar/vector edge", "restored vstart/vxrm/vxsat/vcsr/VL state"],
            writable_scene_role: "PRIVATE_VECTOR_BUFFER(hart)",
            private_scratch_role: "PRIVATE_VECTOR_SCRATCH(hart)",
            forbidden_aliases: &["frozen input array after READY", "overlapping vector register groups", "control words"],
            required_exit_facts: &["vector shape and all observed vector/CSR restore facts hold at DONE"],
        },
    }
}

fn slot_contract(rule: &ScenarioRule, slot: &SlotRule) -> FragmentScenarioSlotContract {
    let is_b2_stable_read = rule.variant == "shared-stable-read";
    let category = slot.category;
    let stable_read_semantics = if category == C::Dataflow {
        ScenarioSlotSemantics {
            imports: &["final accumulator GPR version from the frozen-image consumer slot"],
            exports: &["final GPR version consumed by the fixed successor before DONE"],
            writable_scene_role: "",
            private_scratch_role: "",
            forbidden_aliases: &[
                "frozen shared image writes",
                "peer-private bytes",
                "READY/DONE control words",
            ],
            required_exit_facts: &["the shared-image-derived accumulator reaches its fixed successor"],
        }
    } else {
        ScenarioSlotSemantics {
            imports: &[
                "initialized frozen shared image",
                "initialized consumer GPR live-ins",
            ],
            exports: &["ordinary GPR result derived from a frozen shared-image load"],
            writable_scene_role: "",
            private_scratch_role: "",
            forbidden_aliases: &[
                "frozen shared image writes",
                "peer-private bytes",
                "READY/DONE control words",
            ],
            required_exit_facts: &["the shared image remains unchanged through DONE"],
        }
    };
    let semantics = if is_b2_stable_read {
        stable_read_semantics
    } else {
        scenario_slot_semantics(rule.scenario)
    };
    let mut imports = Vec::new();
    let mut exports = Vec::new();
    let mut required_exit_facts = semantics
        .required_exit_facts
        .iter()
        .map(|fact| (*fact).to_string())
        .collect::<Vec<_>>();
    match category {
        C::Dataflow => {
            imports.extend(semantics.imports.iter().map(|fact| (*fact).to_string()));
            exports.extend(semantics.exports.iter().map(|fact| (*fact).to_string()));
            required_exit_facts.push("all fixed successor live-ins retain their certified versions".into());
        }
        C::PrivateRw => {
            imports.extend(semantics.imports.iter().map(|fact| (*fact).to_string()));
            imports.push("the exact PRIVATE_RW(scene-owned) object and byte permissions".into());
            exports.extend(semantics.exports.iter().map(|fact| (*fact).to_string()));
            exports.push("private load values and every ordinary store effect remain observable".into());
            required_exit_facts.push("all memory footprints are contained in the annotated writable role".into());
        }
        C::Producer if rule.scenario == S::B2 => {
            imports.extend([
                "request-supported producer ALU domain and initialized GPR inputs".into(),
                "one designated word in hart 0's four-word shared table".into(),
            ]);
            exports.extend([
                "one deterministic table-word payload version".into(),
                "the designated shared table word initialized before READY".into(),
            ]);
            required_exit_facts.extend([
                "the producer span completes normally before READY".into(),
                "the producer writes only its designated shared table word".into(),
            ]);
        }
        C::Producer => {
            imports.extend(semantics.imports.iter().map(|fact| (*fact).to_string()));
            imports.push("producer-owned live-in register versions".into());
            exports.extend(semantics.exports.iter().map(|fact| (*fact).to_string()));
            exports.push("one deterministic payload version for the following fixed publication node".into());
            required_exit_facts.push("payload computation completes before the fixed publish event".into());
        }
        C::Ppo13AddressProducer => {
            imports.extend([
                "the exact H0 X-load result version".into(),
                "the request-supported S12 V34 deterministic value-operation domain".into(),
            ]);
            exports.extend([
                "a contiguous ordinary-GPR producer chain sourced from the X-load version".into(),
                "the terminal proven-zero version consumed by the fixed Probe address ADD".into(),
            ]);
            required_exit_facts.push(
                "the fixed Probe address and designated Probe read-from source are preserved".into(),
            );
        }
        C::Consumer => {
            imports.extend(semantics.imports.iter().map(|fact| (*fact).to_string()));
            if !is_b2_stable_read {
                imports.push("an already acquired peer snapshot or designated load result".into());
            }
            exports.extend(semantics.exports.iter().map(|fact| (*fact).to_string()));
            if is_b2_stable_read {
                exports.push("each frozen shared-image load feeds an ordinary GPR consumer".into());
                required_exit_facts.push("the slot has no memory writes".into());
            } else {
                exports.push("the imported peer value is consumed by an ordinary successor".into());
                required_exit_facts.push("the consumer does not modify the frozen imported snapshot".into());
            }
            if rule.scenario == S::S14 {
                imports.extend([
                    "the exact AMO-old-value version".into(),
                    "the exact dependent Data-load result version".into(),
                ]);
                required_exit_facts.push(
                    "the post-proof consumer is a memory-free GPR chain from both imports".into(),
                );
            }
        }
        C::Interference => {
            imports.push("deterministic local inputs independent of protocol history".into());
            imports.push(semantics.private_scratch_role.into());
            exports.push("independent local work completed without changing protocol payloads".into());
            required_exit_facts.push("all published outboxes, frozen snapshots, and control words are unchanged".into());
        }
        C::SystemTest => {
            imports.extend(semantics.imports.iter().map(|fact| (*fact).to_string()));
            exports.extend(semantics.exports.iter().map(|fact| (*fact).to_string()));
            required_exit_facts.push("the assigned system capsule exits through its fixed restore path".into());
        }
        C::EdgeRewrite => {
            imports.extend(semantics.imports.iter().map(|fact| (*fact).to_string()));
            exports.extend(semantics.exports.iter().map(|fact| (*fact).to_string()));
            exports.push("the designated syntax-dependency and read-from obligations".into());
            required_exit_facts.push("proof-critical dependency nodes remain locked unless separately certified".into());
        }
        C::NoRandom => {
            imports.extend(["fixed INIT/READY protocol state".to_string(), "protected scene live-ins".to_string()]);
            exports.extend(["fixed RESTORE/DONE protocol state".to_string(), "no data access after DONE".to_string()]);
            required_exit_facts.extend(rule.protected_core_boundaries.iter().map(|fact| (*fact).to_string()));
        }
    }

    let mut allowed_effect_families = if slot.locked {
        Vec::new()
    } else {
        match category {
            C::Dataflow => {
                let mut families = vec![FragmentScenarioSlotEffectFamily::GprArithmetic];
                if rule.scenario == S::B0 {
                    // B0's one certified V23 local-call capsule contains a
                    // closed local JAL/JALR edge; its dedicated validator
                    // proves the exact targets and TEMP-link restoration.
                    families.push(FragmentScenarioSlotEffectFamily::ControlFlow);
                }
                families
            }
            C::PrivateRw => vec![
                FragmentScenarioSlotEffectFamily::GprArithmetic,
                FragmentScenarioSlotEffectFamily::ScalarLoad,
                FragmentScenarioSlotEffectFamily::ScalarStore,
            ],
            C::Producer if rule.scenario == S::S19 || rule.scenario == S::S02 => {
                vec![FragmentScenarioSlotEffectFamily::GprArithmetic]
            }
            C::Consumer if rule.scenario == S::S19 => {
                vec![FragmentScenarioSlotEffectFamily::GprArithmetic]
            }
            C::Consumer if rule.scenario == S::S02 => {
                vec![FragmentScenarioSlotEffectFamily::GprArithmetic]
            }
            // S14's random consumer is strictly after the protected
            // wait->AMOSWAP->Z-readback->dependent-Data-load window.  That
            // consumer is an ordinary GPR chain; the dedicated S14
            // materializer also rejects every memory access in its sealed
            // span.  Keep the general slot contract aligned with that
            // scenario-specific invariant instead of inheriting the broader
            // scratch-memory permissions used by message consumers.
            C::Consumer if is_b2_stable_read => vec![
                FragmentScenarioSlotEffectFamily::GprArithmetic,
                FragmentScenarioSlotEffectFamily::ScalarLoad,
            ],
            C::Consumer if rule.scenario == S::S14 => {
                vec![FragmentScenarioSlotEffectFamily::GprArithmetic]
            }
            C::Ppo13AddressProducer => {
                vec![FragmentScenarioSlotEffectFamily::GprArithmetic]
            }
            C::Producer | C::Consumer | C::Interference => vec![
                FragmentScenarioSlotEffectFamily::GprArithmetic,
                FragmentScenarioSlotEffectFamily::ScalarLoad,
                FragmentScenarioSlotEffectFamily::ScalarStore,
            ],
            C::SystemTest => vec![FragmentScenarioSlotEffectFamily::GprArithmetic],
            C::EdgeRewrite | C::NoRandom => Vec::new(),
        }
    };
    if !slot.locked {
        match (rule.scenario, category) {
            (S::B1 | S::S15 | S::S16, C::PrivateRw) => {
                allowed_effect_families.push(FragmentScenarioSlotEffectFamily::Atomic)
            }
            (S::S07, C::PrivateRw) => {
                // The dedicated known-image capsule admits only an image-
                // preserving AMOOR form; its scene verifier checks the exact
                // K-preserving operand and full byte image.
                allowed_effect_families.push(FragmentScenarioSlotEffectFamily::Atomic)
            }
            (S::S21, C::Dataflow) => {
                allowed_effect_families.push(FragmentScenarioSlotEffectFamily::FloatingPoint);
                allowed_effect_families.push(FragmentScenarioSlotEffectFamily::CsrState);
            }
            (S::S22, C::Dataflow | C::PrivateRw) => {
                allowed_effect_families.push(FragmentScenarioSlotEffectFamily::Vector);
                allowed_effect_families.push(FragmentScenarioSlotEffectFamily::CsrState);
            }
            (S::S17, C::SystemTest) => {
                allowed_effect_families.push(FragmentScenarioSlotEffectFamily::SystemCode)
            }
            (S::S18 | S::S19, C::SystemTest) => {
                allowed_effect_families.push(FragmentScenarioSlotEffectFamily::PageTable)
            }
            _ => {}
        }
    }

    let writable_memory_roles = if slot.locked {
        Vec::new()
    } else {
        let role = match category {
            C::PrivateRw if rule.scenario == S::S01 => "OWN_BYTE_LANE(hart)",
            C::PrivateRw => semantics.writable_scene_role,
            C::Producer if rule.scenario == S::B4 => "OWN_REQUEST_OUTBOX(hart)",
            C::Producer if rule.scenario == S::S09 => "CORR_PUBLICATION_WORD_ONLY",
            C::Producer if rule.scenario == S::S01 => "OWN_BYTE_LANE(hart)",
            C::Producer if rule.scenario == S::S04 => "SCENE_ALIAS_OBJECT_ONLY",
            C::Producer if rule.scenario == S::B2 => "B2_SHARED_TABLE_INIT_ONLY",
            C::Producer if rule.scenario == S::S18 => "S18_PAGE_PAYLOAD_DATA_ONLY",
            C::Producer | C::Consumer if rule.scenario == S::S02 => "",
            C::Producer if rule.scenario == S::S19 => "",
            C::Producer if rule.scenario == S::S20 => "CMO_BLOCK_IMAGE_PRESERVING_ONLY",
            C::Ppo13AddressProducer => "",
            C::Consumer if rule.scenario == S::S14 => "",
            C::Interference if rule.scenario == S::S06 => "OWN_FALSE_SHARING_LANE(hart)",
            C::Producer | C::Consumer | C::Interference => semantics.private_scratch_role,
            C::SystemTest if rule.scenario == S::S17 => "EXECUTABLE_CODE_SLOT_ONLY",
            C::SystemTest if rule.scenario == S::S18 => "PROFILE_BOUND_PAGE_TABLE_OBJECTS_ONLY",
            C::SystemTest if rule.scenario == S::S19 => "EXPECTED_FAULT_PAGE_TABLE_FIXTURE_ONLY",
            C::Dataflow | C::EdgeRewrite | C::NoRandom | C::SystemTest => "",
        };
        if role.is_empty() {
            Vec::new()
        } else {
            let mut roles = vec![role.to_string()];
            if category == C::Interference && rule.scenario == S::S06 {
                roles.push(semantics.private_scratch_role.to_string());
            }
            roles
        }
    };

    // Read permissions are independent from write permissions. A consumer can
    // read an acquired/frozen object without being allowed to modify it, and
    // INIT-only producers/outboxes must not become readable merely because
    // they appear in the write-role list.
    let mut readable_memory_roles = Vec::new();
    if !slot.locked {
        match category {
            C::PrivateRw => readable_memory_roles.extend(writable_memory_roles.iter().cloned()),
            C::Producer | C::Consumer | C::Interference => {
                if !semantics.private_scratch_role.is_empty() {
                    readable_memory_roles.push(semantics.private_scratch_role.to_string());
                }
                match (rule.scenario, category) {
                    // These are the randomized slots whose declared inputs
                    // include shared bytes: the frozen B2 table, S01's
                    // post-JOIN word image, and S06's peer-owned word after
                    // the fixed rendezvous.
                    (S::B2, C::Consumer) if is_b2_stable_read => {
                        readable_memory_roles.push("B2_FROZEN_SHARED_IMAGE_READ_ONLY".into());
                    }
                    (S::B2, C::Consumer) => {
                        readable_memory_roles.push("B2_SHARED_TABLE_READ_ONLY".into());
                    }
                    (S::S01, C::Consumer) => {
                        readable_memory_roles.push("JOINED_BYTE_IMAGE_READ_ONLY".into());
                    }
                    (S::S06, C::Consumer) => {
                        readable_memory_roles.push("PEER_FALSE_SHARING_LANE(hart)".into());
                    }
                    // Before JOIN, false-sharing interference can read only
                    // its own lane; the peer lane is opened to the consumer
                    // slot above, which follows the JOIN.
                    (S::S06, C::Interference) => readable_memory_roles.extend(
                        writable_memory_roles
                            .iter()
                            .filter(|role| role.starts_with("OWN_FALSE_SHARING_LANE"))
                            .cloned(),
                    ),
                    _ => {}
                }

                // Permit same-slot reads of ordinary scene-owned objects,
                // but never infer a read grant from a one-shot outbox or an
                // INIT-only table/page payload writer role.
                for role in &writable_memory_roles {
                    if !matches!(
                        role.as_str(),
                        "OWN_REQUEST_OUTBOX(hart)"
                            | "CORR_PUBLICATION_WORD_ONLY"
                            | "B2_SHARED_TABLE_INIT_ONLY"
                            | "S18_PAGE_PAYLOAD_DATA_ONLY"
                            | "EXECUTABLE_CODE_SLOT_ONLY"
                    ) && !readable_memory_roles.contains(role)
                    {
                        readable_memory_roles.push(role.clone());
                    }
                }
            }
            C::SystemTest => {
                if !semantics.private_scratch_role.is_empty() {
                    readable_memory_roles.push(semantics.private_scratch_role.to_string());
                }
            }
            C::Dataflow | C::Ppo13AddressProducer | C::EdgeRewrite | C::NoRandom => {}
        }
    }

    let mut forbidden_aliases = semantics
        .forbidden_aliases
        .iter()
        .map(|alias| (*alias).to_string())
        .collect::<Vec<_>>();
    let category_forbidden: &[&str] = match category {
        C::Dataflow => &["fixed protocol/control storage", "protected successor live-in versions"],
        C::PrivateRw => &["control objects", "peer-owned bytes", "every byte outside writable_memory_roles"],
        C::Producer => &["peer-owned or already frozen payloads", "protocol control words"],
        C::Ppo13AddressProducer => &[
            "all memory effects and ordering instructions",
            "GPR writes outside the designated S12 ordinary value register",
            "the fixed Probe address register and initialized Probe image",
        ],
        C::Consumer if rule.scenario == S::S14 => &[
            "all memory reads and writes in the post-proof consumer span",
            "writes to the protected AMO/readback objects",
            "TEMP poll counts as ordinary data",
        ],
        C::Consumer => &["writes to the acquired peer snapshot", "TEMP poll counts as ordinary data"],
        C::Interference => &["all outboxes", "all control words", "any undeclared cross-hart object"],
        C::SystemTest => &["unassigned system/code/page-table state", "protocol control words"],
        C::EdgeRewrite => &["protected proof-region memory locations", "extra ordering or replacement writes"],
        C::NoRandom => &["test data overlapping control storage", "any randomized instruction in the fixed protocol window"],
    };
    forbidden_aliases.extend(category_forbidden.iter().map(|alias| (*alias).to_string()));

    let mut allowed_register_write_roles = if slot.locked {
        Vec::new()
    } else {
        match category {
            C::Dataflow => vec![
                "slot-local/dead GPR versions".to_string(),
                "explicitly exported GPR result versions".to_string(),
            ],
            C::PrivateRw => vec![
                "slot-local/dead GPR versions".to_string(),
                "explicitly exported GPR result versions".to_string(),
                "address/data temporaries whose live ranges do not cross the slot".to_string(),
            ],
            C::Producer => vec![
                "producer-local GPR versions".to_string(),
                "the designated payload export version".to_string(),
            ],
            C::Ppo13AddressProducer => vec![
                "the designated S12 ordinary value GPR version at each producer step".to_string(),
                "the terminal zero version consumed by the fixed Probe address ADD".to_string(),
            ],
            C::Consumer => vec![
                "consumer-local GPR versions".to_string(),
                "the designated consumer result export version".to_string(),
            ],
            C::Interference => vec![
                "independent local GPR versions".to_string(),
                "no protocol payload or control live-ins".to_string(),
            ],
            C::SystemTest => vec![
                "capsule-declared scratch GPR versions".to_string(),
                "no unlisted protocol or runtime-reserved registers".to_string(),
            ],
            C::EdgeRewrite | C::NoRandom => Vec::new(),
        }
    };
    if !slot.locked {
        match (rule.scenario, category) {
            (S::S21, C::Dataflow) => allowed_register_write_roles.extend([
                "initialized FPR destination at the selected complete format width".to_string(),
                "declared GPR conversion/consumer destination versions".to_string(),
            ]),
            (S::S22, C::Dataflow | C::PrivateRw) => allowed_register_write_roles.extend([
                "non-overlapping vector destination group for the certified SEW/LMUL shape".to_string(),
                "declared scalar GPR/vector extraction result versions".to_string(),
            ]),
            _ => {}
        }
        if !writable_memory_roles.is_empty() || !readable_memory_roles.is_empty() {
            allowed_register_write_roles.push(
                "dedicated provider-relative address register for declared memory accesses".to_string(),
            );
        }
    }

    let protected_dependencies: &[&str] = if is_b2_stable_read && category == C::Dataflow {
        &["frozen-image consumer accumulator feeds the final ordinary GPR dataflow result"]
    } else if is_b2_stable_read {
        &[
            "frozen shared-image load value feeds an ordinary GPR consumer",
            "all BODY memory effects are reads from the initialized shared image",
        ]
    } else {
        match rule.scenario {
        S::B0 => &["fixed successor live-ins retain their entry versions"],
        S::B1 => &["each private access address and store-data producer remains live through its access"],
        S::B2 => &["shared table INIT writer precedes READY; acquired read value feeds an ordinary consumer"],
        S::B3 | S::S07 => &["each same-image update consumes the prior certified object image"],
        S::B4 | S::S08 => &["payload producer precedes publication; acquired peer load feeds its response consumer"],
        S::S01 => &["each byte-lane producer precedes its store; wide load occurs only after JOIN"],
        S::S02 => &["young stores merge into the designated complete-width load"],
        S::S03 => &["guard load retains the designated older-store source"],
        S::S04 => &["both VA producers resolve to the same designated PA object"],
        S::S05 => &["cross-page producer values feed the exact split accesses and readback"],
        S::S06 => &["peer-owned word load occurs after JOIN and feeds an ordinary consumer"],
        S::S09 => &["one-shot X publication precedes the successful poll and same-address reads"],
        S::S10 => &["X-load value reaches the data-dependency fold and Y publication"],
        S::S11 => &["X-load controls the branch that guards the Y store"],
        S::S12 => &["X-load reaches the designated Probe effective address"],
        S::S13 => &["successful wait load reaches Z store data; designated Z read feeds Data address"],
        S::S14 => &["successful wait load controls the relaxed AMO and its returned value is consumed"],
        S::S15 => &["successful SC readback feeds the protected retry/result recurrence"],
        S::S16 => &["OLD/NEW producers feed successful CAS; both returned values have ordinary consumers"],
        S::S17 => &["installed code bytes precede local fence.i and indirect execution"],
        S::S18 => &["leaf-PTE publication/acquire precedes local sfence.vma and translated load"],
        S::S19 => &["ordinary producer establishes the fault destination; skipped load preserves that value through resume; restored translation precedes normal readback"],
        S::S20 => &["deterministic block image survives CMO and feeds ordinary readback consumers"],
        S::S21 => &["FP producer/result versions connect to declared GPR/FP consumers"],
        S::S22 => &["vector active-value producers connect through the declared vector/scalar consumers"],
        }
    };
    let protected_dependencies = protected_dependencies
        .iter()
        .map(|dependency| (*dependency).to_string())
        .collect::<Vec<_>>();
    let protected_relationship = if is_b2_stable_read {
        FragmentScenarioProtectedRelationship::FrozenSharedImageLoadConsumer
    } else {
        match rule.scenario {
        S::B0 => FragmentScenarioProtectedRelationship::FixedSuccessorLiveIns,
        S::B1 => FragmentScenarioProtectedRelationship::PrivateAddressAndStoreData,
        S::B2 => FragmentScenarioProtectedRelationship::SharedTableInitAndLoadConsumer,
        S::B3 | S::S07 => FragmentScenarioProtectedRelationship::StableUpdateImage,
        S::B4 | S::S08 => FragmentScenarioProtectedRelationship::PeerRoundTripPayload,
        S::S01 => FragmentScenarioProtectedRelationship::ByteLaneOwnershipAndJoin,
        S::S02 => FragmentScenarioProtectedRelationship::StoreMergeReadFrom,
        S::S03 => FragmentScenarioProtectedRelationship::ForwardingGuardReadFrom,
        S::S04 => FragmentScenarioProtectedRelationship::VaToPaAlias,
        S::S05 => FragmentScenarioProtectedRelationship::SplitAccessImage,
        S::S06 => FragmentScenarioProtectedRelationship::PeerWordAfterJoin,
        S::S09 => FragmentScenarioProtectedRelationship::CorrPublicationAndObservation,
        S::S10 => FragmentScenarioProtectedRelationship::DataDependencyCycle,
        S::S11 => FragmentScenarioProtectedRelationship::ControlDependencyCycle,
        S::S12 => FragmentScenarioProtectedRelationship::Ppo13AddressDependency,
        S::S13 => FragmentScenarioProtectedRelationship::Ppo12StoreForward,
        S::S14 => FragmentScenarioProtectedRelationship::AmoReadbackDependency,
        S::S15 => FragmentScenarioProtectedRelationship::LrScSuccessfulReadback,
        S::S16 => FragmentScenarioProtectedRelationship::SuccessfulCasResults,
        S::S17 => FragmentScenarioProtectedRelationship::CodePublicationRestore,
        S::S18 => FragmentScenarioProtectedRelationship::TranslationLifecycle,
        S::S19 => FragmentScenarioProtectedRelationship::ExpectedFaultRecovery,
        S::S20 => FragmentScenarioProtectedRelationship::CmoImagePreservation,
        S::S21 => FragmentScenarioProtectedRelationship::FloatingPointStateFlow,
        S::S22 => FragmentScenarioProtectedRelationship::VectorStateFlow,
        }
    };

    let protected_reads_from: &[&str] = if is_b2_stable_read && category == C::Dataflow {
        &["the frozen shared-image consumer result imported as the dataflow entry version"]
    } else if is_b2_stable_read {
        &["initialized immutable shared-image bytes; no BODY writer is permitted"]
    } else {
        match rule.scenario {
        S::B2 => &["shared table byte image established by INIT before READY"],
        S::B3 => &["initial invariant byte image and the scene's same-value update writers"],
        S::B4 | S::S08 => &["unique peer outbox/response publication for the acquired snapshot"],
        S::S01 => &["each hart's designated owned-byte store before the post-JOIN full-width read"],
        S::S02 => &["youngest covering byte stores in the designated merge window"],
        S::S03 => &["designated older store for each forwarding guard byte"],
        S::S04 => &["initialized PA word and the VA-aliased writer set after address normalization"],
        S::S05 => &["the initialized backing-page bytes covered by the split access"],
        S::S06 => &["peer-owned word established before JOIN and read by the post-JOIN load"],
        S::S07 => &["known K byte image retained by every invariant update before final readback"],
        S::S09 => &["unique one-shot X publication; no later X writer before DONE"],
        S::S10 => &["initial X store or designated peer X publication; successful Y publication"],
        S::S11 => &["designated peer Y publication observed by the successful poll"],
        S::S12 => &["designated Probe publication/read relation in the fixed PPO13 core"],
        S::S13 => &["designated Z store, with no intervening same-address overwrite"],
        S::S14 => &["unique successful poll publication and designated relaxed AMO object"],
        S::S15 => &["successful SC's designated readback value for each retry unit"],
        S::S16 => &["the successful CAS owner and its exact OLD/NEW memory image"],
        S::S17 => &["the published code-version bytes installed before the executing hart's fence.i"],
        S::S18 => &["published active leaf-PTE version for each translated read"],
        S::S19 => &["restored baseline leaf-PTE image for the final translated read"],
        S::S20 => &["typed block initialization and update stores before the CMO readback"],
        _ => &[],
        }
    };
    let protected_reads_from = protected_reads_from
        .iter()
        .map(|owner| (*owner).to_string())
        .collect::<Vec<_>>();

    let trap_policy = Some(if category == C::NoRandom {
        FragmentScenarioSlotTrapPolicy::NoRandomInstruction
    } else if rule.scenario == S::S19 && category == C::SystemTest {
        FragmentScenarioSlotTrapPolicy::FixedExpectedFaultWithNormalRecovery
    } else if matches!(category, C::Dataflow | C::PrivateRw) {
        FragmentScenarioSlotTrapPolicy::ExistingRandomSkipPolicy
    } else {
        FragmentScenarioSlotTrapPolicy::RequiredNormal
    });
    let termination_budget = Some(if slot.locked {
        "fixed scene exit contract; protected polls/loops retain their scene-specific finite protocol bound".to_string()
    } else {
        "bounded by the sealed request BODY budget and the per-hart expanded-machine-instruction ceiling".to_string()
    });
    let forbid_extra_ordering = matches!(
        rule.scenario,
        S::S02 | S::S09 | S::S10 | S::S11 | S::S12 | S::S13 | S::S14
    ) && (category == C::EdgeRewrite || !slot.locked);

    FragmentScenarioSlotContract {
        slot_id: format!(
            "{}::{}::{}",
            rule.scenario.as_str(),
            rule.variant,
            slot_category_name(category)
        ),
        imports,
        exports,
        allowed_effect_families,
        allowed_register_write_roles,
        writable_memory_roles,
        readable_memory_roles,
        forbidden_aliases,
        protected_dependencies,
        protected_relationships: vec![protected_relationship],
        protected_reads_from,
        forbid_extra_ordering,
        trap_policy,
        termination_budget,
        required_exit_facts,
        no_random_window: category == C::NoRandom,
        core_locked: slot.locked,
    }
}

fn slot_category_name(category: FragmentRandomSlotCategory) -> &'static str {
    match category {
        C::Dataflow => "dataflow",
        C::PrivateRw => "private_rw",
        C::Producer => "producer",
        C::Ppo13AddressProducer => "ppo13_address_producer",
        C::Consumer => "consumer",
        C::Interference => "interference",
        C::SystemTest => "system_test",
        C::NoRandom => "no_random",
        C::EdgeRewrite => "edge_rewrite",
    }
}

/// Bind each emitted randomized site to exactly one open slot and enforce its
/// concrete instruction, register, and byte-write effects against that slot's
/// contract. This runs in the canonical sealed-fragment validation path; it
/// deliberately fails closed when a RandomBody site has no named owner.
pub(super) fn validate_materialized_slot_contracts(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
) -> Result<(), String> {
    let Some(rule) = rule_for_fragment(fragment.kind, &fragment.variant) else {
        return Ok(());
    };

    if rule.scenario == S::S02 {
        validate_s02_store_merge_targets(fragment, request, rule)?;
    }

    let mut owned_spans = BTreeMap::<(u32, usize, usize, String), FragmentRandomSlotCategory>::new();
    for hart in 0..fragment.code.len().min(2) {
        let roles = fragment
            .instruction_roles
            .get(hart)
            .ok_or_else(|| "sealed slot validator has no role stream".to_string())?;
        let seal = fragment
            .seals
            .get(hart)
            .ok_or_else(|| "sealed slot validator has no hart seal".to_string())?;
        let spans = fragment
            .scene_spans
            .get(hart)
            .ok_or_else(|| "sealed slot validator has no Scene span stream".to_string())?;
        for span in spans {
            if span.first_ordinal > span.end_ordinal
                || span.end_ordinal > roles.len()
                || span.end_ordinal > seal.end
            {
                return Err(format!(
                    "{} instance {} has malformed slot span `{}`",
                    rule.scenario, fragment.instance_id, span.slot_id
                ));
            }
        }

        for (ordinal, role) in roles.iter().copied().enumerate() {
            if role != FragmentInstructionRole::RandomBody {
                continue;
            }
            if request.randomization == FragmentRandomization::Off
                || request.body_length_range.max == 0
            {
                return Err(format!(
                    "{} instance {} emitted randomized site h{hart}:o{ordinal} for an off/zero-budget request",
                    rule.scenario, fragment.instance_id
                ));
            }
            if ordinal < seal.body_start || ordinal >= seal.body_end {
                return Err(format!(
                    "{} instance {} randomized site h{hart}:o{ordinal} is outside BODY",
                    rule.scenario, fragment.instance_id
                ));
            }

            let mut candidates = spans
                .iter()
                .filter(|span| span.first_ordinal <= ordinal && ordinal < span.end_ordinal)
                .filter_map(|span| {
                    slot_category_for_emitter_span(rule, &span.slot_id).map(|category| {
                        (span.end_ordinal - span.first_ordinal, span.clone(), category)
                    })
                })
                .collect::<Vec<_>>();

            // The two B0 local-CFG shapes materialize their already-certified
            // inline dataflow slots directly in the branch/loop core. Their
            // existing shape verifier owns the CFG; this supplies the exact
            // Dataflow policy row without inventing an emitter insertion span.
            if candidates.is_empty()
                && rule.scenario == S::B0
                && matches!(rule.variant, "forward-diamond" | "bounded-loop")
            {
                candidates.push((0, SceneEmissionSpan {
                    slot_id: "inline-certified-dataflow".into(),
                    first_ordinal: ordinal,
                    end_ordinal: ordinal + 1,
                }, C::Dataflow));
            }

            if candidates.is_empty() {
                return Err(format!(
                    "{} instance {} randomized site h{hart}:o{ordinal} has no named slot owner",
                    rule.scenario, fragment.instance_id
                ));
            }
            let narrowest = candidates
                .iter()
                .map(|(length, _, _)| *length)
                .min()
                .unwrap_or_default();
            let narrowest_categories = candidates
                .iter()
                .filter(|(length, _, _)| *length == narrowest)
                .map(|(_, _, category)| *category)
                .collect::<BTreeSet<_>>();
            if narrowest_categories.len() != 1 {
                return Err(format!(
                    "{} instance {} randomized site h{hart}:o{ordinal} belongs to ambiguous slot categories {:?}",
                    rule.scenario, fragment.instance_id, narrowest_categories
                ));
            }
            let category = *narrowest_categories.iter().next().unwrap();
            let owners = candidates
                .iter()
                .filter(|(length, _, found)| *length == narrowest && *found == category)
                .map(|(_, span, _)| span)
                .collect::<Vec<_>>();
            if owners.len() != 1 {
                return Err(format!(
                    "{} instance {} randomized site h{hart}:o{ordinal} has {} equally specific `{}` slot owners",
                    rule.scenario,
                    fragment.instance_id,
                    owners.len(),
                    slot_category_name(category)
                ));
            }
            let owner = owners[0].clone();
            let contract = rule
                .slots
                .iter()
                .find(|slot| slot.category == category)
                .map(|slot| slot_contract(rule, slot))
                .ok_or_else(|| {
                    format!(
                        "{} slot span `{}` maps to unregistered category {}",
                        rule.scenario,
                        owner.slot_id,
                        slot_category_name(category)
                    )
                })?;
            if contract.core_locked
                || contract.no_random_window
                || contract.allowed_effect_families.is_empty()
            {
                return Err(format!(
                    "{} instance {} randomized site h{hart}:o{ordinal} enters locked slot `{}`",
                    rule.scenario, fragment.instance_id, contract.slot_id
                ));
            }
            owned_spans.insert(
                (
                    hart as u32,
                    owner.first_ordinal,
                    owner.end_ordinal,
                    owner.slot_id.clone(),
                ),
                category,
            );
        }
    }

    // These certified randomized producers retain RequiredStep roles so the
    // existing normal-completion contract remains in force. Their exact named
    // spans bind them to Producer policy alongside ordinary RandomBody slots.
    for (hart, spans) in fragment.scene_spans.iter().enumerate().take(2) {
        for span in spans.iter().filter(|span| {
            span.first_ordinal < span.end_ordinal
                && match rule.scenario {
                    S::B2 => span
                        .slot_id
                        .starts_with(B2_TABLE_INIT_PRODUCER_SPAN_PREFIX),
                    S::S18 => matches!(
                        span.slot_id.as_str(),
                        S18_PAGE_PAYLOAD_OLD_SPAN_ID | S18_PAGE_PAYLOAD_NEW_SPAN_ID
                    ),
                    S::S19 => span.slot_id == S19_FAULT_VALUE_PRODUCER_SPAN_ID,
                    _ => false,
                }
        }) {
            owned_spans.insert(
                (
                    hart as u32,
                    span.first_ordinal,
                    span.end_ordinal,
                    span.slot_id.clone(),
                ),
                C::Producer,
            );
        }
    }

    // The V36 S22 VCSR alias capsule is randomized by its legal immediate,
    // but keeps RequiredStep roles so its complete six-instruction state
    // transition is mandatory. Bind the named range to the same concrete slot
    // effect/frame checks as the ordinary Dataflow RandomBody sites.
    let vector_csr_alias_enabled = spec
        .is_some_and(|spec| request.admits_vector_csr_alias_dataflow(spec));
    for hart in 0..2usize {
        let spans = fragment.scene_spans[hart]
            .iter()
            .filter(|span| span.slot_id == VECTOR_CSR_ALIAS_DATAFLOW_SPAN_ID)
            .collect::<Vec<_>>();
        if spans.len() != usize::from(vector_csr_alias_enabled) {
            return Err(format!(
                "S22 instance {} V36 VCSR alias span presence disagrees with its positive-budget/profile gate on hart {hart}",
                fragment.instance_id
            ));
        }
        if let [span] = spans.as_slice() {
            let seal = &fragment.seals[hart];
            let roles = &fragment.instruction_roles[hart];
            if span.first_ordinal >= span.end_ordinal
                || span.first_ordinal < seal.body_start
                || span.end_ordinal > seal.body_end
                || span.end_ordinal > seal.end
                || (span.first_ordinal..span.end_ordinal).any(|ordinal| {
                    roles.get(ordinal) != Some(&FragmentInstructionRole::RequiredStep)
                })
            {
                return Err(format!(
                    "S22 instance {} V36 VCSR alias span is not a RequiredStep capsule inside BODY on hart {hart}",
                    fragment.instance_id
                ));
            }
            owned_spans.insert(
                (
                    hart as u32,
                    span.first_ordinal,
                    span.end_ordinal,
                    span.slot_id.clone(),
                ),
                C::Dataflow,
            );
        }
    }

    for ((hart, first, end, slot_id), category) in owned_spans {
        let slot = rule
            .slots
            .iter()
            .find(|slot| slot.category == category)
            .ok_or_else(|| format!("{} has no {} slot rule", rule.scenario, slot_category_name(category)))?;
        let contract = slot_contract(rule, slot);
        if category == C::Ppo13AddressProducer
            && !s12_ppo13_v34_slot_enabled(request, spec)
        {
            return Err(format!(
                "{} instance {} materialized its V34+ PPO13 producer without an isolated V34-or-later descriptor, positive BODY budget, or certified ALU domain",
                rule.scenario, fragment.instance_id
            ));
        }
        if slot.locked || contract.core_locked || contract.no_random_window {
            return Err(format!(
                "{} instance {} materialized randomized slot `{slot_id}` inside a locked core",
                rule.scenario, fragment.instance_id
            ));
        }
        validate_slot_effect_range(fragment, request, rule, &contract, hart as usize, first, end)?;
    }

    // Dynamically installed S17 code has no source-stream ordinal. Its exact
    // artifact, code writes, call sites, and execution path are independently
    // replayed by the existing system-capsule verifier; bind the category to
    // the open system contract here rather than counting it as an unowned
    // source instruction.
    if rule.scenario == S::S17
        && fragment.system.as_ref().is_some_and(|system| {
            system.code_versions.iter().any(|version| {
                version.mode == FragmentCodeVersionMode::Random
                    && version.random_alu_instruction_count > 0
            })
        })
    {
        let system_slot = rule
            .slots
            .iter()
            .find(|slot| slot.category == C::SystemTest)
            .ok_or_else(|| "S17 randomized code has no SystemTest slot contract".to_string())?;
        let contract = slot_contract(rule, system_slot);
        if system_slot.locked
            || !contract
                .allowed_effect_families
                .contains(&FragmentScenarioSlotEffectFamily::SystemCode)
        {
            return Err("S17 randomized code is not admitted by an open SystemCode contract".into());
        }
    }
    Ok(())
}

/// Bind each fixed S02 store-merge target to its explicit sealed target span.
/// The RandomBody producer and readback-consumer spans are separately bound
/// by the general open-slot validator; these RequiredStep spans make the
/// producer -> store-age chain -> merged-load -> consumer shape concrete even
/// when randomization is off or the optional budget is zero.
fn validate_s02_store_merge_targets(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    rule: &ScenarioRule,
) -> Result<(), String> {
    let target_kinds = [
        "store-0",
        "store-1",
        "store-2",
        "readback",
    ];
    let private_slot = rule
        .slots
        .iter()
        .find(|slot| slot.category == C::PrivateRw)
        .ok_or_else(|| "S02 target materializer has no PrivateRw contract".to_string())?;
    let contract = slot_contract(rule, private_slot);

    for hart in 0..2 {
        let prefix = format!("s02-store-merge-h{hart}-i");
        let scene_spans = fragment
            .scene_spans
            .get(hart)
            .ok_or_else(|| "S02 target materializer has no sealed span stream".to_string())?;
        let roles = fragment
            .instruction_roles
            .get(hart)
            .ok_or_else(|| "S02 target materializer has no instruction-role stream".to_string())?;
        let traceable = fragment
            .code
            .get(hart)
            .ok_or_else(|| "S02 target materializer has no instruction stream".to_string())?
            .iter()
            .filter(|instruction| super::is_traceable(instruction))
            .collect::<Vec<_>>();
        let mut groups = BTreeMap::<usize, BTreeMap<&str, &SceneEmissionSpan>>::new();
        for span in scene_spans.iter().filter(|span| {
            span.slot_id.starts_with(&prefix) && span.slot_id.contains("-target-")
        }) {
            let suffix = span
                .slot_id
                .strip_prefix(&prefix)
                .ok_or_else(|| "S02 target span lost its stable prefix".to_string())?;
            let (step, target) = suffix
                .split_once("-target-")
                .ok_or_else(|| format!("S02 span `{}` has a malformed target identity", span.slot_id))?;
            let step = step
                .parse::<usize>()
                .map_err(|_| format!("S02 span `{}` has an invalid iteration", span.slot_id))?;
            if !target_kinds.contains(&target) {
                continue;
            }
            if groups.entry(step).or_default().insert(target, span).is_some() {
                return Err(format!("S02 h{hart} iteration {step} duplicates target `{target}`"));
            }
        }
        if groups.is_empty() {
            return Err(format!("S02 h{hart} has no sealed target spans for its store-merge body"));
        }

        for (step, targets) in groups {
            if targets.len() != target_kinds.len()
                || target_kinds.iter().any(|target| !targets.contains_key(target))
            {
                return Err(format!("S02 h{hart} iteration {step} has an incomplete store-merge target chain"));
            }
            let mut access_offsets = BTreeMap::<&str, (u64, u8, bool)>::new();
            for target in target_kinds {
                let span = targets[target];
                if span.end_ordinal != span.first_ordinal.saturating_add(1)
                    || span.end_ordinal > traceable.len()
                    || span.end_ordinal > roles.len()
                {
                    return Err(format!("S02 h{hart} iteration {step} target `{target}` is not one sealed instruction"));
                }
                let ordinal = span.first_ordinal;
                if roles[ordinal] != FragmentInstructionRole::RequiredStep {
                    return Err(format!("S02 h{hart} iteration {step} target `{target}` is not a fixed required step"));
                }
                let instruction = traceable[ordinal];
                let families = sealed_instruction_effect_families(instruction, request)?;
                let expected_family = if target == "readback" {
                    FragmentScenarioSlotEffectFamily::ScalarLoad
                } else {
                    FragmentScenarioSlotEffectFamily::ScalarStore
                };
                if !families.contains(&expected_family)
                    || instruction.memory_operands().len() != 1
                {
                    return Err(format!("S02 h{hart} iteration {step} target `{target}` has the wrong architectural effect"));
                }
                let accesses = fragment
                    .local_accesses
                    .get(hart)
                    .into_iter()
                    .flatten()
                    .filter(|access| access.ordinal == ordinal)
                    .collect::<Vec<_>>();
                if accesses.len() != 1 || accesses[0].poll {
                    return Err(format!("S02 h{hart} iteration {step} target `{target}` lacks one ordinary sealed byte effect"));
                }
                let access = accesses[0];
                let should_write = target != "readback";
                if access.write != should_write {
                    return Err(format!("S02 h{hart} iteration {step} target `{target}` has the wrong read/write direction"));
                }
                access_offsets.insert(target, (access.offset, access.width_bytes, access.write));
                validate_slot_effect_range(
                    fragment,
                    request,
                    rule,
                    &contract,
                    hart,
                    span.first_ordinal,
                    span.end_ordinal,
                )?;
            }
            let (wide_offset, wide_width, _) = access_offsets["store-0"];
            let (half_offset, half_width, _) = access_offsets["store-1"];
            let (byte_offset, byte_width, _) = access_offsets["store-2"];
            let (read_offset, read_width, _) = access_offsets["readback"];
            if !matches!(wide_width, 4 | 8)
                || half_width != 2
                || byte_width != 1
                || read_width != wide_width
                || half_offset != wide_offset.saturating_add(2)
                || byte_offset != wide_offset.saturating_add(3)
                || read_offset != wide_offset
            {
                return Err(format!("S02 h{hart} iteration {step} target byte offsets no longer form the certified wide/half/byte merge"));
            }
        }
    }
    Ok(())
}

fn s12_ppo13_v34_slot_enabled(
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
) -> bool {
    let Some(spec) = spec else {
        return false;
    };
    let request_admits = |mnemonic: &str, is_producer: bool| {
        let mnemonic_lower = mnemonic.to_ascii_lowercase();
        let shape = integer_alu_shape(mnemonic, request.xlen);
        let form_is_supported = if is_producer {
            matches!(
                (mnemonic_lower.as_str(), shape),
                ("add" | "and" | "or" | "sll", Some(IntegerAluShape::Binary))
                    | ("addi", Some(IntegerAluShape::Immediate { .. }))
            )
        } else {
            matches!(
                (mnemonic_lower.as_str(), shape),
                (
                    "xor" | "sub" | "subw" | "slt" | "sltu" | "andn",
                    Some(IntegerAluShape::Binary)
                ) | (
                    "andi" | "sltiu",
                    Some(IntegerAluShape::Immediate { .. })
                )
            )
        };
        form_is_supported
            && request.supports_instruction(mnemonic)
            && spec.opcode_weights.get(mnemonic).copied().unwrap_or(1.0) > 0.0
    };
    spec.rng_scheme.uses_isolated_v34_behavior()
        && request.randomization == FragmentRandomization::On
        && request.body_length_range.max > 0
        && spec.body_length >= 2
        && request
            .alu_ops
            .iter()
            .any(|mnemonic| request_admits(mnemonic, true))
        && request
            .alu_ops
            .iter()
            .any(|mnemonic| request_admits(mnemonic, false))
}

fn slot_category_for_emitter_span(
    rule: &ScenarioRule,
    slot_id: &str,
) -> Option<FragmentRandomSlotCategory> {
    let has = |category| rule.slots.iter().any(|slot| slot.category == category);
    let id = slot_id.to_ascii_lowercase();

    let category = if rule.scenario == S::S02
        && id.starts_with("s02-store-merge-")
        && (id.ends_with("-address-producer")
            || id.ends_with("-payload-0")
            || id.ends_with("-payload-1")
            || id.ends_with("-payload-2"))
    {
        Some(C::Producer)
    } else if rule.scenario == S::S02
        && id.starts_with("s02-store-merge-")
        && id.ends_with("-readback-consumer")
    {
        Some(C::Consumer)
    } else if rule.scenario == S::S22 && id == VECTOR_CSR_ALIAS_DATAFLOW_SPAN_ID {
        // V36 inserts this exact six-step, positive-budget VCSR capsule as
        // RequiredStep instructions. Bind it to S22's open Dataflow policy;
        // its dedicated validator still checks the precise CSR aliases and
        // readback consumers.
        Some(C::Dataflow)
    } else if rule.scenario == S::B2
        && id.starts_with(B2_TABLE_INIT_PRODUCER_SPAN_PREFIX)
    {
        Some(C::Producer)
    } else if id == S19_FAULT_VALUE_PRODUCER_SPAN_ID
        || id.starts_with("s21-fp-gpr-producer-step-")
        || id.starts_with("s22-vector-gpr-producer-step-")
    {
        Some(C::Producer)
    } else if rule.scenario == S::S12 && id == S12_PPO13_PRODUCER_V34_SPAN_ID {
        Some(C::Ppo13AddressProducer)
    } else if id == "s21-fp-memory-gpr-consumer"
        || id == "s21-fp-accrued-flags-consumer"
        || id == "s21-fp-classification-consumer-seed"
        || id.starts_with("s21-fp-classification-consumer-")
        || id == "s22-vector-result-gpr-consumer"
        || id == VECTOR_POST_RESTORE_GPR_CONSUMER_SPAN_ID
        || id.starts_with(S04_STATIC_ALIAS_CONSUMER_SPAN_PREFIX)
    {
        Some(C::Consumer)
    } else if id == INTEGER_DATAFLOW_SPAN_ID
        || id == REGISTER_CHAIN_BODY_SPAN_ID
        || id == REG_LOCAL_CALL_V23_SPAN_ID
        || id == REG_LOCAL_INDIRECT_CALL_V31_SPAN_ID
        || id.starts_with("s21-fp-target-step-")
        || id.starts_with("s22-vector-target-step-")
        || id == "scene.ordered-shared.dataflow-prelude"
        || id == "b3-runtime-init-result-consumer"
        || id == "b3-stable-update-result-consumer"
        || id == "fp-gpr-bit-dataflow"
        || id == "fp-fflags-dataflow"
        || id == "vector-result-consumer"
        || id == "s10-data-dependency-zero-fold"
        || id == "s12-ppo13-zero-fold"
        || id == "s13-ppo12-target-fold"
        || (rule.scenario == S::S07 && id == S07_KNOWN_IMAGE_RESULT_CONSUMER_SPAN_ID)
        || (rule.scenario == S::S08 && id == "prelude-work")
    {
        Some(C::Dataflow)
    } else if id.starts_with(BYTE_LANE_RANDOM_ITERATION_SPAN_PREFIX) {
        // Each S01 randomized iteration is a producer transaction: its
        // request-selected GPR producer and readback consumer surround the
        // owned byte store/load. Bind the complete span to Producer so the
        // Scene permission covers both IntegerRegister and OrdinaryMemory;
        // the Producer policy already restricts memory to this hart's lane.
        Some(if rule.scenario == S::S01 {
            C::Producer
        } else {
            C::PrivateRw
        })
    } else if id.starts_with(BYTE_LANE_RANDOM_PRODUCER_SPAN_PREFIX) {
        Some(C::Producer)
    } else if id == "byte-lane-wide-read-consumer" {
        Some(C::Consumer)
    } else if id == "b2-stable-read-body"
        || id == "b2-shared-table-read-body"
        || id.starts_with(SHARED_TABLE_READ_ITERATION_SPAN_PREFIX)
    {
        Some(C::Consumer)
    } else if id.starts_with(S04_STATIC_ALIAS_ITERATION_SPAN_PREFIX) {
        Some(C::Producer)
    } else if id.starts_with(FALSE_SHARING_OWNER_STEP_SPAN_PREFIX) {
        Some(C::Interference)
    } else if id.starts_with(FALSE_SHARING_SCRATCH_LOAD_SPAN_PREFIX)
        || id.starts_with(FALSE_SHARING_SCRATCH_CONSUMER_SPAN_PREFIX)
    {
        Some(C::Interference)
    } else if id.starts_with(FALSE_SHARING_PEER_CONSUMER_SPAN_PREFIX) {
        Some(C::Consumer)
    } else if id.starts_with("s05-cross-page-") && id.ends_with("-payload-producer") {
        Some(C::Producer)
    } else if id.starts_with("s05-cross-page-") && id.ends_with("-readback-consumer") {
        Some(C::Consumer)
    } else if id.starts_with("s03-forwarding-")
        || id.starts_with("b1-private-memory-")
        || id.starts_with("b1-address-late-access-unit-")
        || id.starts_with("s02-store-merge-")
        || id.starts_with("s05-split-access-")
        || (id.starts_with("s05-cross-page-") && id.ends_with("-complete-iteration"))
        || id == S07_KNOWN_IMAGE_RANDOM_FLOW_SPAN_ID
        || id.starts_with(S07_KNOWN_IMAGE_ITERATION_SPAN_PREFIX)
    {
        Some(C::PrivateRw)
    } else if id == S15_LRSC_AUX_PRELUDE_SPAN_ID {
        Some(C::Dataflow)
    } else if id == S15_LRSC_AUX_CONSUMER_SPAN_ID {
        Some(if has(C::Consumer) { C::Consumer } else { C::Dataflow })
    } else if id == S16_CAS_PAYLOAD_PRODUCER_SPAN_ID
        || id.starts_with(S16_CAS_PAYLOAD_PRODUCER_STEP_SPAN_PREFIX)
        || id.starts_with("s10-data-dependency-producer")
        || id.starts_with("s11-control-dependency-producer")
        || id.starts_with("s09-corr-publish-producer")
        || id.starts_with("s13-ppo12-producer")
        || id == "payload-producer"
        || id == "request-producer"
        || id == "warm-accumulator"
    {
        Some(C::Producer)
    } else if id == "fp-target-gpr-consumer"
        || id == "vector-result-consumer"
        || id == VECTOR_POST_RESTORE_GPR_CONSUMER_SPAN_ID
    {
        Some(C::Dataflow)
    } else if id == ORDERED_SHARED_LOAD_CONSUMER_STEP_SPAN_ID
        || id == ORDERED_SHARED_STORE_PAYLOAD_CONSUMER_SPAN_ID
        || id == ORDERED_SHARED_STORE_PAYLOAD_CONSUMER_STEP_SPAN_ID
        || id == S16_CAS_RESULT_CONSUMER_SPAN_ID
        || id.starts_with(S16_CAS_RESULT_CONSUMER_STEP_SPAN_PREFIX)
        || id == S16_CAS_READBACK_CONSUMER_SPAN_ID
        || id.starts_with(S16_CAS_READBACK_CONSUMER_STEP_SPAN_PREFIX)
        || id == "consumer"
        || id == "request-consumer"
        || id == "response-consumer"
        || id == "s09-corr-consumer"
        || id == "s10-load-consumer"
        || id == "s11-load-consumer"
        || id == "s11-store-payload-consumer"
        || id == "s12-ppo13-consumer"
        || id == "s13-ppo12-consumer"
        || id == "s14-amo-readback-consumer"
        || id == "scene.expected-page-fault.post-recovery-consumer"
        || id == "scene.system-test.s18.old-page-postload-consumer"
        || id == "scene.system-test.s18.new-page-postload-consumer"
        || id == "scene.system-test.s18.restored-page-postload-consumer"
        || id == "scene.system-test.s19.restored-page-postload-consumer"
    {
        Some(C::Consumer)
    } else if id.starts_with("s06-false-sharing-owner-step-")
        || id == "independent-work"
        || id == "request-independent-work"
        || id == "response-independent-work"
    {
        Some(C::Interference)
    } else if id == S18_PAGE_PAYLOAD_OLD_SPAN_ID || id == S18_PAGE_PAYLOAD_NEW_SPAN_ID {
        Some(C::Producer)
    } else if id == "scene.system-test.alu-prelude" {
        Some(if rule.scenario == S::S17 {
            C::SystemTest
        } else {
            C::Dataflow
        })
    } else if rule.scenario == S::S19
        && id == EXPECTED_PAGE_FAULT_RECOVERY_SPAN_ID
    {
        Some(C::Consumer)
    } else if rule.scenario == S::S19 && id == S19_RESTORED_PAGE_POSTLOAD_SPAN_ID {
        Some(C::Consumer)
    } else if rule.scenario == S::S19 && id == S19_FAULT_VALUE_PRODUCER_SPAN_ID {
        Some(C::Producer)
    } else if id == "scene.ordered-shared.dataflow-prelude" {
        Some(C::Dataflow)
    } else if id.starts_with("s20-cmo-preserve-producer-") {
        Some(C::Producer)
    } else if id.starts_with("s20-cmo-preserve-consumer-") {
        Some(C::Consumer)
    } else if id == VECTOR_PRIVATE_ROUNDTRIP_SPAN_ID {
        Some(C::PrivateRw)
    } else {
        None
    }?;

    has(category).then_some(category)
}

/// Resolve a real emitter span to the same closed policy contract used by the
/// canonical sealed-slot checker. Scene materialization persists the contract
/// beside the exact source-ordinal range that emitted the slot.
pub(super) fn policy_contract_for_emitter_span(
    kind: FragmentKind,
    variant: &str,
    slot_id: &str,
) -> Option<(FragmentRandomSlotCategory, FragmentScenarioSlotContract)> {
    let rule = rule_for_fragment(kind, variant)?;
    let category = slot_category_for_emitter_span(rule, slot_id)?;
    let slot = rule.slots.iter().find(|slot| slot.category == category)?;
    Some((category, slot_contract(rule, slot)))
}

/// Rebuild effect families for one actual typed instruction. The canonical
/// slot validator uses the same decoder for admission; Scene emission records
/// the observed set next to the exact named span for downstream replay.
pub(super) fn materialized_effect_families(
    instruction: &RiscvInstruction,
    request: &FragmentProgramRequest,
) -> Result<BTreeSet<FragmentScenarioSlotEffectFamily>, String> {
    sealed_instruction_effect_families(instruction, request)
}

const S18_PAGE_PAYLOAD_OLD_SPAN_ID: &str = "scene.s18-leaf-pte.old-page-payload";
const S18_PAGE_PAYLOAD_NEW_SPAN_ID: &str = "scene.s18-leaf-pte.new-page-payload";
const S04_STATIC_ALIAS_ITERATION_SPAN_PREFIX: &str = "scene.static-va-alias.iteration";

fn validate_slot_effect_range(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    rule: &ScenarioRule,
    contract: &FragmentScenarioSlotContract,
    hart: usize,
    first: usize,
    end: usize,
) -> Result<(), String> {
    let code = fragment
        .code
        .get(hart)
        .ok_or_else(|| "slot contract has no hart code stream".to_string())?
        .iter()
        .filter(|instruction| super::is_traceable(instruction))
        .collect::<Vec<_>>();
    if end > code.len() || first > end {
        return Err(format!(
            "{} slot `{}` escapes the sealed instruction stream",
            rule.scenario, contract.slot_id
        ));
    }
    let allowed_families = contract
        .allowed_effect_families
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    let ordinary_registers = request.registers.ordinary();
    let is_b0_certified_call_capsule = rule.scenario == S::B0
        && contract.category_for_policy() == C::Dataflow
        && fragment.variant == "register-chain"
        && first < end
        && fragment.scene_spans[hart].iter().any(|span| {
            matches!(
                span.slot_id.as_str(),
                REG_LOCAL_CALL_V23_SPAN_ID | REG_LOCAL_INDIRECT_CALL_V31_SPAN_ID
            )
                && span.first_ordinal == first
                && span.end_ordinal == end
        });

    for ordinal in first..end {
        let instruction = code[ordinal];
        let families = sealed_instruction_effect_families(instruction, request)?;
        if families.iter().any(|family| !allowed_families.contains(family)) {
            return Err(format!(
                "{} instance {} slot `{}` site h{}:o{} has undeclared effects {:?}",
                rule.scenario,
                fragment.instance_id,
                contract.slot_id,
                hart,
                ordinal,
                families
            ));
        }
        if families.contains(&FragmentScenarioSlotEffectFamily::ControlFlow)
            && !is_b0_certified_call_capsule
        {
            return Err(format!(
                "{} instance {} slot `{}` site h{}:o{} contains control flow outside the certified B0 local-call capsule",
                rule.scenario, fragment.instance_id, contract.slot_id, hart, ordinal
            ));
        }

        if contract.forbid_extra_ordering
            && families.contains(&FragmentScenarioSlotEffectFamily::MemoryOrdering)
        {
            return Err(format!(
                "{} instance {} slot `{}` adds ordering at h{}:o{}",
                rule.scenario, fragment.instance_id, contract.slot_id, hart, ordinal
            ));
        }

        let destinations = instruction
            .register_operands()
            .into_iter()
            .filter(|operand| operand.usage == RuntimeOperandUsage::Destination)
            .collect::<Vec<_>>();
        for destination in destinations {
            // Only integer x0 discards architectural writes. FPR f0 and
            // vector v0 are ordinary state (v0 may also be the mask
            // register), so they must pass the same declared-role and
            // complete-state gates as every other register in their bank.
            if destination.register.bank == RegisterBank::Integer
                && destination.register.physical_number == 0
            {
                continue;
            }
            if destination.register.bank == RegisterBank::Vector
                && destination.register.physical_number == 0
                && !contract.allowed_register_write_roles.iter().any(|role| {
                    let role = role.to_ascii_lowercase();
                    role.contains("v0") || role.contains("mask destination")
                })
            {
                return Err(format!(
                    "{} instance {} slot `{}` site h{}:o{} writes vector v0 without an explicit mask-register write role",
                    rule.scenario, fragment.instance_id, contract.slot_id, hart, ordinal
                ));
            }
            let role_declared = !contract.allowed_register_write_roles.is_empty();
            let allowed = match destination.register.bank {
                RegisterBank::Integer => {
                    role_declared
                        && (ordinary_registers.contains(&destination.register.physical_number)
                            || (destination.register.physical_number == request.registers.address
                                && contract.allowed_register_write_roles.iter().any(|role| {
                                    role == "dedicated provider-relative address register for declared memory accesses"
                                }))
                            || (is_b0_certified_call_capsule
                                && request
                                    .temp_registers
                                    .contains(destination.register.physical_number)))
                }
                RegisterBank::FloatingPoint => {
                    role_declared
                        && allowed_families
                            .contains(&FragmentScenarioSlotEffectFamily::FloatingPoint)
                        && contract
                            .allowed_register_write_roles
                            .iter()
                            .any(|role| role.contains("FPR"))
                        && request.execution_profile.admits_fp()
                }
                RegisterBank::Vector => {
                    role_declared
                        && allowed_families.contains(&FragmentScenarioSlotEffectFamily::Vector)
                        && contract
                            .allowed_register_write_roles
                            .iter()
                            .any(|role| role.to_ascii_lowercase().contains("vector"))
                        && request.execution_profile.admits_vector()
                }
            };
            if !allowed {
                return Err(format!(
                    "{} instance {} slot `{}` site h{}:o{} writes undeclared {:?} register {}",
                    rule.scenario,
                    fragment.instance_id,
                    contract.slot_id,
                    hart,
                    ordinal,
                    destination.register.bank,
                    destination.register.physical_number
                ));
            }
        }

        let accesses = fragment
            .local_accesses
            .get(hart)
            .into_iter()
            .flatten()
            .filter(|access| access.ordinal == ordinal)
            .collect::<Vec<_>>();
        let has_memory_effect = !instruction.memory_operands().is_empty()
            || families.iter().any(|family| {
                matches!(
                    family,
                    FragmentScenarioSlotEffectFamily::ScalarLoad
                        | FragmentScenarioSlotEffectFamily::ScalarStore
                        | FragmentScenarioSlotEffectFamily::Atomic
                )
            });
        if has_memory_effect && accesses.is_empty() {
            return Err(format!(
                "{} instance {} slot `{}` memory site h{}:o{} has no sealed byte-effect record",
                rule.scenario, fragment.instance_id, contract.slot_id, hart, ordinal
            ));
        }
        for access in accesses {
            let (start, finish) = if let Some(dynamic) = access.dynamic {
                (dynamic.envelope.start, dynamic.envelope.end)
            } else {
                let finish = access
                    .offset
                    .checked_add(u64::from(access.width_bytes))
                    .ok_or_else(|| "slot memory range overflows".to_string())?;
                (access.offset, finish)
            };
            let (control_start, control_size) = request.layout.control_region();
            let control_end = control_start.saturating_add(control_size);
            if access.poll || (start < control_end && control_start < finish) {
                return Err(format!(
                    "{} instance {} slot `{}` accesses protocol control bytes at h{}:o{}",
                    rule.scenario, fragment.instance_id, contract.slot_id, hart, ordinal
                ));
            }
            if access.write
                && !contract.writable_memory_roles.iter().any(|memory_role| {
                    sealed_write_matches_memory_role(
                        rule.scenario,
                        memory_role,
                        hart as u32,
                        start,
                        finish,
                        request,
                    )
                })
            {
                return Err(format!(
                    "{} instance {} slot `{}` write h{}:o{} escapes writable memory roles {:?}",
                    rule.scenario,
                    fragment.instance_id,
                    contract.slot_id,
                    hart,
                    ordinal,
                    contract.writable_memory_roles
                ));
            }
            if !access.write
                && !contract.readable_memory_roles.iter().any(|memory_role| {
                    sealed_read_matches_memory_role(
                        rule.scenario,
                        memory_role,
                        hart as u32,
                        start,
                        finish,
                        request,
                    )
                })
            {
                return Err(format!(
                    "{} instance {} slot `{}` read h{}:o{} escapes readable memory roles {:?}",
                    rule.scenario,
                    fragment.instance_id,
                    contract.slot_id,
                    hart,
                    ordinal,
                    contract.readable_memory_roles
                ));
            }
        }
    }
    Ok(())
}

impl FragmentScenarioSlotContract {
    fn category_for_policy(&self) -> FragmentRandomSlotCategory {
        match self.slot_id.rsplit("::").next().unwrap_or_default() {
            "dataflow" => C::Dataflow,
            "private_rw" => C::PrivateRw,
            "producer" => C::Producer,
            "ppo13_address_producer" => C::Ppo13AddressProducer,
            "consumer" => C::Consumer,
            "interference" => C::Interference,
            "system_test" => C::SystemTest,
            "no_random" => C::NoRandom,
            "edge_rewrite" => C::EdgeRewrite,
            _ => C::NoRandom,
        }
    }
}

fn sealed_instruction_effect_families(
    instruction: &RiscvInstruction,
    request: &FragmentProgramRequest,
) -> Result<BTreeSet<FragmentScenarioSlotEffectFamily>, String> {
    use FragmentScenarioSlotEffectFamily as E;
    use riscv_instruction_types::PseudoInstruction as Pseudo;

    if let RiscvInstruction::Pseudo(pseudo) = instruction {
        return Ok(match pseudo {
            Pseudo::LoadAddress { .. }
            | Pseudo::LoadImmediate { .. }
            | Pseudo::LoadLabelAddress { .. }
            | Pseudo::Move { .. } => BTreeSet::from([E::GprArithmetic]),
            Pseudo::Jump { .. }
            | Pseudo::JumpRegister { .. }
            | Pseudo::Return
            | Pseudo::Call { .. }
            | Pseudo::Tail { .. }
            | Pseudo::BranchNotZero { .. }
            | Pseudo::BranchNotEqual { .. }
            | Pseudo::ConditionalBranch { .. } => BTreeSet::from([E::ControlFlow]),
            Pseudo::ReadFflags { .. } => BTreeSet::from([E::CsrState, E::GprArithmetic]),
            Pseudo::Nop => {
                return Err("NOP is not a permitted randomized slot effect".into());
            }
            _ => {
                return Err(format!(
                    "unclassified pseudo instruction `{instruction}` in a randomized slot"
                ));
            }
        });
    }

    let metadata = instruction
        .instruction_metadata()
        .ok_or_else(|| format!("slot instruction `{instruction}` has no catalog effects"))?;
    let mut families = BTreeSet::new();
    if metadata.has_control_flow() {
        families.insert(E::ControlFlow);
    }
    if metadata.touches_floating_point() {
        families.insert(E::FloatingPoint);
    }
    if metadata.touches_vector_registers() {
        families.insert(E::Vector);
    }
    if metadata.reads_csr() || metadata.writes_csr() {
        families.insert(E::CsrState);
    }
    if let Some(memory) = metadata.concurrency_semantics() {
        match memory.class {
            MemoryConcurrencyClass::PlainLoad
            | MemoryConcurrencyClass::AcquireLoad
            | MemoryConcurrencyClass::StackFrameLoad
            | MemoryConcurrencyClass::ShadowStackLoad => {
                families.insert(E::ScalarLoad);
            }
            MemoryConcurrencyClass::PlainStore
            | MemoryConcurrencyClass::ReleaseStore
            | MemoryConcurrencyClass::StackFrameStore
            | MemoryConcurrencyClass::ShadowStackStore => {
                families.insert(E::ScalarStore);
            }
            MemoryConcurrencyClass::AtomicRmw
            | MemoryConcurrencyClass::CompareAndSwap
            | MemoryConcurrencyClass::LoadReserved
            | MemoryConcurrencyClass::StoreConditional
            | MemoryConcurrencyClass::ShadowStackAtomic => {
                families.insert(E::Atomic);
            }
            MemoryConcurrencyClass::InstructionFetchFence => {
                families.insert(E::SystemCode);
            }
            MemoryConcurrencyClass::TranslationFence => {
                families.insert(E::PageTable);
            }
            MemoryConcurrencyClass::MemoryFence => {
                families.insert(E::MemoryOrdering);
            }
            other => {
                return Err(format!(
                    "slot instruction `{instruction}` has unsupported concurrency effect {other:?}"
                ));
            }
        }
    } else if !metadata.has_control_flow()
        && !metadata.touches_floating_point()
        && !metadata.touches_vector_registers()
        && !metadata.reads_csr()
        && !metadata.writes_csr()
        && instruction.memory_operands().is_empty()
        // AUIPC is a deterministic GPR producer once final layout is fixed.
        // Randomized sealed slots may contain it when a pseudo address load
        // is expanded to machine instructions, so classify the final
        // instruction instead of rejecting an otherwise closed slot.
        && (metadata.mnemonic() == "auipc"
            || integer_alu_shape(metadata.mnemonic(), request.xlen).is_some()
            || randomized_focused_integer_alu_shape(metadata.mnemonic(), request.xlen).is_some())
    {
        families.insert(E::GprArithmetic);
    }
    if families.is_empty() {
        return Err(format!(
            "slot instruction `{instruction}` has no admitted architectural effect family"
        ));
    }
    Ok(families)
}

fn sealed_write_matches_memory_role(
    scenario: FragmentScenario,
    role: &str,
    hart: u32,
    start: u64,
    end: u64,
    request: &FragmentProgramRequest,
) -> bool {
    if start >= end {
        return false;
    }
    let within = |base: u64, size: u64| {
        base.checked_add(size)
            .is_some_and(|limit| start >= base && end <= limit)
    };
    let role_upper = role.to_ascii_uppercase();
    let gpr_bytes = u64::from(request.xlen.bits() / 8);
    if role_upper == "OWN_REQUEST_OUTBOX(HART)" {
        let (base, size) = request.layout.shared_rw_region();
        let slot_start = base.checked_add(u64::from(hart) * 8);
        return slot_start.is_some_and(|slot_start| {
            size >= 32
                && start >= slot_start
                && end <= slot_start.saturating_add(8)
        });
    }
    if role_upper == "CORR_PUBLICATION_WORD_ONLY" {
        let (base, size) = request.layout.shared_rw_region();
        return size >= 8
            && end == start.saturating_add(4)
            && [Some(base), base.checked_add(4)]
                .into_iter()
                .flatten()
                .any(|candidate| start == candidate);
    }
    if role_upper == "OWN_BYTE_LANE(HART)" {
        let (base, size) = request.layout.shared_rw_region();
        return end == start.saturating_add(1)
            && start >= base
            && end <= base.saturating_add(gpr_bytes.min(size))
            && (start - base) % 2 == u64::from(hart);
    }
    if role_upper == "OWN_FALSE_SHARING_LANE(HART)" {
        let (base, size) = request.layout.shared_rw_region();
        let lane_stride = gpr_bytes.max(8);
        let lane_start = base.checked_add(u64::from(hart) * lane_stride);
        return lane_start.is_some_and(|lane_start| {
            size >= 2 * lane_stride
                && start == lane_start
                && end == lane_start.saturating_add(gpr_bytes)
        });
    }
    if role_upper == "STABLE_BYTE_IMAGE_PRESERVING_ONLY" {
        let (base, size) = request.layout.shared_rw_region();
        return within(base, gpr_bytes.min(size));
    }
    if role_upper == "GUARANTEED_CAS_OBJECT_ONLY" {
        let (base, size) = request.layout.shared_rw_region();
        let width = u64::from(request.capabilities.cas_width_bytes);
        return size >= width
            && start == base
            && end == base.saturating_add(width);
    }
    if role_upper == "CMO_BLOCK_IMAGE_PRESERVING_ONLY" {
        let (base, size) = request.layout.shared_rw_region();
        return request
            .execution_profile
            .cache_block_bytes
            .map(u64::from)
            .is_some_and(|block_bytes| {
                block_bytes > 0
                    && block_bytes <= size
                    && base % block_bytes == 0
                    && within(base, block_bytes)
            });
    }
    if role_upper == "B2_SHARED_TABLE_INIT_ONLY" {
        let (base, size) = request.layout.shared_rw_region();
        let table_bytes = u64::from(request.xlen.bits() / 8)
            .saturating_mul(super::emitter::B2_TABLE_INIT_PRODUCER_COUNT as u64);
        return hart == 0 && size >= table_bytes && within(base, table_bytes);
    }
    if matches!(
        role_upper.as_str(),
        "PRIVATE_RW(HART)"
            | "PRIVATE_SCRATCH(HART)"
            | "PRIVATE_INTERFERENCE_SCRATCH(HART)"
            | "PRIVATE_HANDOFF_SCRATCH(HART)"
            | "PRIVATE_CMO_SCRATCH(HART)"
            | "PRIVATE_FP_SCRATCH(HART)"
            | "PRIVATE_VECTOR_BUFFER(HART)"
            | "PRIVATE_VECTOR_SCRATCH(HART)"
            | "PRIVATE_SYSTEM_SCRATCH(HART)"
            | "PRIVATE_CODE_CONSTRUCTION_SCRATCH"
            | "TWO_PAGE_PRIVATE_OBJECTS(HART)"
    ) {
        let (base, size) = request.layout.private_region(hart);
        return within(base, size);
    }
    if role_upper == "EXECUTABLE_CODE_SLOT_ONLY" {
        return request
            .execution_profile
            .system
            .as_ref()
            .and_then(|system| system.code_slot.as_ref())
            .is_some_and(|slot| within(slot.byte_offset, u64::from(slot.size_bytes)));
    }
    if role_upper == "S18_PAGE_PAYLOAD_DATA_ONLY" {
        return request
            .execution_profile
            .system
            .as_ref()
            .and_then(|system| system.sv39.as_ref())
            .is_some_and(|vm| {
                [vm.old_page_offset, vm.new_page_offset]
                    .into_iter()
                    .any(|offset| start == offset && end == offset.saturating_add(8))
            });
    }
    if matches!(
        role_upper.as_str(),
        "PROFILE_BOUND_PAGE_TABLE_OBJECTS_ONLY" | "EXPECTED_FAULT_PAGE_TABLE_FIXTURE_ONLY"
    ) {
        return request
            .execution_profile
            .system
            .as_ref()
            .and_then(|system| system.sv39.as_ref())
            .is_some_and(|vm| {
                [Some(vm.leaf_pte_offset), vm.parent_pte_offset]
                    .into_iter()
                    .flatten()
                    .any(|offset| start == offset && end == offset.saturating_add(8))
            });
    }
    if role_upper == "SCENE_ALIAS_OBJECT_ONLY" {
        return request
            .execution_profile
            .system
            .as_ref()
            .and_then(|system| system.static_alias.as_ref())
            .is_some_and(|alias| {
                start == alias.byte_offset
                    && end == alias.byte_offset.saturating_add(u64::from(alias.width_bytes))
            });
    }
    // Unknown role labels do not silently grant a write range.
    let _ = scenario;
    false
}

fn sealed_read_matches_memory_role(
    scenario: FragmentScenario,
    role: &str,
    hart: u32,
    start: u64,
    end: u64,
    request: &FragmentProgramRequest,
) -> bool {
    if start >= end {
        return false;
    }
    let within = |base: u64, size: u64| {
        base.checked_add(size)
            .is_some_and(|limit| start >= base && end <= limit)
    };
    let role_upper = role.to_ascii_uppercase();
    let gpr_bytes = u64::from(request.xlen.bits() / 8);
    if role_upper == "B2_FROZEN_SHARED_IMAGE_READ_ONLY" {
        if scenario != S::B2 {
            return false;
        }
        let (base, size) = request.layout.shared_image_region();
        return within(base, size);
    }
    if role_upper == "B2_SHARED_TABLE_READ_ONLY" {
        let (base, size) = request.layout.shared_rw_region();
        let table_bytes = gpr_bytes
            .saturating_mul(super::emitter::B2_TABLE_INIT_PRODUCER_COUNT as u64);
        return size >= table_bytes && within(base, table_bytes);
    }
    if role_upper == "JOINED_BYTE_IMAGE_READ_ONLY" {
        let (base, size) = request.layout.shared_rw_region();
        let image_bytes = gpr_bytes.min(size);
        return image_bytes > 0 && within(base, image_bytes);
    }
    if role_upper == "PEER_FALSE_SHARING_LANE(HART)" {
        let (base, size) = request.layout.shared_rw_region();
        let lane_stride = gpr_bytes.max(8);
        let peer_lane = 1u32.saturating_sub(hart);
        let lane_start = base.checked_add(u64::from(peer_lane) * lane_stride);
        return lane_start.is_some_and(|lane_start| {
            size >= 2 * lane_stride
                && start == lane_start
                && end == lane_start.saturating_add(gpr_bytes)
        });
    }
    // All remaining read roles are ordinary owner-private or same-object
    // permissions whose address predicates are already centralized in the
    // write-role matcher. The role must still be listed in the independent
    // read-role set before this fallback can grant it.
    sealed_write_matches_memory_role(scenario, role, hart, start, end, request)
}

/// Compare a materialized handbook `(FragmentKind, shape)` registry with the
/// complete B0-B4/S01-S22 expected set. Repeated entries, missing scenarios,
/// and unexpected substitutions all fail closed. This public validator can
/// be called by generators, manifest readers, or report builders before they
/// consume a scene registry.
pub fn validate_handbook_scenario_shape_closure(
    actual: &[(FragmentKind, String)],
) -> Result<(), String> {
    let mut expected = BTreeSet::new();
    for scenario in FragmentScenario::ALL {
        let (kind, variant) = scenario.shape();
        if !expected.insert((kind, variant.to_string())) {
            return Err(format!(
                "canonical handbook scenario shapes duplicate {}:{variant}",
                kind.as_str()
            ));
        }
    }

    let mut counts = BTreeMap::<(FragmentKind, String), usize>::new();
    for (kind, variant) in actual {
        *counts.entry((*kind, variant.clone())).or_default() += 1;
    }
    let duplicates = counts
        .iter()
        .filter(|(_, count)| **count != 1)
        .map(|((kind, variant), count)| format!("{}:{variant} ({} entries)", kind.as_str(), count))
        .collect::<Vec<_>>();
    let actual_set = counts.keys().cloned().collect::<BTreeSet<_>>();
    let missing = expected
        .difference(&actual_set)
        .map(|(kind, variant)| format!("{}:{variant}", kind.as_str()))
        .collect::<Vec<_>>();
    let unexpected = actual_set
        .difference(&expected)
        .map(|(kind, variant)| format!("{}:{variant}", kind.as_str()))
        .collect::<Vec<_>>();
    if !duplicates.is_empty() || !missing.is_empty() || !unexpected.is_empty() {
        return Err(format!(
            "handbook scene registry is not the complete 27-entry B0-B4/S01-S22 set; duplicate [{}], missing [{}], unexpected [{}]",
            duplicates.join(", "),
            missing.join(", "),
            unexpected.join(", ")
        ));
    }
    Ok(())
}

/// Check completeness against the canonical public scenario enumeration and
/// bind the slot-policy registry's actual shapes to that same 27-entry set.
/// This runs during report construction, making policy drift a hard error.
pub(super) fn validate_registry() -> Result<(), String> {
    if RULES.len() != FragmentScenario::ALL.len() {
        return Err(format!(
            "scenario slot policy registry has {} rows for {} handbook scenarios",
            RULES.len(),
            FragmentScenario::ALL.len()
        ));
    }
    let mut scenarios = BTreeSet::new();
    let registered_shapes = RULES
        .iter()
        .map(|rule| (rule.kind, rule.variant.to_string()))
        .collect::<Vec<_>>();
    validate_handbook_scenario_shape_closure(&registered_shapes)?;
    for rule in RULES {
        if !scenarios.insert(rule.scenario) {
            return Err(format!(
                "scenario slot policy registry duplicates {}",
                rule.scenario
            ));
        }
        if rule.scenario.shape() != (rule.kind, rule.variant) {
            return Err(format!(
                "scenario slot policy registry shape drift for {}",
                rule.scenario
            ));
        }
        if rule.slots.is_empty() || rule.protected_core_boundaries.is_empty() {
            return Err(format!(
                "scenario slot policy registry has no strategy or protected core for {}",
                rule.scenario
            ));
        }
        let mut categories = BTreeSet::new();
        if rule
            .slots
            .iter()
            .any(|slot| !categories.insert(slot.category))
        {
            return Err(format!(
                "scenario slot policy registry duplicates a slot category for {}",
                rule.scenario
            ));
        }
        let mut contract_ids = BTreeSet::new();
        for slot in rule.slots {
            let contract = slot_contract(rule, slot);
            if contract.slot_id.is_empty() || !contract_ids.insert(contract.slot_id.clone()) {
                return Err(format!(
                    "scenario slot policy has an empty or duplicate contract ID for {}",
                    rule.scenario
                ));
            }
            if contract.protected_dependencies.is_empty()
                || contract.protected_relationships.len() != 1
                || contract.trap_policy.is_none()
                || contract.termination_budget.is_none()
            {
                return Err(format!(
                    "scenario slot contract is missing dependency, trap, or termination metadata for {}::{}",
                    rule.scenario,
                    slot_category_name(slot.category)
                ));
            }
            if matches!(
                rule.scenario,
                S::B2
                    | S::B3
                    | S::B4
                    | S::S01
                    | S::S02
                    | S::S03
                    | S::S04
                    | S::S05
                    | S::S06
                    | S::S07
                    | S::S08
                    | S::S09
                    | S::S10
                    | S::S11
                    | S::S12
                    | S::S13
                    | S::S14
                    | S::S15
                    | S::S16
                    | S::S17
                    | S::S18
                    | S::S19
                    | S::S20
            ) && contract.protected_reads_from.is_empty()
            {
                return Err(format!(
                    "scene requires a protected read-owner contract for {}::{}",
                    rule.scenario,
                    slot_category_name(slot.category)
                ));
            }
            if slot.category == C::EdgeRewrite
                && matches!(
                    rule.scenario,
                    S::S02 | S::S09 | S::S10 | S::S11 | S::S12 | S::S13 | S::S14
                )
                && !contract.forbid_extra_ordering
            {
                return Err(format!(
                    "proof-core rewrite slot omits its no-extra-ordering contract for {}",
                    rule.scenario
                ));
            }
            if slot.locked
                && (!contract.allowed_effect_families.is_empty()
                    || !contract.allowed_register_write_roles.is_empty()
                    || !contract.writable_memory_roles.is_empty()
                    || !contract.readable_memory_roles.is_empty()
                    || !contract.core_locked)
            {
                return Err(format!(
                    "locked scenario slot exposes randomized effects or resources for {}::{}",
                    rule.scenario,
                    slot_category_name(slot.category)
                ));
            }
            if (slot.category == C::NoRandom) != contract.no_random_window {
                return Err(format!(
                    "NO_RANDOM window metadata disagrees with its category for {}::{}",
                    rule.scenario,
                    slot_category_name(slot.category)
                ));
            }
        }
    }
    for scenario in FragmentScenario::ALL {
        if !scenarios.contains(&scenario) {
            return Err(format!(
                "scenario slot policy registry omits {scenario}"
            ));
        }
    }
    Ok(())
}

pub(super) fn build_coverage(
    shapes: &[FragmentShapeCoverage],
    randomization: FragmentRandomization,
    record: Option<&FragmentPlanRecord>,
) -> Result<Vec<FragmentScenarioSlotPolicyCoverage>, String> {
    validate_registry()?;
    let randomization_requested = randomization == FragmentRandomization::On;
    let mut evidence_by_scenario = BTreeMap::new();
    let mut spans_by_scenario = BTreeMap::<
        FragmentScenario,
        Vec<FragmentScenarioEmitterSpanCoverage>,
    >::new();
    if let Some(record) = record {
        for fragment in &record.fragments {
            let Some(rule) = rule_for_fragment(fragment.kind, &fragment.variant) else {
                continue;
            };
            validate_recorded_random_slot_owners(fragment, rule)?;
            let evidence = emitted_slot_evidence(fragment);
            let counts = evidence_by_scenario
                .entry(rule.scenario)
                .or_insert_with(BTreeMap::<FragmentRandomSlotCategory, usize>::new);
            for (category, count) in evidence {
                *counts.entry(category).or_default() += count;
            }
            spans_by_scenario
                .entry(rule.scenario)
                .or_default()
                .extend(verified_emitter_span_evidence(fragment)?);
        }
    }

    let mut report = Vec::with_capacity(RULES.len());
    for rule in RULES {
        let shape = shapes
            .iter()
            .find(|shape| shape.scenario == Some(rule.scenario));
        let supported_by_request = shape.is_some_and(|shape| shape.supported);
        let enabled_for_sampling = shape.is_some_and(|shape| shape.enabled_for_sampling);
        let evidence = evidence_by_scenario.get(&rule.scenario);
        let slots = rule
            .slots
            .iter()
            .map(|slot| {
                let emitted_span_instruction_count = evidence
                    .and_then(|counts| counts.get(&slot.category))
                    .copied()
                    .unwrap_or_default();
                let status = if slot.locked {
                    FragmentRandomSlotStatus::Locked
                } else if supported_by_request
                    && randomization_requested
                    && emitted_span_instruction_count > 0
                {
                    FragmentRandomSlotStatus::Open
                } else {
                    FragmentRandomSlotStatus::CapabilityGated
                };
                let status_reason = match status {
                    FragmentRandomSlotStatus::Open => {
        "randomized instructions are present in the persisted source span and passed the generation-time sealed slot-effect/frame/range contract; runtime exercise remains unobserved".to_string()
                    }
                    FragmentRandomSlotStatus::CapabilityGated => {
                        if !supported_by_request {
                            if rule.scenario == S::S19 {
                                "positive-budget randomized S19 is unavailable because no common provider-observed mepc/mcause/mtval baseline proves trap-CSR restoration before DONE; fixed off/zero-budget generation remains available".to_string()
                            } else {
                                "scene is unavailable under this request's profile or resource contract".to_string()
                            }
                        } else if !randomization_requested {
                            "randomization is off; the canonical sealed validator rejects randomized BODY sites and the fixed scene stream/protocol is preserved".to_string()
                        } else {
                            "no randomized span was materialized; this may reflect zero slot budget or absent emitter evidence, while the fixed scene/protocol remains intact".to_string()
                        }
                    }
                    FragmentRandomSlotStatus::Locked => {
                        locked_slot_status_reason(rule, slot.category)
                    }
                };
                FragmentScenarioRandomSlotCoverage {
                    category: slot.category,
                    status,
                    contract: slot_contract(rule, slot),
                    enforcement_status: if emitted_span_instruction_count > 0 && !slot.locked {
                        FragmentScenarioSlotEnforcementStatus::SealedGenerationContractEnforced
                    } else {
                        FragmentScenarioSlotEnforcementStatus::AnnotationOnlyNotAttested
                    },
                    runtime_enforcement_evidence: None,
                    emitted_span_instruction_count,
                    runtime_exercised: None,
                    status_reason,
                }
            })
            .collect();
        report.push(FragmentScenarioSlotPolicyCoverage {
            scenario: rule.scenario,
            kind: rule.kind,
            variant: rule.variant.to_string(),
            supported_by_request,
            enabled_for_sampling,
            randomization_requested,
            randomization_off_zero_budget_semantics: "randomization=off uses the existing fixed scene generation path; randomization=on with a slot budget of zero emits no random instructions. The canonical sealed validator rejects randomized BODY sites for off/zero-budget requests, while both modes retain the fixed INIT/READY/BODY protocol/RESTORE/DONE structure and protected core.".into(),
            contract_metadata_scope: "the canonical sealed-fragment validator checks each materialized randomized site against one open slot's effect-family, register-write, byte-read-range, and byte-write-range contract; logical import/export and protected-relation facts remain descriptive here, and this report carries no runtime retirement evidence".into(),
            protected_core_boundaries: rule
                .protected_core_boundaries
                .iter()
                .map(|boundary| (*boundary).to_string())
                .collect(),
            slots,
            emitted_spans: spans_by_scenario
                .remove(&rule.scenario)
                .unwrap_or_default(),
        });
    }
    Ok(report)
}

/// Recheck random-site ownership when coverage is rebuilt from a persisted
/// plan. Generation validates the in-memory `PairFragment`, but this report
/// can also be produced from an offline manifest. Without this check an
/// unknown or stale span ID would simply disappear from the per-slot totals,
/// making an unowned randomized instruction look like zero coverage.
///
/// Older Scene schemas did not persist the per-scene permission table and
/// remain readable as unknown evidence. Current schemas must bind every
/// `RandomBody` ordinal in a handbook scene to exactly one most-specific,
/// open registered slot.
fn validate_recorded_random_slot_owners(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    rule: &ScenarioRule,
) -> Result<(), String> {
    let Some(scene_json) = fragment.scene_ir_json.as_deref() else {
        return Ok(());
    };
    let scene: serde_json::Value = serde_json::from_str(scene_json).map_err(|error| {
        format!(
            "fragment {} has malformed Scene/Slot JSON while checking random-slot ownership: {error}",
            fragment.instance_id
        )
    })?;
    let schema_version = scene
        .get("scene_ir_schema_version")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(1);
    if schema_version < 35 {
        return Ok(());
    }
    let randomization_requested = scene
        .get("slot_support")
        .and_then(|support| support.get("randomization_requested"))
        .and_then(serde_json::Value::as_bool)
        .ok_or_else(|| {
            format!(
                "fragment {} current Scene schema has no randomization budget gate",
                fragment.instance_id
            )
        })?;
    let raw_spans = scene
        .get("emitter_spans")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| {
            format!(
                "fragment {} current Scene schema has no emitter span table",
                fragment.instance_id
            )
        })?;

    // The V34 address-producer category is intentionally narrower than the
    // general S12 producer permission. Rebuild that authorization from the
    // persisted descriptor as well as the span ID, so an offline coverage
    // report cannot treat a renamed/stale span as a V34 grant. The canonical
    // scene replay checks the instruction chain; this owner check binds its
    // presence to the descriptor version and a budget that can hold at least
    // one value producer plus the terminal zero fold.
    let is_s12_ppo13 = fragment.kind == FragmentKind::OrderedShared
        && fragment.variant == "ppo13";
    let v34_slot_id = S12_PPO13_PRODUCER_V34_SPAN_ID;
    let v34_spans = raw_spans
        .iter()
        .filter(|span| span.get("slot_id").and_then(serde_json::Value::as_str) == Some(v34_slot_id))
        .collect::<Vec<_>>();
    let descriptor = if !v34_spans.is_empty() || (is_s12_ppo13 && schema_version >= 42) {
        Some(
            serde_json::from_str::<serde_json::Value>(&fragment.descriptor_json).map_err(
                |error| {
                    format!(
                        "fragment {} has malformed descriptor JSON while checking its V34 S12 slot: {error}",
                        fragment.instance_id
                    )
                },
            )?,
        )
    } else {
        None
    };
    let rng_scheme = descriptor
        .as_ref()
        .and_then(|descriptor| descriptor.get("rng_scheme"))
        .cloned()
        .and_then(|value| serde_json::from_value::<FragmentRngScheme>(value).ok());
    let v34_behavior = rng_scheme.is_some_and(FragmentRngScheme::uses_isolated_v34_behavior);
    let v34_contract_required = !v34_spans.is_empty()
        || (is_s12_ppo13 && schema_version == 42)
        || (is_s12_ppo13 && v34_behavior);
    if v34_contract_required {
        let descriptor = descriptor.as_ref().ok_or_else(|| {
            format!(
                "fragment {} has a V34 S12 span without a descriptor",
                fragment.instance_id
            )
        })?;
        let descriptor_body_length = descriptor
            .get("body_length")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok());
        if !is_s12_ppo13
            || schema_version < 42
            || !v34_behavior
            || descriptor_body_length.is_none_or(|budget| {
                budget < 2 || budget != fragment.body_length
            })
        {
            return Err(format!(
                "fragment {} has a V34 S12 producer span without a matching isolated_v34 descriptor and positive producer/fold budget",
                fragment.instance_id
            ));
        }
        if v34_spans.len() != 1 {
            return Err(format!(
                "fragment {} must persist exactly one V34 S12 producer span, found {}",
                fragment.instance_id,
                v34_spans.len()
            ));
        }
        let span = v34_spans[0];
        let hart = span.get("hart_id").and_then(serde_json::Value::as_u64);
        let first = span
            .get("first_ordinal")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok());
        let end = span
            .get("end_ordinal")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok());
        let (Some(first), Some(end)) = (first, end) else {
            return Err(format!(
                "fragment {} V34 S12 producer span has invalid ordinals",
                fragment.instance_id
            ));
        };
        let Some(seal) = fragment.seals.first() else {
            return Err(format!(
                "fragment {} V34 S12 producer span has no H0 seal",
                fragment.instance_id
            ));
        };
        let Some(roles) = fragment.instruction_roles.first() else {
            return Err(format!(
                "fragment {} V34 S12 producer span has no H0 role stream",
                fragment.instance_id
            ));
        };
        let span_length = end.checked_sub(first);
        if hart != Some(0)
            || span_length.is_none_or(|length| {
                !(2..=4).contains(&length)
                    || descriptor_body_length.is_none_or(|budget| length > budget)
            })
            || first < seal.body_start
            || end > seal.body_end
            || end > roles.len()
            || (first..end).any(|ordinal| {
                roles.get(ordinal)
                    != Some(&riscv_instruction_types::FragmentInstructionRole::RandomBody)
            })
        {
            return Err(format!(
                "fragment {} V34 S12 producer span is not a bounded H0 RandomBody producer/fold range",
                fragment.instance_id
            ));
        }
    }

    // S18's two INIT payload producers are RequiredStep by design, so they do
    // not pass through the RandomBody owner loop below. Preserve the same
    // explicit positive-budget Scene gate for these narrowly certified spans.
    if rule.scenario == S::S18
        && raw_spans.iter().any(|span| {
            matches!(
                span.get("slot_id").and_then(serde_json::Value::as_str),
                Some(S18_PAGE_PAYLOAD_OLD_SPAN_ID | S18_PAGE_PAYLOAD_NEW_SPAN_ID)
            ) && span
                .get("first_ordinal")
                .and_then(serde_json::Value::as_u64)
                .zip(span.get("end_ordinal").and_then(serde_json::Value::as_u64))
                .is_some_and(|(first, end)| first < end)
        })
    {
        if !randomization_requested || fragment.body_length == 0 {
            return Err(format!(
                "S18 instance {} persisted randomized page payloads despite an off/zero-budget Scene contract",
                fragment.instance_id
            ));
        }
        validate_persisted_scene_slot_permission(
            &scene,
            rule,
            C::Producer,
            fragment.instance_id,
        )?;
    }

    // S17 code bytes retire from an installed artifact rather than the sealed
    // source ordinal stream. Tie a real randomized artifact back to the same
    // Scene budget and SystemCapsule permission instead of treating it as an
    // unowned exception to the materialized slot table.
    if rule.scenario == S::S17
        && fragment.system.as_ref().is_some_and(|system| {
            system.code_versions.iter().any(|version| {
                version.mode == FragmentCodeVersionMode::Random
                    && version.random_alu_instruction_count > 0
            })
        })
    {
        if !randomization_requested || fragment.body_length == 0 {
            return Err(format!(
                "S17 instance {} persisted randomized code despite an off/zero-budget Scene contract",
                fragment.instance_id
            ));
        }
        validate_persisted_scene_slot_permission(
            &scene,
            rule,
            C::SystemTest,
            fragment.instance_id,
        )?;
    }

    for (hart, roles) in fragment.instruction_roles.iter().enumerate().take(2) {
        let Some(seal) = fragment.seals.get(hart) else {
            return Err(format!(
                "{} instance {} has no seal for hart {hart} while checking slot ownership",
                rule.scenario, fragment.instance_id
            ));
        };
        for (ordinal, role) in roles.iter().enumerate() {
            if *role != riscv_instruction_types::FragmentInstructionRole::RandomBody {
                continue;
            }
            if !randomization_requested || fragment.body_length == 0 {
                return Err(format!(
                    "{} instance {} persisted RandomBody site h{hart}:o{ordinal} despite an off/zero-budget Scene contract",
                    rule.scenario, fragment.instance_id
                ));
            }
            if ordinal < seal.body_start || ordinal >= seal.body_end {
                return Err(format!(
                    "{} instance {} randomized site h{hart}:o{ordinal} is outside BODY in its persisted plan",
                    rule.scenario, fragment.instance_id
                ));
            }

            let mut candidates = raw_spans
                .iter()
                .filter_map(|span| {
                    let span_hart = span.get("hart_id")?.as_u64()?;
                    let first = span
                        .get("first_ordinal")?
                        .as_u64()
                        .and_then(|value| usize::try_from(value).ok())?;
                    let end = span
                        .get("end_ordinal")?
                        .as_u64()
                        .and_then(|value| usize::try_from(value).ok())?;
                    let slot_id = span.get("slot_id")?.as_str()?;
                    if span_hart != hart as u64 || first > ordinal || ordinal >= end {
                        return None;
                    }
                    slot_category_for_emitter_span(rule, slot_id)
                        .map(|category| (end - first, first, end, slot_id, category))
                })
                .collect::<Vec<_>>();

            // The two B0 local-CFG shapes certify their inline dataflow
            // ordinals in the dedicated CFG contract rather than emitting a
            // separate span for each branch/loop block.
            if candidates.is_empty()
                && rule.scenario == S::B0
                && matches!(rule.variant, "forward-diamond" | "bounded-loop")
            {
                candidates.push((0, ordinal, ordinal + 1, "inline-certified-dataflow", C::Dataflow));
            }
            if candidates.is_empty() {
                return Err(format!(
                    "{} instance {} randomized site h{hart}:o{ordinal} has no registered emitter-slot owner",
                    rule.scenario, fragment.instance_id
                ));
            }
            let narrowest = candidates
                .iter()
                .map(|(length, ..)| *length)
                .min()
                .unwrap_or_default();
            let narrowest_categories = candidates
                .iter()
                .filter(|(length, ..)| *length == narrowest)
                .map(|(_, _, _, _, category)| *category)
                .collect::<BTreeSet<_>>();
            if narrowest_categories.len() != 1 {
                return Err(format!(
                    "{} instance {} randomized site h{hart}:o{ordinal} has ambiguous persisted slot owners {:?}",
                    rule.scenario, fragment.instance_id, narrowest_categories
                ));
            }
            let category = *narrowest_categories.iter().next().unwrap();
            let matching_owners = candidates
                .iter()
                .filter(|(length, ..)| *length == narrowest)
                .filter(|(_, _, _, _, found)| *found == category)
                .count();
            if matching_owners != 1 {
                return Err(format!(
                    "{} instance {} randomized site h{hart}:o{ordinal} has {matching_owners} equally specific persisted `{}` owners",
                    rule.scenario,
                    fragment.instance_id,
                    slot_category_name(category)
                ));
            }
            let slot = rule.slots.iter().find(|slot| slot.category == category);
            if slot.is_none_or(|slot| slot.locked) {
                return Err(format!(
                    "{} instance {} randomized site h{hart}:o{ordinal} is owned by missing or locked slot `{}`",
                    rule.scenario,
                    fragment.instance_id,
                    slot_category_name(category)
                ));
            }
            validate_persisted_scene_slot_permission(
                &scene,
                rule,
                category,
                fragment.instance_id,
            )?;
        }
    }
    Ok(())
}

/// Rebind a persisted RandomBody owner to the exact positive-budget grant in
/// the materialized Scene random-slot node. The builder-side static rule and
/// the serialized Scene table are separate sources; accepting either one
/// alone could let a stale or edited manifest report an owner the Scene never
/// permitted.
fn validate_persisted_scene_slot_permission(
    scene: &serde_json::Value,
    rule: &ScenarioRule,
    category: FragmentRandomSlotCategory,
    instance_id: u64,
) -> Result<(), String> {
    let (kind, suffix) = match category {
        C::Dataflow => ("Dataflow", "dataflow"),
        C::PrivateRw => ("MemoryAccess", "memory-access"),
        C::Producer => ("Producer", "producer"),
        C::Ppo13AddressProducer => ("Ppo13AddressProducer", "ppo13-address-producer"),
        C::Consumer => ("Consumer", "consumer"),
        C::Interference => ("Interference", "interference"),
        C::SystemTest => ("SystemCapsule", "system-capsule"),
        C::NoRandom => ("NoRandom", "no-random"),
        C::EdgeRewrite => ("EdgeRewrite", "edge-rewrite"),
    };
    let expected_id = format!("scene.{}.{}", rule.variant, suffix);
    let random_nodes = scene
        .get("materialized_nodes")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|node| {
            node.get("kind").and_then(serde_json::Value::as_str)
                == Some("RandomInstructionSlot")
        })
        .collect::<Vec<_>>();
    if random_nodes.len() != 1 {
        return Err(format!(
            "{} instance {} Scene has {} materialized random-slot nodes while binding `{}`",
            rule.scenario,
            instance_id,
            random_nodes.len(),
            expected_id
        ));
    }
    let permissions = random_nodes[0]
        .get("slot_policy")
        .and_then(|policy| policy.get("scenario_permissions"))
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| {
            format!(
                "{} instance {} Scene random-slot node has no scenario permission table",
                rule.scenario, instance_id
            )
        })?;
    let matching = permissions
        .iter()
        .filter(|permission| {
            permission.get("kind").and_then(serde_json::Value::as_str) == Some(kind)
        })
        .collect::<Vec<_>>();
    if matching.len() != 1 {
        return Err(format!(
            "{} instance {} Scene has {} `{kind}` permissions while binding `{expected_id}`",
            rule.scenario,
            instance_id,
            matching.len()
        ));
    }
    let permission = matching[0];
    let has_nonempty_array = |field: &str| {
        permission
            .get(field)
            .and_then(serde_json::Value::as_array)
            .is_some_and(|items| !items.is_empty())
    };
    if permission.get("slot_id").and_then(serde_json::Value::as_str)
        != Some(expected_id.as_str())
        || permission.get("gate").and_then(serde_json::Value::as_str)
            != Some("PositiveBudgetAndCapability")
        || permission
            .get("required_normal_completion")
            .and_then(serde_json::Value::as_bool)
            != Some(true)
        || !has_nonempty_array("imports")
        || !has_nonempty_array("exports")
        || !has_nonempty_array("allowed_effect_families")
    {
        return Err(format!(
            "{} instance {} RandomBody owner `{}` is not backed by its complete positive-budget Scene permission",
            rule.scenario,
            instance_id,
            expected_id
        ));
    }
    Ok(())
}

fn locked_slot_status_reason(
    rule: &ScenarioRule,
    category: FragmentRandomSlotCategory,
) -> String {
    let reason = match (rule.scenario, category) {
        (S::B3, C::PrivateRw) => {
            "the runtime-initialized shared-image update is fixed core; no independent private-RW randomized span is emitted"
        }
        (S::S12, C::Producer) => {
            "the PPO13 X-load-to-Probe address producer is part of the certified dependency window"
        }
        (S::S14, C::Producer) => {
            "the successful poll, control-dependent AMO, and readback producer chain is fixed proof core"
        }
        (S::S15, C::PrivateRw) => {
            "the reservation object and LR/SC retry window are protected; auxiliary randomized work is GPR-only"
        }
        (S::S16, C::PrivateRw) => {
            "the successful-CAS invariant object has no independent private-RW randomized span"
        }
        (S::S19, _) => {
            "all randomized S19 slots are locked because no common provider-observed mepc/mcause/mtval baseline proves trap-CSR restoration before DONE; the original off/zero-budget fixed stream remains available"
        }
        (S::S22, C::PrivateRw) => {
            "the named private-vector span is a fixed complete-register round trip with no randomized BODY site"
        }
        (_, C::NoRandom) => {
            "the READY/DONE protocol, protected polling, and fixed restore window never admit random instructions"
        }
        (S::S02 | S::S09 | S::S10 | S::S11 | S::S12 | S::S13 | S::S14, C::EdgeRewrite) => {
            "the scenario's proof-critical dependency/read-from core is locked pending a separately certified rewrite"
        }
        _ => "the scenario's protocol or proof-critical core is builder-owned and not a general random slot",
    };
    reason.to_string()
}

type SlotEvidence = BTreeMap<FragmentRandomSlotCategory, usize>;

fn add_random_site(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    sites: &mut BTreeMap<FragmentRandomSlotCategory, BTreeSet<(u32, usize)>>,
    category: FragmentRandomSlotCategory,
    hart: u32,
    ordinal: usize,
) {
    if fragment
        .instruction_roles
        .get(hart as usize)
        .and_then(|roles| roles.get(ordinal))
        .is_some_and(|role| *role == riscv_instruction_types::FragmentInstructionRole::RandomBody)
    {
        sites.entry(category).or_default().insert((hart, ordinal));
    }
}

fn add_random_range(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    sites: &mut BTreeMap<FragmentRandomSlotCategory, BTreeSet<(u32, usize)>>,
    category: FragmentRandomSlotCategory,
    hart: u32,
    first: usize,
    end: usize,
) {
    for ordinal in first..end {
        add_random_site(fragment, sites, category, hart, ordinal);
    }
}

fn emitted_slot_evidence(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
) -> SlotEvidence {
    use FragmentRandomSlotCategory as Category;

    let Some(source_sites) = emitted_slot_source_sites(fragment) else {
        return SlotEvidence::new();
    };
    let mut result = source_sites
        .into_iter()
        .map(|(category, sites)| (category, sites.len()))
        .collect::<SlotEvidence>();
    if let Some(system) = fragment.system.as_ref() {
        let randomized_system_instructions: usize = system
            .code_versions
            .iter()
            .filter(|version| {
                version.mode == FragmentCodeVersionMode::Random
                    && version.random_alu_instruction_count > 0
                        && !version.calls.is_empty()
            })
            .map(|version| {
                version
                    .random_alu_instruction_count
                    .saturating_mul(version.calls.len())
            })
            .sum();
        if randomized_system_instructions > 0 {
            *result.entry(Category::SystemTest).or_default() += randomized_system_instructions;
        }
    }
    result
}

fn verified_emitter_span_evidence(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
) -> Result<Vec<FragmentScenarioEmitterSpanCoverage>, String> {
    let Some(scene_json) = fragment.scene_ir_json.as_deref() else {
        return Ok(Vec::new());
    };
    let scene = serde_json::from_str::<serde_json::Value>(scene_json).map_err(|error| {
        format!(
            "fragment {} has malformed Scene/Slot JSON while reporting emitter spans: {error}",
            fragment.instance_id
        )
    })?;
    let Some(raw_spans) = scene.get("emitter_spans") else {
        return Ok(Vec::new());
    };
    let Some(raw_spans) = raw_spans.as_array() else {
        return Err(format!(
            "fragment {} Scene/Slot emitter_spans is not an array",
            fragment.instance_id
        ));
    };

    let mut spans = Vec::with_capacity(raw_spans.len());
    for raw in raw_spans {
        let number = |name: &str| {
            raw.get(name)
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| usize::try_from(value).ok())
        };
        let (Some(slot_id), Some(hart_id), Some(first), Some(end), Some(traceable_count)) = (
            raw.get("slot_id").and_then(serde_json::Value::as_str),
            raw.get("hart_id").and_then(serde_json::Value::as_u64),
            number("first_ordinal"),
            number("end_ordinal"),
            number("traceable_instruction_count"),
        ) else {
            return Err(format!(
                "fragment {} Scene/Slot emitter span is missing a stable identity or ordinal field",
                fragment.instance_id
            ));
        };
        let hart = usize::try_from(hart_id).ok().filter(|hart| *hart < 2);
        let Some(hart) = hart else {
            return Err(format!(
                "fragment {} Scene/Slot emitter span `{slot_id}` has invalid hart {hart_id}",
                fragment.instance_id
            ));
        };
        let Some(seal) = fragment.seals.get(hart) else {
            return Err(format!(
                "fragment {} Scene/Slot emitter span `{slot_id}` has no corresponding hart seal",
                fragment.instance_id
            ));
        };
        let Some(roles) = fragment.instruction_roles.get(hart) else {
            return Err(format!(
                "fragment {} Scene/Slot emitter span `{slot_id}` has no corresponding role stream",
                fragment.instance_id
            ));
        };
        if slot_id.trim().is_empty()
            || first > end
            || end > seal.end
            || end > roles.len()
            || traceable_count != end - first
        {
            return Err(format!(
                "fragment {} Scene/Slot emitter span `{slot_id}` has an invalid sealed range [{first}, {end})",
                fragment.instance_id
            ));
        }
        let count_role = |role| {
            (first..end)
                .filter(|ordinal| roles[*ordinal] == role)
                .count()
        };
        let body_count = (first..end)
            .filter(|ordinal| *ordinal >= seal.body_start && *ordinal < seal.body_end)
            .count();
        let expected_counts = [
            ("body_instruction_count", body_count),
            (
                "random_body_instruction_count",
                count_role(riscv_instruction_types::FragmentInstructionRole::RandomBody),
            ),
            (
                "required_step_instruction_count",
                count_role(riscv_instruction_types::FragmentInstructionRole::RequiredStep),
            ),
            (
                "poll_instruction_count",
                count_role(riscv_instruction_types::FragmentInstructionRole::Poll),
            ),
            (
                "expected_trap_instruction_count",
                count_role(riscv_instruction_types::FragmentInstructionRole::ExpectedTrap),
            ),
            (
                "retry_instruction_count",
                count_role(riscv_instruction_types::FragmentInstructionRole::Retry),
            ),
        ];
        if expected_counts
            .iter()
            .any(|(field, expected)| number(field) != Some(*expected))
        {
            return Err(format!(
                "fragment {} Scene/Slot emitter span `{slot_id}` role counts disagree with the sealed role stream",
                fragment.instance_id
            ));
        }
        spans.push(FragmentScenarioEmitterSpanCoverage {
            instance_id: fragment.instance_id,
            slot_id: slot_id.to_string(),
            hart_id: hart_id as u32,
            first_ordinal: first,
            end_ordinal: end,
            traceable_instruction_count: traceable_count,
            body_instruction_count: body_count,
            random_body_instruction_count: count_role(
                riscv_instruction_types::FragmentInstructionRole::RandomBody,
            ),
            required_step_instruction_count: count_role(
                riscv_instruction_types::FragmentInstructionRole::RequiredStep,
            ),
            poll_instruction_count: count_role(
                riscv_instruction_types::FragmentInstructionRole::Poll,
            ),
            expected_trap_instruction_count: count_role(
                riscv_instruction_types::FragmentInstructionRole::ExpectedTrap,
            ),
            retry_instruction_count: count_role(
                riscv_instruction_types::FragmentInstructionRole::Retry,
            ),
        });
    }
    Ok(spans)
}

/// Recover source-ordinal evidence for every materialized randomized slot.
/// `None` means the Scene metadata is absent or malformed. Dynamically
/// installed code versions remain outside this map because they do not have
/// ordinary source ordinals; named SystemTest capsule spans do have source
/// ordinals and are joined to retirement traces like the other slot sites.
pub fn emitted_slot_source_sites(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
) -> Option<BTreeMap<FragmentRandomSlotCategory, Vec<(u32, usize)>>> {
    use FragmentRandomSlotCategory as Category;

    let mut sites = BTreeMap::<Category, BTreeSet<(u32, usize)>>::new();
    let scene_json = fragment.scene_ir_json.as_deref()?;
    let scene = serde_json::from_str::<serde_json::Value>(scene_json).ok()?;
    if !scene.is_object() {
        return None;
    }

    // The randomized ALU work in system capsules is emitted into ordinary
    // source streams. Bind only stable, capsule-specific spans for the three
    // registered system scenarios. Dynamic code-version instructions and the
    // S18 INIT page-payload spans are intentionally excluded: the former have
    // no source ordinal, while the latter are RequiredStep rather than BODY.
    let system_span_matches = |slot_id: &str| match (fragment.kind, fragment.variant.as_str()) {
        (FragmentKind::OrderedShared, "code-version-publish") => {
            slot_id == "scene.system-test.alu-prelude"
        }
        (FragmentKind::OrderedShared, "leaf-pte-publish") => {
            slot_id == "scene.system-test.alu-prelude"
                || matches!(
                    slot_id,
                    "scene.system-test.s18.old-page-postload-consumer"
                        | "scene.system-test.s18.new-page-postload-consumer"
                        | "scene.system-test.s18.restored-page-postload-consumer"
                )
        }
        (FragmentKind::OrderedShared, "expected-page-fault") => {
            slot_id == "scene.system-test.alu-prelude"
                || slot_id == "scene.expected-page-fault.post-recovery-consumer"
                || slot_id == "scene.system-test.s19.restored-page-postload-consumer"
        }
        _ => false,
    };
    let mut duplicate_system_sites = Vec::new();
    if system_span_matches("scene.system-test.alu-prelude") {
        // Missing named spans must not be guessed from nearby instruction
        // ordinals. The exhaustive runtime binding check will then leave any
        // RandomBody source sites unaccounted for.
        if let Some(raw_spans) = scene.get("emitter_spans").and_then(serde_json::Value::as_array) {
            for span in raw_spans {
                let Some(slot_id) = span.get("slot_id").and_then(serde_json::Value::as_str) else {
                    continue;
                };
                if !system_span_matches(slot_id) {
                    continue;
                }
                let (Some(hart), Some(first), Some(end)) = (
                    span.get("hart_id").and_then(serde_json::Value::as_u64),
                    span.get("first_ordinal")
                        .and_then(serde_json::Value::as_u64)
                        .and_then(|value| usize::try_from(value).ok()),
                    span.get("end_ordinal")
                        .and_then(serde_json::Value::as_u64)
                        .and_then(|value| usize::try_from(value).ok()),
                ) else {
                    return None;
                };
                let hart = u32::try_from(hart).ok()?;
                let roles = fragment.instruction_roles.get(hart as usize)?;
                if first > end || end > roles.len() {
                    return None;
                }
                for ordinal in first..end {
                    if roles.get(ordinal)
                        != Some(&riscv_instruction_types::FragmentInstructionRole::RandomBody)
                    {
                        continue;
                    }
                    let site = (hart, ordinal);
                    if !sites.entry(Category::SystemTest).or_default().insert(site) {
                        duplicate_system_sites.push(site);
                    }
                }
            }
        }
    }

    // Only count a persisted ordinal if the sealed instruction role says it
    // was generated as randomized BODY work. Fixed scenario code inside a
    // broad span therefore cannot open a random slot.
    if let Some(nodes) = scene.get("materialized_nodes").and_then(serde_json::Value::as_array) {
        for node in nodes {
            if node.get("kind").and_then(serde_json::Value::as_str)
                != Some("IntegerDataflowSlot")
            {
                continue;
            }
            if let Some(emissions) = node.get("emissions").and_then(serde_json::Value::as_array) {
                for emission in emissions {
                    let (Some(hart), Some(first), Some(end)) = (
                        emission.get("hart_id").and_then(serde_json::Value::as_u64),
                        emission.get("first_ordinal").and_then(serde_json::Value::as_u64),
                        emission.get("end_ordinal").and_then(serde_json::Value::as_u64),
                    ) else {
                        continue;
                    };
                    add_random_range(
                        fragment,
                        &mut sites,
                        Category::Dataflow,
                        hart as u32,
                        first as usize,
                        end as usize,
                    );
                }
            }
        }
    }

    if let Some(plans) = scene
        .get("executable_slot_plans")
        .and_then(serde_json::Value::as_array)
    {
        for plan in plans {
            let slot_kind = plan.get("slot_kind").and_then(serde_json::Value::as_str);
            let contract = plan.get("contract");
            match slot_kind {
                Some("PrivateMemory") => {
                    if let Some(entries) = contract
                        .and_then(|contract| contract.get("sites"))
                        .and_then(serde_json::Value::as_array)
                    {
                        for site in entries {
                            if let (Some(hart), Some(ordinal)) = (
                                site.get("hart_id").and_then(serde_json::Value::as_u64),
                                site.get("ordinal").and_then(serde_json::Value::as_u64),
                            ) {
                                add_random_site(
                                    fragment,
                                    &mut sites,
                                    Category::PrivateRw,
                                    hart as u32,
                                    ordinal as usize,
                                );
                            }
                        }
                    }
                }
                Some("WarmHandoffProducer") => {
                    if let Some(stages) = contract
                        .and_then(|contract| contract.get("stages"))
                        .and_then(serde_json::Value::as_array)
                    {
                        for stage in stages {
                            if let Some(emission) = stage.get("emission") {
                                if let (Some(hart), Some(first), Some(end)) = (
                                    emission.get("hart_id").and_then(serde_json::Value::as_u64),
                                    emission.get("first_ordinal").and_then(serde_json::Value::as_u64),
                                    emission.get("end_ordinal").and_then(serde_json::Value::as_u64),
                                ) {
                                    add_random_range(
                                        fragment,
                                        &mut sites,
                                        Category::Producer,
                                        hart as u32,
                                        first as usize,
                                        end as usize,
                                    );
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    if let Some(stages) = scene.get("logical_stages").and_then(serde_json::Value::as_array) {
        for stage in stages {
            let Some(phase) = stage.get("phase").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let category = match phase {
                "PayloadProduction" | "ResponsePublication" => Some(Category::Producer),
                "PublishedIndependentWork" | "ResponseIndependentWork" | "Warmup" => {
                    Some(Category::Interference)
                }
                "Consumption" | "ResponseConsumption" | "RoundTripJoin" => {
                    Some(Category::Consumer)
                }
                _ => None,
            };
            let Some(category) = category else {
                continue;
            };
            let Some(emissions) = stage.get("emissions").and_then(serde_json::Value::as_array)
            else {
                continue;
            };
            for emission in emissions {
                if let (Some(hart), Some(first), Some(end)) = (
                    emission.get("hart_id").and_then(serde_json::Value::as_u64),
                    emission.get("first_ordinal").and_then(serde_json::Value::as_u64),
                    emission.get("end_ordinal").and_then(serde_json::Value::as_u64),
                ) {
                    add_random_range(
                        fragment,
                        &mut sites,
                        category,
                        hart as u32,
                        first as usize,
                        end as usize,
                    );
                }
            }
        }
    }

    if let Some(dataflow_sites) = scene
        .get("dataflow_sites")
        .and_then(serde_json::Value::as_array)
    {
        for site in dataflow_sites {
            let (Some(hart), Some(ordinal)) = (
                site.get("hart_id").and_then(serde_json::Value::as_u64),
                site.get("ordinal").and_then(serde_json::Value::as_u64),
            ) else {
                continue;
            };
            let Some(roles) = site.get("roles").and_then(serde_json::Value::as_array) else {
                continue;
            };
            for role in roles.iter().filter_map(serde_json::Value::as_str) {
                let category = match role {
                    "Producer" => Some(Category::Producer),
                    "Consumer" => Some(Category::Consumer),
                    "IndependentPressure" => Some(Category::Interference),
                    "FocusedTarget" | "RandomizedTarget" => Some(Category::Dataflow),
                    _ => None,
                };
                if let Some(category) = category {
                    add_random_site(
                        fragment,
                        &mut sites,
                        category,
                        hart as u32,
                        ordinal as usize,
                    );
                }
            }
        }
    }

    if let Some(target_slots) = scene.get("target_slots").and_then(serde_json::Value::as_array) {
        for target in target_slots {
            let Some(hart) = target.get("hart_id").and_then(serde_json::Value::as_u64) else {
                continue;
            };
            let Some(target_sites) = target.get("sites").and_then(serde_json::Value::as_array)
            else {
                continue;
            };
            for site in target_sites {
                if site
                    .get("instruction_role")
                    .and_then(serde_json::Value::as_str)
                    != Some("RANDOM_BODY")
                {
                    continue;
                }
                if let Some(ordinal) = site.get("ordinal").and_then(serde_json::Value::as_u64) {
                    add_random_site(
                        fragment,
                        &mut sites,
                        Category::Dataflow,
                        hart as u32,
                        ordinal as usize,
                    );
                }
            }
        }
    }

    let mut result = sites
        .into_iter()
        .map(|(category, ordinals)| {
            (category, ordinals.into_iter().collect::<Vec<(u32, usize)>>())
        })
        .collect::<BTreeMap<FragmentRandomSlotCategory, Vec<(u32, usize)>>>();
    if !duplicate_system_sites.is_empty() {
        result
            .entry(Category::SystemTest)
            .or_default()
            .extend(duplicate_system_sites);
    }
    Some(result)
}
