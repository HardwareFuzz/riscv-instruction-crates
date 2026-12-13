//! Lightweight coverage-feedback scheduling for paired-fragment requests.
//!
//! The scheduler consumes caller-maintained cumulative counts and emits a
//! batch of independently focused requests. Each returned request still goes
//! through the normal XLEN/extension/platform validation and generator; this
//! module does not maintain an architecture allowlist or bypass generation
//! contracts. A batch can contain several targets even though a single
//! `FragmentProgramRequest` intentionally carries at most one exact opcode
//! focus.

use std::collections::{BTreeMap, BTreeSet};

use riscv_instruction_types::{
    MultihartCoverageEligibleTargetInventory, MultihartCoverageScheduleRecord,
};
use serde::{Deserialize, Serialize};

use super::{
    DataflowRelationGoal, FragmentInstructionGenerationCatalog, FragmentProgramRequest,
    FragmentScenario, InstructionRandomSlotFamily, SplitMix64,
};

/// Maximum scheduling penalty from consecutive construction failures. A
/// failure never removes a target from the candidate pool, though the
/// minimum-score policy can defer it while lower-scored targets remain.
pub const MAX_TARGET_FAILURE_PENALTY: u64 = 8;

/// Separate scheduling lanes for topology, instruction-slot families, and
/// individual relation shapes. Keeping extension families in separate lanes
/// prevents a large integer-ALU catalog from statistically crowding out FP,
/// Vector, AMO, memory, or branch targets.
const COVERAGE_STRATUM_COUNT: usize = 14;

/// A stable feedback key. Counts are supplied by the caller, so they may
/// represent static plan sites, retired sites, or another explicitly chosen
/// coverage signal; the key itself makes no claim about the observation stage.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "target")]
pub enum FragmentCoverageTarget {
    /// One complete handbook scenario / shape.
    Scenario { scenario: FragmentScenario },
    /// One exact integer ALU opcode focused inside a handbook scenario that
    /// exposes a compatible randomized ALU slot.
    ScenarioAluOpcode {
        scenario: FragmentScenario,
        mnemonic: String,
    },
    /// One selectable implementation shape which does not have a handbook
    /// scenario identifier. This keeps auxiliary shapes such as dataflow
    /// meshes and generic branch capsules in the feedback pool without
    /// maintaining a separate shape allow-list.
    Variant {
        kind: riscv_instruction_types::FragmentKind,
        variant: String,
    },
    /// One exact instruction mnemonic in one existing randomized emitter.
    Opcode {
        family: InstructionRandomSlotFamily,
        mnemonic: String,
    },
    /// One exact catalog form that the current emitter can bind through a
    /// unique supported mnemonic. `catalog_form_id` is retained in the stable
    /// target identity and generated program metadata even though the emitter
    /// API itself accepts a mnemonic focus.
    InstructionForm {
        family: InstructionRandomSlotFamily,
        mnemonic: String,
        catalog_form_id: String,
    },
    /// One register or memory dataflow relationship. Address/data-late goals
    /// carry the exact scalar memory operation used by the mandatory target.
    DataflowRelation {
        goal: DataflowRelationGoal,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opcode: Option<String>,
    },
    /// A request/response payload round trip across the two harts. This target
    /// focuses the S08 `warm-handoff` shape, whose peer load is consumed by a
    /// normal randomized ALU operation before the response is published.
    PeerRoundtrip,
    /// The B4 `bidirectional-snapshot` request/response path. Kept separate
    /// from `PeerRoundtrip` so feedback distinguishes B4's two-sided payload
    /// and response chains from S08's warm-handoff topology.
    B4PeerRoundtrip,
}

impl FragmentCoverageTarget {
    /// Stable human-readable identity suitable for logs and corpus metadata.
    pub fn stable_id(&self) -> String {
        match self {
            Self::Scenario { scenario } => format!("scenario:{}", scenario.as_str()),
            Self::ScenarioAluOpcode { scenario, mnemonic } => {
                format!("scenario_alu_opcode:{}:{mnemonic}", scenario.as_str())
            }
            Self::Variant { kind, variant } => {
                format!("variant:{}:{variant}", kind.as_str())
            }
            Self::Opcode { family, mnemonic } => {
                format!("opcode:{}:{mnemonic}", slot_family_id(*family))
            }
            Self::InstructionForm {
                family,
                mnemonic,
                catalog_form_id,
            } => format!(
                "instruction_form:{}:{catalog_form_id}:{mnemonic}",
                slot_family_id(*family)
            ),
            Self::DataflowRelation { goal, opcode } => match opcode {
                Some(opcode) => format!("relation:{}:{opcode}", relation_goal_id(*goal)),
                None => format!("relation:{}", relation_goal_id(*goal)),
            },
            Self::PeerRoundtrip => "interaction:peer_roundtrip".to_string(),
            Self::B4PeerRoundtrip => "interaction:b4_peer_roundtrip".to_string(),
        }
    }

    /// Decode the stable identifier emitted by [`Self::stable_id`]. This is
    /// used by persisted run feedback and intentionally rejects unknown IDs.
    pub fn from_stable_id(value: &str) -> Option<Self> {
        let mut parts = value.splitn(4, ':');
        match parts.next()? {
            "scenario" => Some(Self::Scenario {
                scenario: parts.next()?.parse().ok()?,
            }),
            "scenario_alu_opcode" => Some(Self::ScenarioAluOpcode {
                scenario: parts.next()?.parse().ok()?,
                mnemonic: parts.next()?.to_string(),
            }),
            "variant" => Some(Self::Variant {
                kind: fragment_kind_from_id(parts.next()?)?,
                variant: parts.next()?.to_string(),
            }),
            "opcode" => Some(Self::Opcode {
                family: slot_family_from_id(parts.next()?)?,
                mnemonic: parts.next()?.to_string(),
            }),
            "instruction_form" => Some(Self::InstructionForm {
                family: slot_family_from_id(parts.next()?)?,
                catalog_form_id: parts.next()?.to_string(),
                mnemonic: parts.next()?.to_string(),
            }),
            "relation" => {
                let goal = match parts.next()? {
                    "chain" => DataflowRelationGoal::Chain,
                    "fan_in" => DataflowRelationGoal::FanIn,
                    "fan_out" => DataflowRelationGoal::FanOut,
                    "write_after_write" => DataflowRelationGoal::WriteAfterWrite,
                    "address_late" => DataflowRelationGoal::AddressLate,
                    "data_late" => DataflowRelationGoal::DataLate,
                    "width_state_transition" => DataflowRelationGoal::WidthStateTransition,
                    _ => return None,
                };
                Some(Self::DataflowRelation {
                    goal,
                    opcode: parts.next().map(str::to_string),
                })
            }
            "interaction" => match (parts.next()?, parts.next()) {
                ("peer_roundtrip", None) => Some(Self::PeerRoundtrip),
                ("b4_peer_roundtrip", None) => Some(Self::B4PeerRoundtrip),
                _ => None,
            },
            _ => None,
        }
    }
}

/// Serializable coverage feedback keyed by generation target.
///
/// Persist this value alongside a corpus and feed it to
/// [`FragmentCoverageScheduler::schedule_batch`] on later generation rounds.
/// Successful counts and consecutive construction failures are separate.
/// Successful counts saturate instead of wrapping; the scheduler converts
/// failures into a bounded penalty, so failures can deprioritize a target but
/// can never blacklist it.
///
/// The serialized representation stores `counts` as an array of `{ target,
/// count }` entries. Targets are structured enums and cannot be used as JSON
/// object keys, so serializing the internal `BTreeMap` directly would fail for
/// every non-empty snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FragmentCoverageSnapshot {
    #[serde(default, with = "snapshot_counts_serde")]
    counts: BTreeMap<FragmentCoverageTarget, u64>,
    /// Consecutive target-construction failures. Kept separate from observed
    /// coverage so a failed attempt never masquerades as successful coverage.
    #[serde(
        default,
        with = "snapshot_counts_serde",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    failure_counts: BTreeMap<FragmentCoverageTarget, u64>,
}

mod snapshot_counts_serde {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

    use super::FragmentCoverageTarget;

    #[derive(Serialize)]
    struct EntryRef<'a> {
        target: &'a FragmentCoverageTarget,
        count: u64,
    }

    #[derive(Deserialize)]
    struct Entry {
        target: FragmentCoverageTarget,
        count: u64,
    }

    pub(super) fn serialize<S>(
        counts: &BTreeMap<FragmentCoverageTarget, u64>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        counts
            .iter()
            .map(|(target, count)| EntryRef {
                target,
                count: *count,
            })
            .collect::<Vec<_>>()
            .serialize(serializer)
    }

    pub(super) fn deserialize<'de, D>(
        deserializer: D,
    ) -> Result<BTreeMap<FragmentCoverageTarget, u64>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let entries = Vec::<Entry>::deserialize(deserializer)?;
        let mut counts = BTreeMap::new();
        for entry in entries {
            if counts.insert(entry.target, entry.count).is_some() {
                return Err(de::Error::custom(
                    "coverage snapshot contains a duplicate target",
                ));
            }
        }
        Ok(counts)
    }
}

impl FragmentCoverageSnapshot {
    /// Construct a snapshot from already persisted counters.
    pub fn from_counts(counts: BTreeMap<FragmentCoverageTarget, u64>) -> Self {
        Self {
            counts,
            failure_counts: BTreeMap::new(),
        }
    }

    /// Construct a snapshot with both successful observations and consecutive
    /// construction-failure feedback. Failure counts are not folded into
    /// `counts`; they only affect bounded target scheduling priority.
    pub fn from_counts_and_failures(
        counts: BTreeMap<FragmentCoverageTarget, u64>,
        failure_counts: BTreeMap<FragmentCoverageTarget, u64>,
    ) -> Self {
        Self {
            counts,
            failure_counts,
        }
    }

    /// Return the accumulated count for `target`, or zero when unseen.
    pub fn count(&self, target: &FragmentCoverageTarget) -> u64 {
        self.counts.get(target).copied().unwrap_or(0)
    }

    /// Record a successful target observation and clear its failure streak.
    pub fn record(&mut self, target: FragmentCoverageTarget) {
        self.record_n(target, 1);
    }

    /// Add successful observations, saturating at `u64::MAX`, and clear the
    /// target's consecutive construction-failure streak when `amount > 0`.
    pub fn record_n(&mut self, target: FragmentCoverageTarget, amount: u64) {
        if amount == 0 {
            return;
        }
        self.failure_counts.remove(&target);
        // Instruction-form targets inherit failure feedback from the older
        // family+mnemonic key. A success under the new key must clear that
        // inherited streak too, or the target remains penalized forever even
        // though the current scheduler no longer emits the legacy key.
        if let Some(legacy_target) = legacy_opcode_feedback_key(&target) {
            self.failure_counts.remove(&legacy_target);
        }
        let count = self.counts.entry(target).or_default();
        *count = count.saturating_add(amount);
    }

    /// Record one successful observation. This named form is useful to
    /// callers that also call [`Self::record_failure`] on failed generation.
    pub fn record_successful_observation(&mut self, target: FragmentCoverageTarget) {
        self.record(target);
    }

    /// Record one failed construction batch for this target. This counter is
    /// consecutive: any later successful observation clears it. Failed
    /// attempts do not increment observed-coverage counts.
    pub fn record_failure(&mut self, target: FragmentCoverageTarget) {
        let failures = self.failure_counts.entry(target).or_default();
        *failures = failures.saturating_add(1);
    }

    /// Return the consecutive construction-failure count for `target`.
    pub fn failure_count(&self, target: &FragmentCoverageTarget) -> u64 {
        self.failure_counts.get(target).copied().unwrap_or(0)
    }

    /// Replace a successful-observation counter. A nonzero value clears the
    /// target's consecutive failure streak.
    pub fn set_count(&mut self, target: FragmentCoverageTarget, count: u64) {
        if count > 0 {
            self.failure_counts.remove(&target);
            if let Some(legacy_target) = legacy_opcode_feedback_key(&target) {
                self.failure_counts.remove(&legacy_target);
            }
        }
        self.counts.insert(target, count);
    }

    /// Read-only access to the persisted counters.
    pub fn counts(&self) -> &BTreeMap<FragmentCoverageTarget, u64> {
        &self.counts
    }

    /// Read-only access to consecutive construction-failure feedback.
    pub fn failure_counts(&self) -> &BTreeMap<FragmentCoverageTarget, u64> {
        &self.failure_counts
    }
}

/// Persistable rotation state for callers that schedule across multiple
/// generation rounds. Reuse one state per stable provider/ISA profile and
/// persist it beside the coverage snapshot. The stored round and last-served
/// turns age unselected targets, so a fixed candidate set eventually serves
/// every target even when feedback counts stop changing.
///
/// The same state, request, limit, and selection seed produce the same batch.
/// The state is deliberately separate from [`FragmentCoverageSnapshot`]: a
/// scheduling attempt is not execution coverage and must not inflate coverage
/// counters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FragmentCoverageSchedulerState {
    round: u128,
    /// String keys keep this state directly JSON-serializable while matching
    /// the stable target identity used by corpus metadata.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    last_scheduled_round: BTreeMap<String, u128>,
}

impl FragmentCoverageSchedulerState {
    /// Number of target-selection turns represented by this rotation state.
    pub fn round(&self) -> u128 {
        self.round
    }

    fn age(&self, target: &FragmentCoverageTarget) -> u128 {
        let last_scheduled = self
            .last_scheduled_round
            .get(&target.stable_id())
            .copied()
            .unwrap_or(0);
        self.round.saturating_sub(last_scheduled)
    }

    fn aged_priority(&self, target: &FragmentCoverageTarget, score: u64) -> i128 {
        let age = i128::try_from(self.age(target)).unwrap_or(i128::MAX);
        i128::from(score).saturating_sub(age)
    }

    fn record_selection(&mut self, target: &FragmentCoverageTarget) {
        self.round = self.round.saturating_add(1);
        self.last_scheduled_round
            .insert(target.stable_id(), self.round);
    }
}

/// One request selected by coverage feedback, with its reason preserved for
/// logs and later corpus provenance.
#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledFragmentRequest {
    pub target: FragmentCoverageTarget,
    /// Full architecture/provider-eligible target set before this target was
    /// selected. Kept beside the selection so later manifest reporting does
    /// not reconstruct eligibility from a selected/focused request.
    pub eligible_target_inventory: MultihartCoverageEligibleTargetInventory,
    /// Selection seed used to resolve ties between equally scored targets.
    pub selection_seed: u64,
    /// Successful coverage observations before this scheduling decision.
    pub previous_count: u64,
    /// Consecutive construction failures before this scheduling decision.
    pub previous_failure_count: u64,
    /// Bounded penalty applied to `previous_count` for target selection.
    pub failure_penalty: u64,
    /// Saturating `previous_count + failure_penalty` used by the scheduler.
    pub scheduling_score: u64,
    pub request: FragmentProgramRequest,
}

/// One generated program returned by the coverage-driven generation helper.
///
/// The scheduler itself chooses a target and returns a normal validated
/// request. This wrapper preserves that target beside the concrete program so
/// callers can update feedback only after observing the appropriate stage
/// (emitted, retired, fully observed, or compared).
#[derive(Debug, Clone)]
pub struct ScheduledFragmentProgram {
    pub target: FragmentCoverageTarget,
    pub selection_seed: u64,
    pub previous_count: u64,
    pub previous_failure_count: u64,
    pub failure_penalty: u64,
    pub scheduling_score: u64,
    /// Zero-based deterministic candidate attempt that constructed the program.
    pub candidate_attempt: u32,
    /// Per-target seed stored with the emitted program request.
    pub request_seed: u64,
    pub program: super::ComposedFragmentProgram,
}

/// A target that could not be constructed by a bounded generation batch.
#[derive(Debug, Clone)]
pub struct ScheduledFragmentGenerationFailure {
    pub target: FragmentCoverageTarget,
    /// Complete request-eligible target inventory captured before the failed
    /// target was selected. This keeps failure feedback from collapsing the
    /// eligible population to the one failed target.
    pub eligible_target_inventory: MultihartCoverageEligibleTargetInventory,
    /// Selection seed used for the scheduling decision that failed.
    pub selection_seed: u64,
    pub previous_count: u64,
    pub previous_failure_count: u64,
    pub failure_penalty: u64,
    pub scheduling_score: u64,
    /// One diagnostic for each deterministic candidate seed that was tried.
    pub attempts: Vec<String>,
}

/// Why an eligible target was not included in one scheduling batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduledFragmentDeferralReason {
    /// The batch limit was reached while this target remained eligible. It is
    /// reconsidered on every subsequent scheduling call using the persisted
    /// rotation state.
    BatchLimit,
}

/// Caller-consumable record for an eligible target deferred by the batch
/// limit. This is scheduling backlog, not a construction failure or coverage
/// observation. `reconsider_after_round` identifies the next selected-target
/// turn at which a caller should evaluate the persisted state again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduledFragmentGoalDeferral {
    pub target: FragmentCoverageTarget,
    /// Full request-eligible inventory captured before target selection. A
    /// caller can compare its explicit hard-goal set with this list and
    /// distinguish request-ineligible goals from batch-limit deferrals.
    pub eligible_target_inventory: MultihartCoverageEligibleTargetInventory,
    pub reason: ScheduledFragmentDeferralReason,
    pub selection_seed: u64,
    /// Scheduler round after the current batch's selected targets were
    /// recorded.
    pub deferred_at_round: u128,
    /// The scheduler re-evaluates the target on this or a later round. The
    /// target's age is retained independently in `FragmentCoverageSchedulerState`.
    pub reconsider_after_round: u128,
    pub age_at_deferral: u128,
    pub previous_count: u64,
    pub previous_failure_count: u64,
    pub failure_penalty: u64,
    pub scheduling_score: u64,
    /// Current aged score, before any future selected-target turns.
    pub aged_priority: i128,
    /// Number of eligible targets left out of this batch, including this one.
    pub deferred_target_count: usize,
}

/// A scheduler decision and the eligible backlog it left for later rounds.
#[derive(Debug, Clone, Default)]
pub struct ScheduledFragmentBatch {
    pub scheduled: Vec<ScheduledFragmentRequest>,
    pub deferred: Vec<ScheduledFragmentGoalDeferral>,
}

/// Partial outcome from coverage-directed generation.
///
/// Successful programs remain available when another scheduled target cannot
/// be built. Callers can record each failure independently and still use the
/// successful programs.
#[derive(Debug, Clone, Default)]
pub struct ScheduledFragmentGenerationReport {
    pub generated: Vec<ScheduledFragmentProgram>,
    pub failures: Vec<ScheduledFragmentGenerationFailure>,
    /// Eligible targets omitted because the scheduling batch limit was
    /// reached. Targets absent from the request-eligible inventory are not
    /// represented here; callers with an explicit hard-goal list can compare
    /// that list against the inventory attached to generated/failure records.
    pub deferred: Vec<ScheduledFragmentGoalDeferral>,
}

/// Architecture-derived coverage target scheduler.
#[derive(Debug, Clone, Copy, Default)]
pub struct FragmentCoverageScheduler;

impl FragmentCoverageScheduler {
    /// List currently usable targets for the supplied architecture and runtime
    /// request. The function derives exact opcode availability from the same
    /// construction catalog used by coverage reporting and validates relation
    /// candidates with the normal request validator.
    pub fn available_targets(
        request: &FragmentProgramRequest,
    ) -> Result<Vec<FragmentCoverageTarget>, String> {
        let base = unfocused_request(request);
        base.validate()?;
        // The base request has been validated, so derive its admitted shape
        // domain once and reuse it for handbook and auxiliary shape targets.
        let admitted_shape_domain = super::kinds::selectable_variants_for_request_unchecked(&base);

        let available_handbook_scenarios = FragmentScenario::ALL
            .into_iter()
            .filter(|scenario| {
                let (kind, variant) = scenario.shape();
                admitted_shape_domain
                    .iter()
                    .any(|(admitted_kind, shape)| *admitted_kind == kind && shape.name == variant)
            })
            .collect::<Vec<_>>();
        let mut targets = available_handbook_scenarios
            .iter()
            .copied()
            .map(|scenario| FragmentCoverageTarget::Scenario { scenario })
            .collect::<Vec<_>>();

        // Every handbook scenario is already represented by its stable
        // scenario ID. Add all other selectable shapes by the same runtime
        // domain used by generation, so new auxiliary variants automatically
        // become schedulable when the implementation exposes them.
        let handbook_shapes = FragmentScenario::ALL
            .into_iter()
            .map(FragmentScenario::shape)
            .collect::<BTreeSet<_>>();
        targets.extend(
            admitted_shape_domain
                .iter()
                .filter(|(kind, shape)| !handbook_shapes.contains(&(*kind, shape.name)))
                .map(|(kind, shape)| FragmentCoverageTarget::Variant {
                    kind: *kind,
                    variant: shape.name.to_string(),
                }),
        );

        if base.randomization == super::FragmentRandomization::On && base.body_length_range.max > 0
        {
            // S08 already provides the closed request/response protocol. Make
            // the real cross-hart producer -> peer consumer -> response ->
            // original producer consumer chain independently schedulable,
            // but only when the randomized binary consumer slot can execute.
            // Scenario-focused S08 descriptors have no exact ALU focus, so
            // their opcode-weight map is empty and every omitted entry has
            // the normal default weight of 1. Keep the same positive-weight
            // filter used by `plan_peer_payload_consumer` below in this
            // module's request-only availability check.
            let peer_payload_opcode_weights = BTreeMap::new();
            let has_binary_alu_consumer =
                peer_payload_consumer_candidates(&base, &peer_payload_opcode_weights)
                    .next()
                    .is_some();
            if has_binary_alu_consumer
                && available_handbook_scenarios.contains(&FragmentScenario::S08)
            {
                targets.push(FragmentCoverageTarget::PeerRoundtrip);
            }
            if has_binary_alu_consumer
                && available_handbook_scenarios.contains(&FragmentScenario::B4)
            {
                targets.push(FragmentCoverageTarget::B4PeerRoundtrip);
            }

            let catalog = FragmentInstructionGenerationCatalog::for_request(&base)?;
            let focusable_alu = super::focusable_integer_alu_opcodes(&base)
                .into_iter()
                .collect::<BTreeSet<_>>();
            // Add a cross-product only for handbook scenes whose admitted
            // shape has a real slot for the exact, request-focusable opcode.
            // The base request and its shape domain were validated above;
            // the focusable list also checks exact operand/register binding.
            // Check the scene-specific slot without revalidating the same
            // request for each pair. `schedule_batch` validates each selected
            // focused request, and composition validates it again before
            // building a program.
            for scenario in &available_handbook_scenarios {
                let (kind, variant) = scenario.shape();
                for mnemonic in &focusable_alu {
                    if !super::kinds::variant_has_alu_slot_unchecked(
                        &base,
                        kind,
                        variant,
                        mnemonic,
                        &admitted_shape_domain,
                    ) {
                        continue;
                    }
                    targets.push(FragmentCoverageTarget::ScenarioAluOpcode {
                        scenario: *scenario,
                        mnemonic: mnemonic.clone(),
                    });
                }
            }
            let supported_form_counts = catalog
                .entries
                .iter()
                .filter(|entry| entry.metadata.supported_by_request)
                .fold(BTreeMap::<String, usize>::new(), |mut counts, entry| {
                    *counts.entry(entry.canonical_mnemonic.clone()).or_default() += 1;
                    counts
                });
            let alias_representatives = catalog_semantic_alias_representatives(&catalog.entries);
            // Branch targets live in auxiliary REG shapes rather than the
            // handbook scene rows, so query the same selectable shape domain
            // used by the request's generator.
            let has_closed_branch_shape = admitted_shape_domain.iter().any(|(kind, shape)| {
                *kind == riscv_instruction_types::FragmentKind::Reg
                    && matches!(shape.name, "dependent-branch" | "forward-diamond")
            });
            let branch_opcodes = base
                .supported_conditional_branch_opcodes()
                .into_iter()
                .collect::<BTreeSet<_>>();
            // The private-memory random slot may add aq/rl suffixes to an
            // admitted functional AMO, but the exact-focus API currently
            // accepts only the canonical, unordered spelling returned by
            // `supported_amo_opcodes()`. Keep ordered forms in randomized
            // coverage without advertising exact targets that generation
            // cannot honor.
            let exact_focusable_amo = base
                .supported_amo_opcodes()
                .into_iter()
                .collect::<BTreeSet<_>>();
            let mut exact_form_targets = BTreeMap::<
                (InstructionRandomSlotFamily, usize),
                (usize, FragmentCoverageTarget),
            >::new();
            for entry in &catalog.entries {
                if !entry.metadata.supported_by_request
                    || supported_form_counts
                        .get(&entry.canonical_mnemonic)
                        .copied()
                        != Some(1)
                {
                    // A mnemonic-focused emitter cannot bind a form while
                    // multiple request-supported catalog forms share its
                    // mnemonic. Such forms stay visible with an UNMODELLED
                    // reason in the directory.
                    continue;
                }

                let form_index = entry
                    .catalog_indices
                    .iter()
                    .copied()
                    .min()
                    .unwrap_or(entry.metadata.catalog_index);
                let function_index = alias_representatives
                    .get(&form_index)
                    .copied()
                    .unwrap_or(form_index);
                for family in [
                    InstructionRandomSlotFamily::IntegerAlu,
                    InstructionRandomSlotFamily::OrdinaryAmo,
                    InstructionRandomSlotFamily::ScalarMemory,
                    InstructionRandomSlotFamily::FpArithmetic,
                    InstructionRandomSlotFamily::VectorArithmetic,
                    InstructionRandomSlotFamily::ConditionalBranch,
                ] {
                    let constructible = match family {
                        InstructionRandomSlotFamily::IntegerAlu => {
                            focusable_alu.contains(&entry.canonical_mnemonic)
                                && entry.scene_coverage.iter().any(|scene| {
                                    scene.enabled_for_sampling
                                        && scene.constructible_slot_families.contains(&family)
                                })
                        }
                        InstructionRandomSlotFamily::ConditionalBranch => {
                            has_closed_branch_shape
                                && branch_opcodes.contains(&entry.canonical_mnemonic)
                        }
                        InstructionRandomSlotFamily::OrdinaryAmo => {
                            exact_focusable_amo.contains(&entry.canonical_mnemonic)
                                && entry.scene_coverage.iter().any(|scene| {
                                    scene.enabled_for_sampling
                                        && scene.variant == slot_shape(family)
                                        && scene.constructible_slot_families.contains(&family)
                                })
                        }
                        InstructionRandomSlotFamily::ScalarMemory => {
                            // The catalog's concurrency annotation alone can
                            // classify HLV/HLVX/HSV as plain loads/stores, but
                            // their guest-virtual accesses are not bound to
                            // this slot's private data object. Only expose
                            // forms accepted by the request's ordinary scalar
                            // memory adapter until a virtualization capsule is
                            // available.
                            base.scalar_memory_operation(&entry.canonical_mnemonic).is_some()
                                && entry.scene_coverage.iter().any(|scene| {
                                    scene.enabled_for_sampling
                                        && scene.variant == slot_shape(family)
                                        && scene.constructible_slot_families.contains(&family)
                                })
                        }
                        _ => entry.scene_coverage.iter().any(|scene| {
                            scene.enabled_for_sampling
                                && scene.variant == slot_shape(family)
                                && scene.constructible_slot_families.contains(&family)
                        }),
                    };
                    if !constructible {
                        continue;
                    }

                    let target = FragmentCoverageTarget::InstructionForm {
                        family,
                        mnemonic: entry.canonical_mnemonic.clone(),
                        catalog_form_id: entry.catalog_form_id.clone(),
                    };
                    let candidate = (form_index, target);
                    match exact_form_targets.entry((family, function_index)) {
                        std::collections::btree_map::Entry::Vacant(slot) => {
                            slot.insert(candidate);
                        }
                        std::collections::btree_map::Entry::Occupied(mut slot)
                            if candidate.0 < slot.get().0 =>
                        {
                            slot.insert(candidate);
                        }
                        std::collections::btree_map::Entry::Occupied(_) => {}
                    }
                }
            }
            // Several alias spellings can reach the same slot. Keep one
            // deterministic, actually constructible spelling per functional
            // identity and slot family; its unique mnemonic resolves the
            // retained catalog form ID at the emitter boundary.
            targets.extend(exact_form_targets.into_values().map(|(_, target)| target));

            for goal in [
                DataflowRelationGoal::Chain,
                DataflowRelationGoal::FanIn,
                DataflowRelationGoal::FanOut,
                DataflowRelationGoal::WriteAfterWrite,
            ] {
                if relation_request(&base, goal, None).is_some() {
                    targets.push(FragmentCoverageTarget::DataflowRelation { goal, opcode: None });
                }
            }
            for goal in [
                DataflowRelationGoal::AddressLate,
                DataflowRelationGoal::DataLate,
            ] {
                for opcode in base.supported_scalar_memory_opcodes() {
                    if relation_request(&base, goal, Some(&opcode)).is_some() {
                        targets.push(FragmentCoverageTarget::DataflowRelation {
                            goal,
                            opcode: Some(opcode),
                        });
                    }
                }
            }
            for opcode in base.supported_width_state_transition_opcodes() {
                if relation_request(
                    &base,
                    DataflowRelationGoal::WidthStateTransition,
                    Some(&opcode),
                )
                .is_some()
                {
                    targets.push(FragmentCoverageTarget::DataflowRelation {
                        goal: DataflowRelationGoal::WidthStateTransition,
                        opcode: Some(opcode),
                    });
                }
            }
        }

        targets.sort();
        targets.dedup();
        Ok(targets)
    }

    /// Stateless compatibility entry point. Repeated calls start a fresh
    /// rotation; use [`Self::schedule_batch_with_state`] when fairness must
    /// persist across generation rounds.
    pub fn schedule_batch(
        request: &FragmentProgramRequest,
        snapshot: &FragmentCoverageSnapshot,
        limit: usize,
        selection_seed: u64,
    ) -> Result<Vec<ScheduledFragmentRequest>, String> {
        let mut state = FragmentCoverageSchedulerState::default();
        Self::schedule_batch_with_state(request, snapshot, &mut state, limit, selection_seed)
    }

    /// Pick up to `limit` distinct focused targets, prioritizing the least
    /// covered targets while aging targets that have waited for service. A
    /// target's priority is `(coverage + bounded failure penalty) - age`; the
    /// age increases once per selected target turn and resets when selected.
    /// Thus every target in a stable finite candidate set eventually becomes
    /// the lowest-priority number even if its coverage feedback does not
    /// change. `previous_count` remains the successful observation count, and
    /// the bounded failure penalty remains separately reported. Ties are
    /// deterministic for the same input state and `selection_seed`.
    ///
    /// Reuse and persist `state` across rounds for the same provider/ISA
    /// profile. Selection state is independent of coverage feedback, so failed
    /// or batch-limit-deferred targets still age and cannot be starved by a
    /// frozen count snapshot. This guarantee covers only the stable finite set
    /// returned by `available_targets`; goals absent from that request-eligible
    /// set remain outside the scheduler's fairness domain. Compare an explicit
    /// hard-goal list with each scheduled/deferred inventory to surface those
    /// omissions. The returned batch contains one independently focused
    /// request per target and does not emit duplicate targets in a single batch.
    pub fn schedule_batch_with_state(
        request: &FragmentProgramRequest,
        snapshot: &FragmentCoverageSnapshot,
        state: &mut FragmentCoverageSchedulerState,
        limit: usize,
        selection_seed: u64,
    ) -> Result<Vec<ScheduledFragmentRequest>, String> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        Ok(Self::schedule_batch_report_with_state(
            request,
            snapshot,
            state,
            limit,
            selection_seed,
        )?
        .scheduled)
    }

    /// Stateful scheduling API that also reports every currently eligible
    /// target left out by the batch limit. The report is deterministic for a
    /// fixed request, snapshot, state, limit, and selection seed, and does not
    /// consume additional RNG or alter the selected-target stream.
    pub fn schedule_batch_report_with_state(
        request: &FragmentProgramRequest,
        snapshot: &FragmentCoverageSnapshot,
        state: &mut FragmentCoverageSchedulerState,
        limit: usize,
        selection_seed: u64,
    ) -> Result<ScheduledFragmentBatch, String> {
        let candidates = Self::available_targets(request)?;
        if candidates.is_empty() {
            return Ok(ScheduledFragmentBatch::default());
        }
        let eligible_target_inventory = MultihartCoverageEligibleTargetInventory {
            schema_version: 1,
            source: "FragmentCoverageScheduler::available_targets before schedule selection".into(),
            target_ids: candidates
                .iter()
                .map(FragmentCoverageTarget::stable_id)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
        };

        if limit == 0 {
            let deferred_target_count = candidates.len();
            let deferred = candidates
                .into_iter()
                .map(|target| {
                    let count = effective_target_count(snapshot, &target);
                    let failure_count = effective_target_failure_count(snapshot, &target);
                    let failure_penalty = failure_penalty_for(failure_count);
                    let scheduling_score = count.saturating_add(failure_penalty);
                    ScheduledFragmentGoalDeferral {
                        age_at_deferral: state.age(&target),
                        aged_priority: state.aged_priority(&target, scheduling_score),
                        target,
                        eligible_target_inventory: eligible_target_inventory.clone(),
                        reason: ScheduledFragmentDeferralReason::BatchLimit,
                        selection_seed,
                        deferred_at_round: state.round,
                        reconsider_after_round: state.round.saturating_add(1),
                        previous_count: count,
                        previous_failure_count: failure_count,
                        failure_penalty,
                        scheduling_score,
                        deferred_target_count,
                    }
                })
                .collect();
            return Ok(ScheduledFragmentBatch {
                scheduled: Vec::new(),
                deferred,
            });
        }

        // Stage cursor changes transactionally. A malformed focused request
        // must not consume turns from the caller's persisted fair rotation.
        let mut next_state = state.clone();

        let mut rng = SplitMix64::new(selection_seed);
        let mut remaining = candidates
            .into_iter()
            .map(|target| {
                let count = effective_target_count(snapshot, &target);
                let failure_count = effective_target_failure_count(snapshot, &target);
                let failure_penalty = failure_penalty_for(failure_count);
                let scheduling_score = count.saturating_add(failure_penalty);
                let stratum = coverage_target_stratum(&target);
                (
                    target,
                    count,
                    failure_count,
                    failure_penalty,
                    scheduling_score,
                    stratum,
                )
            })
            .collect::<Vec<_>>();
        let current_target_ids = remaining
            .iter()
            .map(|entry| entry.0.stable_id())
            .collect::<BTreeSet<_>>();
        next_state
            .last_scheduled_round
            .retain(|target_id, _| current_target_ids.contains(target_id));
        for last_scheduled_round in next_state.last_scheduled_round.values_mut() {
            *last_scheduled_round = (*last_scheduled_round).min(next_state.round);
        }
        let mut scheduled = Vec::with_capacity(limit.min(remaining.len()));

        // Compare lanes by their oldest/least-served remaining target. A high
        // lane average must not hide one target that has never been observed.
        // The aging priority still includes coverage and bounded failure
        // penalties, but unlike a fixed minimum-score-only selector it moves
        // a deferred target forward after each served turn.
        let mut virtual_observations = vec![0u128; COVERAGE_STRATUM_COUNT];
        let mut next_stratum = rng.below(COVERAGE_STRATUM_COUNT as u64) as usize;

        while !remaining.is_empty() && scheduled.len() < limit {
            let mut lane_minimum_scores = vec![None::<i128>; COVERAGE_STRATUM_COUNT];
            for (target, _, _, _, score, stratum) in &remaining {
                let aged_priority = next_state.aged_priority(target, *score);
                lane_minimum_scores[*stratum] = Some(
                    lane_minimum_scores[*stratum]
                        .map_or(aged_priority, |minimum| minimum.min(aged_priority)),
                );
            }
            let eligible = (0..COVERAGE_STRATUM_COUNT)
                .filter(|stratum| lane_minimum_scores[*stratum].is_some())
                .collect::<Vec<_>>();
            let lane_score = |stratum: usize| {
                lane_minimum_scores[stratum]
                    .expect("eligible lane has a minimum")
                    .saturating_add(
                        i128::try_from(virtual_observations[stratum]).unwrap_or(i128::MAX),
                    )
            };
            let best_score = eligible
                .iter()
                .map(|stratum| lane_score(*stratum))
                .min()
                .expect("a non-empty target list has a non-empty lane");
            // Resolve equal scores by a seeded cyclic walk from the cursor.
            // This gives each equally-covered family a turn before any lane
            // receives a second target in small batches.
            let stratum = (0..COVERAGE_STRATUM_COUNT)
                .map(|offset| (next_stratum + offset) % COVERAGE_STRATUM_COUNT)
                .find(|candidate| {
                    eligible.contains(candidate) && lane_score(*candidate) == best_score
                })
                .expect("the least-covered eligible lane exists");
            next_stratum = (stratum + 1) % COVERAGE_STRATUM_COUNT;
            virtual_observations[stratum] = virtual_observations[stratum].saturating_add(1);
            let minimum_score = lane_minimum_scores[stratum].expect("selected lane has a minimum");
            let eligible_targets = remaining
                .iter()
                .enumerate()
                .filter(|(_, entry)| {
                    entry.5 == stratum
                        && next_state.aged_priority(&entry.0, entry.4) == minimum_score
                })
                .map(|(index, _)| index)
                .collect::<Vec<_>>();
            let selected_index = rng.below(eligible_targets.len() as u64) as usize;
            let selected = eligible_targets[selected_index];
            let (
                target,
                previous_count,
                previous_failure_count,
                failure_penalty,
                scheduling_score,
                _,
            ) = remaining.remove(selected);
            let focused = focus_request(request, &target)?;
            next_state.record_selection(&target);
            scheduled.push(ScheduledFragmentRequest {
                target,
                eligible_target_inventory: eligible_target_inventory.clone(),
                selection_seed,
                previous_count,
                previous_failure_count,
                failure_penalty,
                scheduling_score,
                request: focused,
            });
        }

        let deferred_target_count = remaining.len();
        let deferred = remaining
            .into_iter()
            .map(
                |(
                    target,
                    previous_count,
                    previous_failure_count,
                    failure_penalty,
                    scheduling_score,
                    _,
                )| {
                    let age_at_deferral = next_state.age(&target);
                    ScheduledFragmentGoalDeferral {
                        aged_priority: next_state.aged_priority(&target, scheduling_score),
                        target,
                        eligible_target_inventory: eligible_target_inventory.clone(),
                        reason: ScheduledFragmentDeferralReason::BatchLimit,
                        selection_seed,
                        deferred_at_round: next_state.round,
                        reconsider_after_round: next_state.round.saturating_add(1),
                        age_at_deferral,
                        previous_count,
                        previous_failure_count,
                        failure_penalty,
                        scheduling_score,
                        deferred_target_count,
                    }
                },
            )
            .collect();

        *state = next_state;
        Ok(ScheduledFragmentBatch {
            scheduled,
            deferred,
        })
    }

    /// Select and generate a batch of complete programs for under-covered
    /// targets. Every focused request is passed through the regular composer,
    /// resource allocator, final validator, and instruction-count packer.
    ///
    /// Coverage feedback is deliberately not mutated here. Callers should
    /// call `record_failure` once for each returned construction failure and
    /// call `record_successful_observation` when their chosen observation
    /// stage succeeds. This keeps generation failure separate from coverage
    /// and prevents generation intent from being counted as execution coverage.
    pub fn generate_batch(
        request: &FragmentProgramRequest,
        snapshot: &FragmentCoverageSnapshot,
        limit: usize,
        selection_seed: u64,
    ) -> Result<Vec<ScheduledFragmentProgram>, super::FragmentValidationError> {
        let report = Self::generate_batch_report(request, snapshot, limit, selection_seed)?;
        if report.failures.is_empty() {
            Ok(report.generated)
        } else {
            Err(super::FragmentValidationError::Request(
                format_generation_failures(&report.failures),
            ))
        }
    }

    /// Select and generate a batch while preserving successful programs when
    /// individual targets fail. The outer error is reserved for a request or
    /// scheduler error that prevents the batch from being selected at all.
    pub fn generate_batch_report(
        request: &FragmentProgramRequest,
        snapshot: &FragmentCoverageSnapshot,
        limit: usize,
        selection_seed: u64,
    ) -> Result<ScheduledFragmentGenerationReport, super::FragmentValidationError> {
        let mut state = FragmentCoverageSchedulerState::default();
        Self::generate_batch_report_with_state(
            request,
            snapshot,
            &mut state,
            limit,
            selection_seed,
        )
    }

    /// Stateful report form for callers that need cross-call fair rotation.
    /// Reuse and persist `state` beside the coverage snapshot for the same
    /// provider/ISA profile. The state advances when targets are selected,
    /// including targets whose bounded construction attempts later fail.
    ///
    /// A successful report preserves both `generated` programs and per-target
    /// `failures`, so callers can keep the successful work and continue with
    /// the updated state. An outer error means selection could not be
    /// completed; in that case the caller's state is unchanged.
    pub fn generate_batch_report_with_state(
        request: &FragmentProgramRequest,
        snapshot: &FragmentCoverageSnapshot,
        state: &mut FragmentCoverageSchedulerState,
        limit: usize,
        selection_seed: u64,
    ) -> Result<ScheduledFragmentGenerationReport, super::FragmentValidationError> {
        let batch = Self::schedule_batch_report_with_state(
            request,
            snapshot,
            state,
            limit,
            selection_seed,
        )
        .map_err(super::FragmentValidationError::Request)?;
        Self::generate_batch_report_for_requests(
            request,
            snapshot,
            batch.scheduled,
            batch.deferred,
            selection_seed,
        )
    }

    fn generate_batch_report_for_requests(
        request: &FragmentProgramRequest,
        snapshot: &FragmentCoverageSnapshot,
        requests: Vec<ScheduledFragmentRequest>,
        deferred: Vec<ScheduledFragmentGoalDeferral>,
        selection_seed: u64,
    ) -> Result<ScheduledFragmentGenerationReport, super::FragmentValidationError> {
        let mut generated = Vec::with_capacity(requests.len());
        let mut failures = Vec::new();

        for scheduled in requests {
            let target_id = scheduled.target.stable_id();
            let mut rejection_reasons = Vec::new();
            let mut built = None;
            let mut no_progress_attempts = 0u32;

            for attempt in 0..scheduled.request.coverage_target_candidate_attempt_limit {
                let request_seed =
                    request.derive_target_attempt_seed(&target_id, selection_seed, attempt);
                let mut focused_request = scheduled.request.clone();
                focused_request.seed = request_seed;

                match super::compose_fragment_program(&focused_request) {
                    Ok(program) => {
                        if let Err(reason) =
                            generated_target_manifest_evidence(&program, &scheduled.target)
                        {
                            rejection_reasons.push(format!(
                                "attempt {} (request_seed={request_seed:#018x}): {reason}",
                                attempt + 1
                            ));
                            no_progress_attempts = no_progress_attempts.saturating_add(1);
                            if no_progress_attempts
                                >= scheduled.request.coverage_target_no_progress_limit
                            {
                                break;
                            }
                            continue;
                        }
                        built = Some((attempt, request_seed, program));
                        break;
                    }
                    Err(error) => {
                        rejection_reasons.push(format!(
                            "attempt {} (request_seed={request_seed:#018x}): {error}",
                            attempt + 1
                        ));
                        no_progress_attempts = no_progress_attempts.saturating_add(1);
                        if no_progress_attempts
                            >= scheduled.request.coverage_target_no_progress_limit
                        {
                            break;
                        }
                    }
                }
            }

            let Some((candidate_attempt, request_seed, mut program)) = built else {
                failures.push(ScheduledFragmentGenerationFailure {
                    target: scheduled.target,
                    eligible_target_inventory: scheduled.eligible_target_inventory,
                    selection_seed: scheduled.selection_seed,
                    previous_count: scheduled.previous_count,
                    previous_failure_count: scheduled.previous_failure_count,
                    failure_penalty: scheduled.failure_penalty,
                    scheduling_score: scheduled.scheduling_score,
                    attempts: rejection_reasons,
                });
                continue;
            };

            // The target-local candidates rejected before this success are
            // part of generation cost. Merge their bounded reasons into the
            // persisted source-plan rejection ledger so coverage reports do
            // not hide retries merely because a later candidate succeeded.
            if !rejection_reasons.is_empty() {
                use riscv_instruction_types::FragmentCandidateRejectionSummary;

                let summary = program
                    .record
                    .candidate_rejections
                    .get_or_insert_with(FragmentCandidateRejectionSummary::default);
                summary.total_count = summary
                    .total_count
                    .saturating_add(rejection_reasons.len());
                for reason in rejection_reasons.iter().take(8usize.saturating_sub(summary.details.len())) {
                    summary.details.push(format!("coverage target `{target_id}`: {reason}"));
                }
            }

            program.record.coverage_schedule = Some(MultihartCoverageScheduleRecord {
                target_id: target_id.clone(),
                eligible_target_inventory: Some(scheduled.eligible_target_inventory.clone()),
                previous_count: scheduled.previous_count,
                previous_failure_count: scheduled.previous_failure_count,
                failure_penalty: scheduled.failure_penalty,
                scheduling_score: scheduled.scheduling_score,
                selection_seed,
                request_seed,
                root_seed: Some(request.seed),
                candidate_attempt: Some(candidate_attempt),
                coverage_profile_id: None,
                previous_counts: snapshot
                    .counts()
                    .iter()
                    .map(|(target, count)| {
                        riscv_instruction_types::MultihartCoverageCountRecord {
                            target_id: target.stable_id(),
                            count: *count,
                        }
                    })
                    .collect(),
                previous_failure_counts: snapshot
                    .failure_counts()
                    .iter()
                    .map(|(target, count)| {
                        riscv_instruction_types::MultihartCoverageCountRecord {
                            target_id: target.stable_id(),
                            count: *count,
                        }
                    })
                    .collect(),
                // A public caller may supply counts from any execution
                // stage. The generator knows their values, but cannot
                // certify what those counts represent.
                feedback_snapshot_stage: None,
                prior_fully_observed_target_program_count: None,
                prior_compared_match_count: None,
                prior_compared_mismatch_count: None,
                selected: true,
                constructed: true,
                // Final linked encoding and dynamic trace are observed by
                // the downstream toolchain/runner, not this generator.
                emitted: None,
                retired: None,
                normal_completed: None,
                fully_observed: None,
                compared: None,
                comparison_match: None,
                reason: Some(
                    "scheduled generation succeeded; final encoding and execution stages are pending"
                        .to_string(),
                ),
            });
            generated.push(ScheduledFragmentProgram {
                target: scheduled.target,
                selection_seed: scheduled.selection_seed,
                previous_count: scheduled.previous_count,
                previous_failure_count: scheduled.previous_failure_count,
                failure_penalty: scheduled.failure_penalty,
                scheduling_score: scheduled.scheduling_score,
                candidate_attempt,
                request_seed,
                program,
            });
        }

        Ok(ScheduledFragmentGenerationReport {
            generated,
            failures,
            deferred,
        })
    }
}

fn format_generation_failures(failures: &[ScheduledFragmentGenerationFailure]) -> String {
    let details = failures
        .iter()
        .map(|failure| {
            format!(
                "scheduled target `{}` (selection_seed={:#018x}, previous_count={}, previous_failure_count={}, failure_penalty={}, scheduling_score={}) was not constructed after {} deterministic attempts:\n  {}",
                failure.target.stable_id(),
                failure.selection_seed,
                failure.previous_count,
                failure.previous_failure_count,
                failure.failure_penalty,
                failure.scheduling_score,
                failure.attempts.len(),
                failure.attempts.join("\n  ")
            )
        })
        .collect::<Vec<_>>();
    format!(
        "coverage batch construction failed for {} target(s):\n{}",
        failures.len(),
        details.join("\n")
    )
}

/// Require evidence in the concrete composed manifest before reporting a
/// scheduled target as constructed. Return the failed evidence condition so
/// bounded target-generation retries retain a useful rejection reason.
/// Exact opcode targets must occur in the BODY of a compatible emitted slot;
/// shape and relationship targets must have their promised shape in the final
/// packed program. The composer also validates focused-slot semantics, while
/// this check protects the scheduler boundary against accidentally crediting
/// a request intent as coverage.
fn generated_target_manifest_evidence(
    program: &super::ComposedFragmentProgram,
    target: &FragmentCoverageTarget,
) -> Result<(), String> {
    let coverage = match target {
        FragmentCoverageTarget::ScenarioAluOpcode { .. }
        | FragmentCoverageTarget::Opcode { .. }
        | FragmentCoverageTarget::InstructionForm { .. }
        | FragmentCoverageTarget::DataflowRelation { .. } => {
            Some(
                super::FragmentCoverageReport::for_program(program)
                    .map_err(|error| format!("coverage report could not be reconstructed: {error}"))?,
            )
        }
        _ => None,
    };
    let has_shape = |kind: riscv_instruction_types::FragmentKind, variant: &str| {
        program
            .record
            .fragments
            .iter()
            .any(|fragment| fragment.kind == kind && fragment.variant == variant)
    };
    let has_scenario = |scenario: FragmentScenario| {
        let (kind, variant) = scenario.shape();
        has_shape(kind, variant)
    };

    match target {
        FragmentCoverageTarget::Scenario { scenario } => {
            if has_scenario(*scenario) {
                Ok(())
            } else {
                Err(format!("scenario shape {scenario:?} is absent from the composed manifest"))
            }
        }
        FragmentCoverageTarget::ScenarioAluOpcode { scenario, mnemonic } => {
            let (kind, variant) = scenario.shape();
            let coverage = coverage
                .as_ref()
                .ok_or_else(|| "coverage report is unavailable for opcode target evidence".to_owned())?;
            has_focused_target_slot(
                program,
                coverage,
                Some((kind, variant)),
                InstructionRandomSlotFamily::IntegerAlu,
                mnemonic,
            )
        }
        FragmentCoverageTarget::Variant { kind, variant } => {
            if has_shape(*kind, variant) {
                Ok(())
            } else {
                Err(format!("fragment shape {kind:?}/{variant} is absent from the composed manifest"))
            }
        }
        FragmentCoverageTarget::Opcode { family, mnemonic } => {
            let coverage = coverage
                .as_ref()
                .ok_or_else(|| "coverage report is unavailable for opcode target evidence".to_owned())?;
            has_focused_target_slot(
                program,
                coverage,
                None,
                *family,
                mnemonic,
            )
        }
        FragmentCoverageTarget::InstructionForm {
            family,
            mnemonic,
            catalog_form_id,
        } => {
            let coverage = coverage
                .as_ref()
                .ok_or_else(|| {
                    "coverage report is unavailable for instruction-form target evidence".to_owned()
                })?;
            has_exact_catalog_form_emission(coverage, mnemonic, catalog_form_id)?;
            has_focused_target_slot(program, coverage, None, *family, mnemonic)
        }
        FragmentCoverageTarget::DataflowRelation { goal, opcode } => {
            let coverage = coverage
                .as_ref()
                .ok_or_else(|| {
                    "coverage report is unavailable for dataflow target evidence".to_owned()
                })?;
            if has_dataflow_relation_evidence(coverage, *goal, opcode.as_deref()) {
                Ok(())
            } else {
                Err(format!(
                    "dataflow relation evidence is missing or does not match goal {}{}",
                    relation_goal_id(*goal),
                    opcode
                        .as_deref()
                        .map(|opcode| format!(" for opcode `{opcode}`"))
                        .unwrap_or_default()
                ))
            }
        }
        FragmentCoverageTarget::PeerRoundtrip => {
            if !has_scenario(FragmentScenario::S08) {
                Err("scenario shape S08 is absent from the composed manifest".to_owned())
            } else if !has_peer_roundtrip_evidence(program) {
                Err("S08 peer-roundtrip evidence is absent from the composed manifest".to_owned())
            } else {
                Ok(())
            }
        }
        FragmentCoverageTarget::B4PeerRoundtrip => {
            if !has_scenario(FragmentScenario::B4) {
                Err("scenario shape B4 is absent from the composed manifest".to_owned())
            } else if !has_b4_peer_roundtrip_evidence(program) {
                Err("B4 peer-roundtrip evidence is absent from the composed manifest".to_owned())
            } else {
                Ok(())
            }
        }
    }
}

/// Bind an instruction-form target to the catalog row encoded in its stable
/// target identity. Mnemonic-only slot evidence is insufficient here: the
/// target inventory deliberately distinguishes catalog forms, so successful
/// construction must resolve to the same uniquely attributable form in the
/// reconstructed source report.
fn has_exact_catalog_form_emission(
    coverage: &super::FragmentCoverageReport,
    mnemonic: &str,
    catalog_form_id: &str,
) -> Result<(), String> {
    let Some((form_mnemonic, row_suffix)) = catalog_form_id.rsplit_once("#catalog-row-") else {
        return Err(format!(
            "catalog form ID `{catalog_form_id}` is malformed (expected `MNEMONIC#catalog-row-N`)"
        ));
    };
    let Some(catalog_index) = row_suffix.parse::<usize>().ok() else {
        return Err(format!(
            "catalog form ID `{catalog_form_id}` has an invalid catalog row suffix"
        ));
    };
    if !form_mnemonic.eq_ignore_ascii_case(mnemonic) {
        return Err(format!(
            "catalog form ID `{catalog_form_id}` names `{form_mnemonic}`, but target mnemonic is `{mnemonic}`"
        ));
    }

    let identified_rows = coverage
        .instructions
        .iter()
        .filter(|instruction| {
            instruction.catalogued
                && instruction.mnemonic.eq_ignore_ascii_case(mnemonic)
                && instruction.catalog_index == Some(catalog_index)
        })
        .collect::<Vec<_>>();
    if identified_rows.is_empty() {
        return Err(format!(
            "catalog row {catalog_index} for `{mnemonic}` is absent from the reconstructed coverage report"
        ));
    }
    let supported_rows = identified_rows
        .iter()
        .filter(|instruction| instruction.supported_by_request == Some(true))
        .collect::<Vec<_>>();
    if supported_rows.is_empty() {
        let status = identified_rows
            .iter()
            .map(|instruction| format!("{:?}", instruction.supported_by_request))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "catalog row {catalog_index} for `{mnemonic}` is not supported by the request (reported status: {status})"
        ));
    }
    let emitted_rows = supported_rows
        .iter()
        .filter(|instruction| instruction.emitted_source_count > 0)
        .count();
    if emitted_rows != 1 {
        let source_occurrences = supported_rows
            .iter()
            .map(|instruction| instruction.emitted_source_count)
            .collect::<Vec<_>>();
        return Err(format!(
            "catalog row {catalog_index} for `{mnemonic}` has {emitted_rows} supported catalog entries with emitted source evidence (source occurrence counts: {source_occurrences:?}); expected one unique emitted row"
        ));
    }
    Ok(())
}

/// Confirm an exact opcode from the persisted Scene/Slot target range and its
/// focused-target provenance. Ordinary BODY mnemonic counts include fixed
/// scenario instructions and cannot establish that the scheduler's selected
/// slot actually emitted the requested opcode.
fn has_focused_target_slot(
    program: &super::ComposedFragmentProgram,
    coverage: &super::FragmentCoverageReport,
    required_shape: Option<(riscv_instruction_types::FragmentKind, &str)>,
    family: InstructionRandomSlotFamily,
    mnemonic: &str,
) -> Result<(), String> {
    let family_name = match family {
        InstructionRandomSlotFamily::IntegerAlu => "IntegerAlu",
        InstructionRandomSlotFamily::OrdinaryAmo => "OrdinaryAmo",
        InstructionRandomSlotFamily::ScalarMemory => "ScalarMemory",
        InstructionRandomSlotFamily::FpArithmetic => "FpArithmetic",
        InstructionRandomSlotFamily::VectorArithmetic => "VectorArithmetic",
        InstructionRandomSlotFamily::ConditionalBranch => "ConditionalBranch",
    };
    let Some(candidate) = coverage
        .target_slot_coverage
        .candidate_mnemonic_matches
        .iter()
        .find(|candidate| {
            candidate.family == family_name && candidate.mnemonic.eq_ignore_ascii_case(mnemonic)
        })
    else {
        return Err(format!(
            "target-slot candidate row for family `{family_name}` and mnemonic `{mnemonic}` is missing"
        ));
    };
    if candidate.candidate_matching_source_occurrences == 0 {
        return Err(format!(
            "target-slot candidate row for family `{family_name}` and mnemonic `{mnemonic}` has zero candidate matching source occurrences"
        ));
    }
    if family == InstructionRandomSlotFamily::IntegerAlu
        && candidate.random_body_source_occurrences == 0
    {
        return Err(format!(
            "target-slot candidate row for family `{family_name}` and mnemonic `{mnemonic}` has zero randomized BODY source occurrences"
        ));
    }
    let fragments = program
        .record
        .fragments
        .iter()
        .filter(|fragment| {
            required_shape
                .is_none_or(|(kind, variant)| fragment.kind == kind && fragment.variant == variant)
        })
        .collect::<Vec<_>>();
    if fragments.is_empty() {
        let shape = required_shape
            .map(|(kind, variant)| format!("{kind:?}/{variant}"))
            .unwrap_or_else(|| "any shape".to_owned());
        return Err(format!(
            "no composed fragment with required {shape} contains target slot `{family_name}` for `{mnemonic}`"
        ));
    }

    let mut best_failure: Option<(u8, String)> = None;
    for fragment in fragments {
        let Some(scene_json) = fragment.scene_ir_json.as_deref() else {
            let reason = format!(
                "Scene metadata is missing for fragment {}/{}, so target slot `{family_name}` for `{mnemonic}` cannot be checked",
                fragment.kind.as_str(), fragment.variant
            );
            if best_failure.is_none() {
                best_failure = Some((0, reason));
            }
            continue;
        };
        let scene = match serde_json::from_str::<serde_json::Value>(scene_json) {
            Ok(scene) => scene,
            Err(error) => {
                let reason = format!(
                    "Scene metadata for fragment {}/{} cannot be parsed ({error}), so target slot `{family_name}` for `{mnemonic}` cannot be checked",
                    fragment.kind.as_str(), fragment.variant
                );
                if best_failure.is_none() {
                    best_failure = Some((0, reason));
                }
                continue;
            }
        };
        let (Some(target_slots), Some(dataflow_sites)) = (
            scene
                .get("target_slots")
                .and_then(serde_json::Value::as_array),
            scene
                .get("dataflow_sites")
                .and_then(serde_json::Value::as_array),
        ) else {
            let reason = format!(
                "Scene metadata for fragment {}/{} is missing `target_slots` or `dataflow_sites`",
                fragment.kind.as_str(), fragment.variant
            );
            if best_failure.is_none() {
                best_failure = Some((0, reason));
            }
            continue;
        };

        let mut focused_harts = BTreeSet::new();
        let mut matching_target_site = false;
        let mut matching_site_in_body = false;
        let mut target_site_outside_body = false;
        let mut malformed_location = false;
        let mut missing_focused_role = false;
        for slot in target_slots {
            if slot.get("family").and_then(serde_json::Value::as_str) != Some(family_name) {
                continue;
            }
            let Some(sites) = slot.get("sites").and_then(serde_json::Value::as_array) else {
                malformed_location = true;
                continue;
            };
            for site in sites {
                if !site
                    .get("mnemonic")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|candidate| candidate.eq_ignore_ascii_case(mnemonic))
                {
                    continue;
                }
                matching_target_site = true;
                let (Some(hart), Some(ordinal)) = (
                    slot.get("hart_id").and_then(serde_json::Value::as_u64),
                    site.get("ordinal").and_then(serde_json::Value::as_u64),
                ) else {
                    malformed_location = true;
                    continue;
                };
                let Some(seal) = fragment.seals.get(hart as usize) else {
                    malformed_location = true;
                    continue;
                };
                let ordinal = ordinal as usize;
                if ordinal < seal.body_start || ordinal >= seal.body_end {
                    target_site_outside_body = true;
                    continue;
                }
                matching_site_in_body = true;
                // Integer-ALU coverage is specifically a randomized BODY
                // operation. Other exact-target families (FP/Vector capsules,
                // scalar memory and closed branches) use RequiredStep for the
                // focused operation but still carry the typed target slot.
                if family == InstructionRandomSlotFamily::IntegerAlu
                    && site
                        .get("instruction_role")
                        .and_then(serde_json::Value::as_str)
                        != Some("RANDOM_BODY")
                {
                    missing_focused_role = true;
                    continue;
                }
                let is_focused = dataflow_sites.iter().any(|entry| {
                    entry.get("hart_id").and_then(serde_json::Value::as_u64) == Some(hart)
                        && entry.get("ordinal").and_then(serde_json::Value::as_u64)
                            == Some(ordinal as u64)
                        && entry
                            .get("mnemonic")
                            .and_then(serde_json::Value::as_str)
                            .is_some_and(|candidate| candidate.eq_ignore_ascii_case(mnemonic))
                        && entry
                            .get("roles")
                            .and_then(serde_json::Value::as_array)
                            .is_some_and(|roles| {
                                roles
                                    .iter()
                                    .any(|role| role.as_str() == Some("FocusedTarget"))
                            })
                });
                if is_focused {
                    focused_harts.insert(hart);
                } else {
                    missing_focused_role = true;
                }
            }
        }
        // The focused request is paired: both harts must contain the exact
        // selected target in the matching builder slot.
        if focused_harts.contains(&0) && focused_harts.contains(&1) {
            return Ok(());
        }

        let (rank, reason) = if !matching_target_site {
            (
                1,
                format!(
                    "target slot metadata has no `{family_name}` site for mnemonic `{mnemonic}` in fragment {}/{}",
                    fragment.kind.as_str(), fragment.variant
                ),
            )
        } else if !matching_site_in_body {
            let reason = if malformed_location {
                format!(
                    "target slot metadata for `{family_name}`/`{mnemonic}` in fragment {}/{} lacks a valid hart, ordinal, or seal",
                    fragment.kind.as_str(), fragment.variant
                )
            } else if target_site_outside_body {
                format!(
                    "target `{mnemonic}` in slot `{family_name}` is outside the sealed BODY range in fragment {}/{}",
                    fragment.kind.as_str(), fragment.variant
                )
            } else {
                format!(
                    "target slot `{family_name}` for `{mnemonic}` has no site inside the sealed BODY in fragment {}/{}",
                    fragment.kind.as_str(), fragment.variant
                )
            };
            (2, reason)
        } else if focused_harts.is_empty() && missing_focused_role {
            (
                3,
                format!(
                    "BODY target `{mnemonic}` in slot `{family_name}` is not tagged `RANDOM_BODY` and/or lacks the `FocusedTarget` dataflow role in fragment {}/{}",
                    fragment.kind.as_str(), fragment.variant
                ),
            )
        } else {
            (
                4,
                format!(
                    "paired focused target harts for `{mnemonic}` in slot `{family_name}` are {focused_harts:?}; expected both hart 0 and hart 1{}",
                    if missing_focused_role {
                        " (at least one BODY site also lacks the `FocusedTarget` dataflow role)"
                    } else {
                        ""
                    }
                ),
            )
        };
        if best_failure
            .as_ref()
            .is_none_or(|(best_rank, _)| rank > *best_rank)
        {
            best_failure = Some((rank, reason));
        }
    }

    Err(best_failure.map(|(_, reason)| reason).unwrap_or_else(|| {
        format!("no paired focused target slot evidence for `{family_name}`/`{mnemonic}`")
    }))
}

/// Reuse the record-based coverage reconstruction, which validates relation
/// annotations against instruction/access manifests instead of trusting the
/// request focus or the shape name alone.
fn has_dataflow_relation_evidence(
    coverage: &super::FragmentCoverageReport,
    goal: DataflowRelationGoal,
    opcode: Option<&str>,
) -> bool {
    let (kind, variant) = goal.required_shape();
    let relations = &coverage.dataflow_relation_coverage;
    if relations.requested_dataflow_goal.as_deref() != Some(relation_goal_id(goal)) {
        return false;
    }
    match goal {
        DataflowRelationGoal::AddressLate | DataflowRelationGoal::DataLate => {
            let Some(opcode) = opcode else {
                return false;
            };
            let expected_goal = relation_goal_id(goal);
            relations.materialized_memory_targets.iter().any(|target| {
                target.kind == kind
                    && target.variant == variant
                    && target.goal == expected_goal
                    && target.target_mnemonic.eq_ignore_ascii_case(opcode)
                    && target.hart_relations.len() == 2
                    && target
                        .hart_relations
                        .iter()
                        .map(|relation| relation.hart_id)
                        .collect::<BTreeSet<_>>()
                        == BTreeSet::from([0, 1])
            })
        }
        DataflowRelationGoal::WidthStateTransition => {
            let Some(opcode) = opcode else {
                return false;
            };
            relations.materialized_width_targets.iter().any(|target| {
                target.kind == kind
                    && target.variant == variant
                    && target.target_mnemonic.eq_ignore_ascii_case(opcode)
                    && target.hart_relations.len() == 2
                    && target
                        .hart_relations
                        .iter()
                        .map(|relation| relation.hart_id)
                        .collect::<BTreeSet<_>>()
                        == BTreeSet::from([0, 1])
            })
        }
        DataflowRelationGoal::WriteAfterWrite => {
            relations.requested_register_waw_goal_materialized == Some(true)
                && relations
                    .materialized_register_waw_targets
                    .iter()
                    .any(|target| {
                        target.kind == kind
                            && target.variant == variant
                            && target.hart_relations.len() == 2
                            && target
                                .hart_relations
                                .iter()
                                .map(|relation| relation.hart_id)
                                .collect::<BTreeSet<_>>()
                                == BTreeSet::from([0, 1])
                            && target.hart_relations.iter().all(|relation| {
                                relation.register_number != 0
                                    && relation.older_write_ordinal < relation.younger_write_ordinal
                                    && relation.younger_write_ordinal < relation.consumer_ordinal
                                    && relation.older_write_version < relation.younger_write_version
                                    && relation.older_write_version.checked_add(1)
                                        == Some(relation.younger_write_version)
                                    && relation.consumer_source_register == relation.register_number
                                    && relation.consumer_source_version
                                        == relation.younger_write_version
                                    && !relation.older_write_mnemonic.is_empty()
                                    && !relation.younger_write_mnemonic.is_empty()
                                    && !relation.consumer_mnemonic.is_empty()
                            })
                    })
        }
        DataflowRelationGoal::Chain
        | DataflowRelationGoal::FanIn
        | DataflowRelationGoal::FanOut => {
            let edges = relations
                .materialized_relation_sites
                .iter()
                .filter(|edge| {
                    edge.kind == kind
                        && edge.variant == variant
                        && edge.left_hart_id == edge.right_hart_id
                        && edge.left_stage_id.as_deref() == Some("integer-dataflow")
                        && edge.right_stage_id.as_deref() == Some("integer-dataflow")
                        && has_role(&edge.left_role, "Producer")
                        && has_role(&edge.right_role, "Consumer")
                        && edge.left_ordinal < edge.right_ordinal
                })
                .collect::<Vec<_>>();
            match goal {
                DataflowRelationGoal::Chain => !edges.is_empty(),
                DataflowRelationGoal::FanIn => edges.iter().any(|consumer| {
                    edges
                        .iter()
                        .filter(|producer| {
                            producer.instance_id == consumer.instance_id
                                && producer.right_hart_id == consumer.right_hart_id
                                && producer.right_ordinal == consumer.right_ordinal
                        })
                        .map(|producer| (producer.left_hart_id, producer.left_ordinal))
                        .collect::<BTreeSet<_>>()
                        .len()
                        >= 2
                }),
                DataflowRelationGoal::FanOut => edges.iter().any(|producer| {
                    edges
                        .iter()
                        .filter(|consumer| {
                            consumer.instance_id == producer.instance_id
                                && consumer.left_hart_id == producer.left_hart_id
                                && consumer.left_ordinal == producer.left_ordinal
                        })
                        .map(|consumer| (consumer.right_hart_id, consumer.right_ordinal))
                        .collect::<BTreeSet<_>>()
                        .len()
                        >= 2
                }),
                _ => false,
            }
        }
    }
}

fn has_role(roles: &str, expected: &str) -> bool {
    roles.split('+').any(|role| role == expected)
}

/// The S08 target is a real two-way protocol, not just the warm-handoff shape.
/// The composer emits and validates these executable plans only after checking
/// each cross-hart consumer and its response-store dependency against the
/// sealed source streams.
fn has_peer_roundtrip_evidence(program: &super::ComposedFragmentProgram) -> bool {
    use riscv_instruction_types::FragmentKind;

    program.record.fragments.iter().any(|fragment| {
        if fragment.kind != FragmentKind::OrderedShared || fragment.variant != "warm-handoff" {
            return false;
        }
        let Some(scene_json) = fragment.scene_ir_json.as_deref() else {
            return false;
        };
        let Ok(scene) = serde_json::from_str::<serde_json::Value>(scene_json) else {
            return false;
        };
        let Some(plans) = scene
            .get("executable_slot_plans")
            .and_then(serde_json::Value::as_array)
        else {
            return false;
        };
        let has_plan = |kind: &str, id: &str| {
            plans.iter().any(|plan| {
                plan.get("slot_kind").and_then(serde_json::Value::as_str) == Some(kind)
                    && plan
                        .get("contract")
                        .and_then(|contract| contract.get("id"))
                        .and_then(serde_json::Value::as_str)
                        == Some(id)
            })
        };
        has_plan("PeerPayloadConsumer", "scene.peer-payload.binary-consumer")
            && has_plan(
                "WarmHandoffProducer",
                "scene.warm-handoff.warm-read-producer",
            )
            && has_plan("OrderedProtocol", "scene.ordered-shared.payload-protocol")
    })
}

/// B4's bidirectional snapshot uses two request payloads and two responses.
/// Its scene composer validates every peer load/consumer/store edge before
/// materializing these executable plans, so require the B4-specific plans
/// rather than crediting the shared scenario name alone.
fn has_b4_peer_roundtrip_evidence(program: &super::ComposedFragmentProgram) -> bool {
    use riscv_instruction_types::FragmentKind;

    program.record.fragments.iter().any(|fragment| {
        if fragment.kind != FragmentKind::OrderedShared
            || fragment.variant != "bidirectional-snapshot"
        {
            return false;
        }
        let Some(scene_json) = fragment.scene_ir_json.as_deref() else {
            return false;
        };
        let Ok(scene) = serde_json::from_str::<serde_json::Value>(scene_json) else {
            return false;
        };
        let Some(plans) = scene
            .get("executable_slot_plans")
            .and_then(serde_json::Value::as_array)
        else {
            return false;
        };
        let has_plan = |kind: &str, id: &str| {
            plans.iter().any(|plan| {
                plan.get("slot_kind").and_then(serde_json::Value::as_str) == Some(kind)
                    && plan
                        .get("contract")
                        .and_then(|contract| contract.get("id"))
                        .and_then(serde_json::Value::as_str)
                        == Some(id)
            })
        };
        has_plan("PeerPayloadConsumer", "scene.peer-payload.binary-consumer")
            && has_plan("OrderedProtocol", "scene.ordered-shared.payload-protocol")
    })
}

fn peer_payload_consumer_candidates<'a>(
    request: &'a FragmentProgramRequest,
    opcode_weights: &'a BTreeMap<String, f64>,
) -> impl Iterator<Item = &'a str> + 'a {
    request
        .alu_ops
        .iter()
        .map(String::as_str)
        .filter(|mnemonic| request.supports_instruction(mnemonic))
        .filter(|mnemonic| {
            matches!(
                super::spec::integer_alu_shape(mnemonic, request.xlen),
                Some(super::spec::IntegerAluShape::Binary)
            )
        })
        .filter(|mnemonic| opcode_weights.get(*mnemonic).copied().unwrap_or(1.0) > 0.0)
}

fn unfocused_request(request: &FragmentProgramRequest) -> FragmentProgramRequest {
    let mut base = request.clone();
    base.focus_variant = None;
    base.focus_alu_opcode = None;
    base.focus_amo_opcode = None;
    base.focus_memory_opcode = None;
    base.focus_fp_opcode = None;
    base.focus_vector_opcode = None;
    base.focus_branch_opcode = None;
    base.focus_dataflow_relation = None;
    base
}

fn focus_request(
    request: &FragmentProgramRequest,
    target: &FragmentCoverageTarget,
) -> Result<FragmentProgramRequest, String> {
    let mut focused = unfocused_request(request);
    match target {
        FragmentCoverageTarget::Scenario { scenario } => {
            focused
                .focus_scenario(*scenario)
                .map_err(|error| error.to_string())?;
        }
        FragmentCoverageTarget::ScenarioAluOpcode { scenario, mnemonic } => {
            focused
                .focus_scenario(*scenario)
                .map_err(|error| error.to_string())?;
            focused.focus_alu_opcode = Some(mnemonic.clone());
        }
        FragmentCoverageTarget::Variant { kind, variant } => {
            focused.focus_variant = Some(format!("{}::{variant}", kind.as_str()));
        }
        FragmentCoverageTarget::Opcode { family, mnemonic } => match family {
            InstructionRandomSlotFamily::IntegerAlu => {
                focused.focus_alu_opcode = Some(mnemonic.clone())
            }
            InstructionRandomSlotFamily::OrdinaryAmo => {
                focused.focus_amo_opcode = Some(mnemonic.clone())
            }
            InstructionRandomSlotFamily::ScalarMemory => {
                focused.focus_memory_opcode = Some(mnemonic.clone())
            }
            InstructionRandomSlotFamily::FpArithmetic => {
                focused.focus_fp_opcode = Some(mnemonic.clone())
            }
            InstructionRandomSlotFamily::VectorArithmetic => {
                focused.focus_vector_opcode = Some(mnemonic.clone())
            }
            InstructionRandomSlotFamily::ConditionalBranch => {
                focused.focus_branch_opcode = Some(mnemonic.clone())
            }
        },
        FragmentCoverageTarget::InstructionForm {
            family, mnemonic, ..
        } => match family {
            InstructionRandomSlotFamily::IntegerAlu => {
                focused.focus_alu_opcode = Some(mnemonic.clone())
            }
            InstructionRandomSlotFamily::OrdinaryAmo => {
                focused.focus_amo_opcode = Some(mnemonic.clone())
            }
            InstructionRandomSlotFamily::ScalarMemory => {
                focused.focus_memory_opcode = Some(mnemonic.clone())
            }
            InstructionRandomSlotFamily::FpArithmetic => {
                focused.focus_fp_opcode = Some(mnemonic.clone())
            }
            InstructionRandomSlotFamily::VectorArithmetic => {
                focused.focus_vector_opcode = Some(mnemonic.clone())
            }
            InstructionRandomSlotFamily::ConditionalBranch => {
                focused.focus_branch_opcode = Some(mnemonic.clone())
            }
        },
        FragmentCoverageTarget::DataflowRelation { goal, opcode } => {
            focused.focus_dataflow_relation = Some(*goal);
            match goal {
                DataflowRelationGoal::WidthStateTransition => {
                    focused.focus_alu_opcode = opcode.clone();
                }
                _ => focused.focus_memory_opcode = opcode.clone(),
            }
        }
        FragmentCoverageTarget::PeerRoundtrip => {
            focused
                .focus_scenario(FragmentScenario::S08)
                .map_err(|error| error.to_string())?;
        }
        FragmentCoverageTarget::B4PeerRoundtrip => {
            focused
                .focus_scenario(FragmentScenario::B4)
                .map_err(|error| error.to_string())?;
        }
    }
    focused.validate()?;
    Ok(focused)
}

fn relation_request(
    base: &FragmentProgramRequest,
    goal: DataflowRelationGoal,
    opcode: Option<&str>,
) -> Option<FragmentProgramRequest> {
    // These builders instantiate an ordinary recurrence slot in addition to
    // the requested relationship. A request containing only source-free
    // constructors (for example `lui`) passes the general ISA validation but
    // cannot build that slot: its LeftInput contract needs an operation that
    // consumes the preceding GPR version. Do not advertise relation targets
    // that are certain to fail during composition.
    if matches!(
        goal,
        DataflowRelationGoal::Chain
            | DataflowRelationGoal::WriteAfterWrite
            | DataflowRelationGoal::AddressLate
    ) && !has_left_input_alu_candidate(base)
    {
        return None;
    }

    let mut candidate = unfocused_request(base);
    candidate.focus_dataflow_relation = Some(goal);
    match goal {
        DataflowRelationGoal::WidthStateTransition => {
            candidate.focus_alu_opcode = opcode.map(str::to_string);
        }
        _ => candidate.focus_memory_opcode = opcode.map(str::to_string),
    }
    candidate.validate().ok().map(|()| candidate)
}

fn has_left_input_alu_candidate(request: &FragmentProgramRequest) -> bool {
    request.alu_ops.iter().any(|mnemonic| {
        if !request.supports_instruction(mnemonic) {
            return false;
        }
        let shape = super::spec::integer_alu_shape(mnemonic, request.xlen).or_else(|| {
            super::spec::randomized_focused_integer_alu_shape(mnemonic, request.xlen)
                .map(|shape| shape.dataflow)
        });
        !matches!(
            shape,
            None | Some(super::spec::IntegerAluShape::ImmediateOnly { .. })
        )
    })
}

/// Carry forward pre-form-level feedback when a unique instruction form was
/// previously counted by its older family+mnemonic target key.
fn effective_target_count(
    snapshot: &FragmentCoverageSnapshot,
    target: &FragmentCoverageTarget,
) -> u64 {
    snapshot
        .count(target)
        .max(legacy_opcode_feedback_key(target).map_or(0, |legacy| snapshot.count(&legacy)))
}

/// Carry forward failure feedback from the pre-form-level key in the same way
/// as successful coverage, without merging either quantity into the other.
fn effective_target_failure_count(
    snapshot: &FragmentCoverageSnapshot,
    target: &FragmentCoverageTarget,
) -> u64 {
    snapshot
        .failure_count(target)
        .max(legacy_opcode_feedback_key(target).map_or(0, |legacy| snapshot.failure_count(&legacy)))
}

/// Legacy family+mnemonic feedback key used as a fallback for newer exact
/// catalog-form targets. Keep this mapping shared by score lookup and feedback
/// cleanup so an observed success cannot leave a stale inherited failure.
fn legacy_opcode_feedback_key(target: &FragmentCoverageTarget) -> Option<FragmentCoverageTarget> {
    match target {
        FragmentCoverageTarget::InstructionForm {
            family, mnemonic, ..
        } => Some(FragmentCoverageTarget::Opcode {
            family: *family,
            mnemonic: mnemonic.clone(),
        }),
        _ => None,
    }
}

/// Convert a consecutive failure streak to a small bounded priority penalty.
/// Capping prevents a failure streak from turning into a blacklist; the
/// minimum-score selector may still defer the target until scores change.
fn failure_penalty_for(failure_count: u64) -> u64 {
    failure_count.min(MAX_TARGET_FAILURE_PENALTY)
}

/// Scheduling-only strata derived from the target's actual emitter family.
/// Eligibility is still exclusively derived by `available_targets` from the
/// request's XLEN, extensions, platform profile, and constructible slot
/// metadata. Relation goals have separate lanes so many address/data opcodes
/// cannot crowd out the smaller dependency-shape targets.
fn coverage_target_stratum(target: &FragmentCoverageTarget) -> usize {
    match target {
        FragmentCoverageTarget::Scenario { .. }
        | FragmentCoverageTarget::Variant { .. }
        | FragmentCoverageTarget::PeerRoundtrip
        | FragmentCoverageTarget::B4PeerRoundtrip => 0,
        FragmentCoverageTarget::ScenarioAluOpcode { .. } => 1,
        FragmentCoverageTarget::Opcode { family, .. }
        | FragmentCoverageTarget::InstructionForm { family, .. } => match family {
            InstructionRandomSlotFamily::IntegerAlu => 1,
            InstructionRandomSlotFamily::OrdinaryAmo => 2,
            InstructionRandomSlotFamily::ScalarMemory => 3,
            InstructionRandomSlotFamily::FpArithmetic => 4,
            InstructionRandomSlotFamily::VectorArithmetic => 5,
            InstructionRandomSlotFamily::ConditionalBranch => 6,
        },
        FragmentCoverageTarget::DataflowRelation { goal, .. } => match goal {
            DataflowRelationGoal::Chain => 7,
            DataflowRelationGoal::FanIn => 8,
            DataflowRelationGoal::FanOut => 9,
            DataflowRelationGoal::WriteAfterWrite => 10,
            DataflowRelationGoal::AddressLate => 11,
            DataflowRelationGoal::DataLate => 12,
            DataflowRelationGoal::WidthStateTransition => 13,
        },
    }
}

/// Map each catalog-proven semantic-alias component to its lowest source row.
/// Missing relation metadata leaves each catalog form with its own identity.
fn catalog_semantic_alias_representatives(
    entries: &[super::FragmentInstructionGenerationCatalogEntry],
) -> BTreeMap<usize, usize> {
    let mut neighbors = BTreeMap::<usize, BTreeSet<usize>>::new();
    for entry in entries {
        for catalog_index in &entry.catalog_indices {
            neighbors.entry(*catalog_index).or_default();
            if let Some(aliases) = entry.metadata.semantic_alias_catalog_indices.as_ref() {
                for alias in aliases {
                    neighbors.entry(*catalog_index).or_default().insert(*alias);
                    neighbors.entry(*alias).or_default().insert(*catalog_index);
                }
            }
        }
    }

    let mut representatives = BTreeMap::new();
    let mut visited = BTreeSet::new();
    for start in neighbors.keys().copied() {
        if !visited.insert(start) {
            continue;
        }
        let mut component = vec![start];
        let mut pending = vec![start];
        while let Some(current) = pending.pop() {
            if let Some(adjacent) = neighbors.get(&current) {
                for neighbor in adjacent {
                    if visited.insert(*neighbor) {
                        component.push(*neighbor);
                        pending.push(*neighbor);
                    }
                }
            }
        }
        let representative = component.iter().copied().min().unwrap_or(start);
        for catalog_index in component {
            representatives.insert(catalog_index, representative);
        }
    }
    representatives
}

fn fragment_kind_from_id(value: &str) -> Option<riscv_instruction_types::FragmentKind> {
    use riscv_instruction_types::FragmentKind;

    match value {
        "REG" => Some(FragmentKind::Reg),
        "PRIVATE_MEM" => Some(FragmentKind::PrivateMem),
        "SHARED_READ" => Some(FragmentKind::SharedRead),
        "STABLE_UPDATE" => Some(FragmentKind::StableUpdate),
        "ORDERED_SHARED" => Some(FragmentKind::OrderedShared),
        _ => None,
    }
}

fn slot_family_from_id(value: &str) -> Option<InstructionRandomSlotFamily> {
    match value {
        "integer_alu" => Some(InstructionRandomSlotFamily::IntegerAlu),
        "ordinary_amo" => Some(InstructionRandomSlotFamily::OrdinaryAmo),
        "scalar_memory" => Some(InstructionRandomSlotFamily::ScalarMemory),
        "fp_arithmetic" => Some(InstructionRandomSlotFamily::FpArithmetic),
        "vector_arithmetic" => Some(InstructionRandomSlotFamily::VectorArithmetic),
        "conditional_branch" => Some(InstructionRandomSlotFamily::ConditionalBranch),
        _ => None,
    }
}

const fn slot_shape(family: InstructionRandomSlotFamily) -> &'static str {
    match family {
        InstructionRandomSlotFamily::IntegerAlu => "register-chain",
        InstructionRandomSlotFamily::OrdinaryAmo | InstructionRandomSlotFamily::ScalarMemory => {
            "private-memory-mix"
        }
        InstructionRandomSlotFamily::FpArithmetic => "fp-rounding",
        InstructionRandomSlotFamily::VectorArithmetic => "vector-frozen",
        InstructionRandomSlotFamily::ConditionalBranch => "dependent-branch",
    }
}

const fn slot_family_id(family: InstructionRandomSlotFamily) -> &'static str {
    match family {
        InstructionRandomSlotFamily::IntegerAlu => "integer_alu",
        InstructionRandomSlotFamily::OrdinaryAmo => "ordinary_amo",
        InstructionRandomSlotFamily::ScalarMemory => "scalar_memory",
        InstructionRandomSlotFamily::FpArithmetic => "fp_arithmetic",
        InstructionRandomSlotFamily::VectorArithmetic => "vector_arithmetic",
        InstructionRandomSlotFamily::ConditionalBranch => "conditional_branch",
    }
}

const fn relation_goal_id(goal: DataflowRelationGoal) -> &'static str {
    match goal {
        DataflowRelationGoal::Chain => "chain",
        DataflowRelationGoal::FanIn => "fan_in",
        DataflowRelationGoal::FanOut => "fan_out",
        DataflowRelationGoal::WriteAfterWrite => "write_after_write",
        DataflowRelationGoal::AddressLate => "address_late",
        DataflowRelationGoal::DataLate => "data_late",
        DataflowRelationGoal::WidthStateTransition => "width_state_transition",
    }
}
