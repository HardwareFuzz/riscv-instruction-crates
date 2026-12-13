//! Request-derived visibility into implemented, supported, and emitted
//! paired-fragment shapes.
//!
//! The support domain is computed by the same XLEN, extension, platform,
//! observation, width, layout, and weight checks used by generation. This
//! module reports that domain; it does not maintain a second architecture
//! allowlist.

use std::collections::{BTreeMap, BTreeSet};

use riscv_instruction_types::{
    AsmDecodeWithContext, FragmentKind, FragmentPlanRecord, IsaDecodeContext, RegisterBank,
    RuntimeMemoryAccess, RuntimeOperandAccess, RuntimeOperandUsage, XLen,
};
use serde::{Deserialize, Serialize};

use super::composer::{
    ComposedFragmentProgram, FragmentMnemonicCoverage, fragment_source_mnemonic_coverage,
};
use super::kinds::{selectable_variants_for_request, variant_shapes};
use super::scenarios::FragmentScenario;
use super::scenario_slots::{
    FragmentScenarioSlotPolicyCoverage, build_coverage as build_scenario_slot_policy_coverage,
};
use super::spec::{
    DataflowRelationGoal, FragmentProgramRequest, FragmentRandomization, FragmentSpec,
    focused_integer_alu_shape, randomized_focused_integer_alu_shape,
    width_state_transition_input_witness,
};
use crate::RiscvInstruction;
use crate::catalog_audit::checked_in_extension_catalog;
use crate::instruction_policy::{
    InstructionPolicyCsrAccessPolicy, InstructionPolicyCsrTargetPolicy,
    InstructionPolicyCsrTargetStatusCount, InstructionPolicyEncodingIdentityCount,
    InstructionPolicyEncodingIdentityStatus, InstructionPolicyFamily,
    InstructionPolicyInventory, InstructionPolicyInventoryRow, InstructionPolicyStatus,
    InstructionPolicyStatusCount,
};
use crate::march_util::InstructionMetadataLookup;

/// Remove caller target focus while retaining the architecture, extension,
/// platform, and resource facts used to derive the full supported domain.
/// Focus controls which supported items are sampled; it must not make other
/// supported scenes disappear from inventory reports.
fn unfocused_request(request: &FragmentProgramRequest) -> FragmentProgramRequest {
    let mut request = request.clone();
    request.focus_variant = None;
    request.focus_alu_opcode = None;
    request.focus_amo_opcode = None;
    request.focus_memory_opcode = None;
    request.focus_fp_opcode = None;
    request.focus_vector_opcode = None;
    request.focus_dataflow_relation = None;
    request.focus_branch_opcode = None;
    request
}

/// One source mnemonic in the architecture-supported or actually emitted
/// instruction domain. `supported_by_request` is `None` for assembler
/// pseudo-operations and other source mnemonics absent from the ISA catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentInstructionCoverage {
    pub mnemonic: String,
    pub catalogued: bool,
    /// Stable row identity in the pinned Unified DB-derived instruction catalog.
    /// `None` means this row only describes source text that could not be
    /// mapped back to a catalog record.
    #[serde(default)]
    pub catalog_index: Option<usize>,
    /// Primary owner for this XLEN, separate from additional required
    /// extensions. Extension-level reports count each catalog form once under
    /// this owner and expose the full requirement list here.
    #[serde(default)]
    pub primary_extension: Option<String>,
    #[serde(default)]
    pub required_extensions: Vec<String>,
    /// True only when this exact mnemonic was named as an opcode focus in the
    /// request. This is explicit target selection evidence, not proof that a
    /// randomized occurrence was emitted or retired.
    #[serde(default)]
    pub explicitly_focused_target: bool,
    pub supported_by_request: Option<bool>,
    /// Whether this mnemonic is in the request's XLEN/extension-derived ALU
    /// domain and at least one currently enabled shape has a certified slot
    /// capable of emitting it. This describes slot eligibility, not selection
    /// in a particular generated program.
    #[serde(default)]
    pub eligible_random_alu_slot: bool,
    /// Whether the exact ordinary AMO form is available in an enabled private
    /// memory scene under the request's ISA and PMA width facts.
    #[serde(default)]
    pub eligible_random_amo_slot: bool,
    /// Whether this scalar load/store has a certified private-memory emission
    /// slot at its exact natural width under the active profile.
    #[serde(default)]
    pub eligible_random_memory_slot: bool,
    /// Whether this exact conditional-branch form can be bound to one of the
    /// request's closed local-forward branch slots. This is separate from
    /// ordinary ISA support and from generic control-flow modeling.
    #[serde(default)]
    pub eligible_random_branch_slot: bool,
    /// Whether this arithmetic form can be selected by the
    /// randomized operation point in the `fp-rounding` capsule.
    #[serde(default)]
    pub eligible_random_fp_slot: bool,
    /// Whether this supported vector integer arithmetic form can be selected
    /// by the randomized operation point in the `vector-frozen` capsule.
    #[serde(default)]
    pub eligible_random_vector_slot: bool,
    /// Request-derived disposition for each implemented randomized slot
    /// family. A blocked row explains which request fact or current slot
    /// shape prevents this catalog form from being emitted. This is diagnostic
    /// metadata only; it does not add a generation allow/deny list.
    #[serde(default)]
    pub random_slot_eligibility: Vec<InstructionRandomSlotEligibility>,
    /// Provisional status inferred from the embedded catalog metadata and the
    /// active request. `None` only for uncatalogued assembler source mnemonics.
    pub policy_status: Option<InstructionPolicyStatus>,
    /// Metadata-derived explanation for the provisional status.
    pub policy_reason: Option<String>,
    /// Direct CSR address binding, when this catalog row has CSR effects.
    /// Concrete targets are described separately by the report's CSR policy
    /// table; older serialized reports deserialize this as `None`.
    #[serde(default)]
    pub csr_access_policy: Option<InstructionPolicyCsrAccessPolicy>,
    /// Exact encoding metadata status for the active XLEN. `None` for source
    /// mnemonics that cannot be attributed to a catalog row. This reports
    /// catalog completeness and does not constrain generation.
    #[serde(default)]
    pub encoding_identity_status: Option<InstructionPolicyEncodingIdentityStatus>,
    /// Catalog-derived family, absent only for uncatalogued source mnemonics.
    #[serde(default)]
    pub policy_family: Option<InstructionPolicyFamily>,
    /// Static source-manifest occurrences, including pseudo-instructions.
    /// This is not a retired-instruction count.
    pub emitted_source_count: usize,
    /// Static source sites explicitly attributed to a randomized Scene/Slot
    /// emitter. Fixed instructions in BODY are excluded.
    #[serde(default)]
    pub randomized_body_source_count: usize,
    /// Static source occurrences in sealed BODY ranges. This includes fixed
    /// scenario instructions and randomized instructions, so it must not be
    /// interpreted as randomized or executed coverage.
    #[serde(default)]
    pub body_source_count: usize,
    /// Static source occurrences outside BODY (INIT, shell protocol and DONE).
    #[serde(default)]
    pub outside_body_source_count: usize,
    /// Source occurrences in dynamically installed system-code versions.
    #[serde(default)]
    pub system_code_source_count: usize,
}

/// Eligibility of one catalog form for one existing randomized emission
/// family, including a concrete reason when the current request cannot use it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionRandomSlotEligibility {
    pub slot_family: String,
    pub eligible: bool,
    pub reason: String,
}

/// Coverage for one concrete builder variant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentShapeCoverage {
    /// The handbook identifier when this implementation has one.
    pub scenario: Option<FragmentScenario>,
    pub kind: FragmentKind,
    pub variant: String,
    /// Whether this shape is implemented in the current binary.
    pub implemented: bool,
    /// Whether the request's XLEN, ISA extensions, platform facts, observation
    /// contracts, and resource layout can run the shape. Kind weights do not
    /// affect this property.
    pub supported: bool,
    /// Whether this shape is the request's prioritized first shape. Other
    /// enabled shapes remain eligible as companions after the focus.
    #[serde(default)]
    pub matches_focused_variant: bool,
    /// Whether the shape survives the request's sampling weights and may be
    /// selected as either the focused first fragment or a companion.
    pub enabled_for_sampling: bool,
    /// Number of instances of this shape selected into the persisted plan.
    /// Completed composed plans currently persist only selected instances,
    /// so this equals `emitted_instances`; it is separate to expose the stage
    /// boundary to coverage consumers.
    #[serde(default)]
    pub selected_instances: usize,
    /// Number of instances of this shape present in the composed plan.
    pub emitted_instances: usize,
    /// Runtime execution is not part of a static plan. `None` means that no
    /// per-shape execution observer supplied this count.
    #[serde(default)]
    pub executed_instances: Option<usize>,
}

impl FragmentShapeCoverage {
    /// Whether this implemented shape is supported and survives the request's
    /// sampling weights, making it eligible for selection as the focused shape
    /// or as a companion.
    pub fn eligible_for_sampling(&self) -> bool {
        self.supported && self.enabled_for_sampling
    }
}

/// Provisional policy classification of catalogued mnemonics emitted in a
/// persisted source manifest. Counts are source occurrences, not retired
/// machine instructions; `emitted_mnemonic_count` is the distinct mnemonic
/// count for that status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyEmissionCount {
    pub status: InstructionPolicyStatus,
    pub emitted_mnemonic_count: usize,
    pub emitted_source_count: usize,
}

/// Request-scoped accounting for catalog forms grouped by their primary
/// extension owner for this XLEN. Source counts are static manifest evidence;
/// target-slot counts are candidate matches. This generator report has no
/// Spike/RTL retirement or differential-comparison observer, so those stages
/// remain `None` rather than being inferred from source presence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct InstructionExtensionCoverage {
    pub extension: String,
    /// Version recorded in the pinned extension catalog, not a claim about
    /// the version implemented by a runtime CPU.
    pub catalog_extension_version: Option<String>,
    pub catalog_instruction_records: usize,
    pub request_supported_records: usize,
    pub explicitly_focused_target_records: usize,
    pub randomized_slot_eligible_records: usize,
    pub supported_not_emitted_records: usize,
    pub static_emitted_source_records: usize,
    pub static_emitted_source_occurrences: usize,
    /// BODY includes fixed scenario/protocol instructions as well as emitted
    /// randomized instructions; this count must not be called random coverage.
    pub static_body_source_records: usize,
    pub static_body_source_occurrences: usize,
    /// Static Scene/Slot candidate matches attributed by primary extension.
    pub candidate_matching_target_source_occurrences: usize,
    /// Source sites explicitly attributed to a randomized Scene/Slot emitter.
    /// This excludes fixed protocol instructions that happen to share the
    /// same mnemonic.
    #[serde(default)]
    pub randomized_target_source_occurrences: usize,
    /// Execution is observed by the downstream runner, not this library.
    pub retired_instruction_count: Option<usize>,
    pub normal_completed_testcase_count: Option<usize>,
}

/// Family-level view of catalog reach and source-plan coverage. The
/// ordinary-function fields identify statically present catalog instructions
/// whose metadata does not prohibit normal completion after their required
/// conditions are established; they do not claim that a CPU retired them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct InstructionFamilyCoverage {
    pub family: String,
    /// Raw catalog-form record denominator; proven aliases can each appear.
    pub catalog_instruction_count: usize,
    /// Raw supported catalog-form records; functional candidate fields below
    /// deduplicate aliases only when the catalog proves semantic identity.
    pub supported_instruction_count: usize,
    /// Catalog mnemonics explicitly named by the request's focus fields.
    /// This is request intent, not evidence of emission or retirement.
    pub explicitly_focused_target_records: usize,
    /// Number of request-supported functional identities with an ordinary
    /// completion policy. Proven semantic aliases count once; catalog rows
    /// whose alias identity is unknown remain separate.
    pub ordinary_function_candidate_count: usize,
    /// Number of functional identities that can reach an enabled random slot.
    /// Proven semantic aliases count once.
    pub randomized_slot_eligible_count: usize,
    /// Distinct functional instruction identities with a source site whose
    /// persisted Scene IR provenance is `RANDOM_BODY`. Proven semantic aliases
    /// share one identity; rows without enough encoding/effect metadata remain
    /// separate and are not guessed to be aliases.
    #[serde(default)]
    pub randomized_body_mnemonic_count: usize,
    #[serde(default)]
    pub randomized_body_source_occurrences: usize,
    /// Functional identities with a source occurrence in BODY. Proven
    /// semantic aliases count once; source occurrences remain fully summed.
    pub ordinary_function_body_mnemonic_count: usize,
    pub ordinary_function_body_source_occurrences: usize,
    pub body_source_occurrences: usize,
    /// Body source sites whose mnemonic matches a candidate in the persisted
    /// Scene/Slot range. This is intentionally candidate-match evidence: the
    /// range does not identify whether an occurrence came from a randomized
    /// emitter or a fixed scenario instruction, and it is not retirement
    /// evidence.
    #[serde(
        rename = "candidate_matching_body_source_occurrences",
        alias = "materialized_target_site_occurrences"
    )]
    pub candidate_matching_body_source_occurrences: usize,
}

/// One target family exposed by persisted Scene/Slot metadata. Candidate
/// counts describe positive-body instances advertising a usable slot; they do
/// not mean an exact mnemonic was selected for emission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FragmentTargetFamilyCoverage {
    pub family: String,
    pub planned_fragment_instances: usize,
    /// Candidate-matching contiguous ranges in `target_slots`. A range is
    /// still only static source metadata, not a randomized target selection.
    #[serde(
        rename = "candidate_matching_slot_count",
        alias = "materialized_slot_count"
    )]
    pub candidate_matching_slot_count: usize,
    /// Candidate-matching traceable source occurrences, not randomized or
    /// retired instruction coverage.
    #[serde(
        rename = "candidate_matching_source_occurrences",
        alias = "materialized_site_occurrences"
    )]
    pub candidate_matching_source_occurrences: usize,
}

/// Exact-opcode candidate matches reconstructed from persisted Scene/Slot
/// metadata, the static body source manifest, and per-site emitter provenance.
/// Candidate matches can include fixed scenario instructions; the separate
/// `random_body_*` counts include only sites explicitly attributed to a random
/// emitter. Neither count is evidence that an instruction retired or was
/// fully observed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FragmentTargetMnemonicCoverage {
    pub family: String,
    pub mnemonic: String,
    pub eligible_by_request: bool,
    #[serde(
        rename = "candidate_matching_slot_count",
        alias = "materialized_slot_count"
    )]
    pub candidate_matching_slot_count: usize,
    #[serde(
        rename = "candidate_matching_source_occurrences",
        alias = "materialized_site_occurrences"
    )]
    pub candidate_matching_source_occurrences: usize,
    /// Static source sites whose emitter provenance is explicitly
    /// `RANDOM_BODY`. This is selected/materialized randomized-source
    /// evidence, not proof of retirement or full architectural observation.
    #[serde(default)]
    pub random_body_source_occurrences: usize,
    #[serde(default)]
    #[serde(
        rename = "candidate_matching_source_occurrences_by_hart",
        alias = "materialized_site_occurrences_by_hart"
    )]
    pub candidate_matching_source_occurrences_by_hart: Vec<TargetHartSiteCount>,
    #[serde(default)]
    pub random_body_source_occurrences_by_hart: Vec<TargetHartSiteCount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TargetHartSiteCount {
    pub hart_id: u32,
    pub site_occurrences: usize,
}

/// Target-slot candidate evidence reconstructed from each fragment's
/// persisted `scene_ir_json`. The current slot-range metadata cannot reliably
/// distinguish randomized sites from fixed scenario instructions, so exact
/// mnemonic counts below are named candidate matches rather than selected
/// randomized targets. This is separate from `emitted_source_count` and from
/// dynamic retirement/comparison evidence, which this library does not have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FragmentTargetSlotCoverage {
    pub scene_metadata_fragment_count: usize,
    /// Includes older manifests without Scene/Slot data and malformed metadata.
    pub scene_metadata_unavailable_fragment_count: usize,
    pub planned_families: Vec<FragmentTargetFamilyCoverage>,
    /// Static candidate-to-source matches. The persisted ranges do not
    /// establish that a randomized choice occurred or that a CPU executed it.
    #[serde(rename = "candidate_mnemonic_matches", alias = "materialized_targets")]
    pub candidate_mnemonic_matches: Vec<FragmentTargetMnemonicCoverage>,
}

/// Counts of statically materialized dataflow-role annotations reconstructed
/// from each fragment's persisted Scene IR. These are source-plan metadata,
/// not evidence that a hart retired or observed the annotated instruction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FragmentDataflowRoleCoverage {
    /// Fragments without usable persisted Scene IR, so no field-presence
    /// conclusion can be drawn for their dataflow metadata.
    #[serde(default)]
    pub scene_metadata_unavailable_fragment_count: usize,
    /// Fragments with a parseable `dataflow_sites` array, including empty ones.
    #[serde(default)]
    pub dataflow_metadata_fragment_count: usize,
    /// Older valid Scene IR records that do not contain `dataflow_sites`.
    #[serde(default)]
    pub missing_dataflow_sites_fragment_count: usize,
    /// Fragments whose Scene IR was valid but whose present `dataflow_sites`
    /// value did not match the current serialized shape.
    #[serde(default)]
    pub malformed_dataflow_sites_fragment_count: usize,
    /// Static annotation counts grouped by role, source mnemonic and hart.
    #[serde(default)]
    pub materialized_role_sites: Vec<FragmentDataflowRoleSiteCount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FragmentDataflowRoleSiteCount {
    /// Serialized SceneDataflowRole variant name, such as `Producer`.
    pub role: String,
    pub mnemonic: String,
    pub hart_id: u32,
    /// Number of annotated static instruction sites, not retired instances.
    pub materialized_site_occurrences: usize,
}

/// Counts of unique, statically materialized pairs linked by Scene IR
/// `related_sites`. These are generator provenance links, not proof that the
/// sites retired or that a provider observed the represented dependency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FragmentDataflowRelationCoverage {
    /// Fragments without usable persisted Scene IR.
    #[serde(default)]
    pub scene_metadata_unavailable_fragment_count: usize,
    /// Fragments with a parseable `dataflow_sites` array, including empty ones.
    #[serde(default)]
    pub dataflow_metadata_fragment_count: usize,
    /// Older valid Scene IR records without a `dataflow_sites` field.
    #[serde(default)]
    pub missing_dataflow_sites_fragment_count: usize,
    /// Scene IR records whose present `dataflow_sites` failed structural
    /// validation against the source manifest.
    #[serde(default)]
    pub malformed_dataflow_sites_fragment_count: usize,
    /// Number of unique related-site pairs across all fragment instances.
    #[serde(default)]
    pub materialized_relation_pair_count: usize,
    /// Pair counts grouped by endpoint role, mnemonic, stage, scenario and
    /// whether the two sites belong to different harts.
    #[serde(default)]
    pub materialized_relation_pairs: Vec<FragmentDataflowRelationPairCount>,
    /// Exact per-instance edges reconstructed from emitted source ordinals.
    /// This preserves the concrete producer/consumer or cross-hart target
    /// sites instead of exposing only request focus or aggregate counts.
    #[serde(default)]
    pub materialized_relation_sites: Vec<FragmentDataflowRelationSite>,
    /// Request intent copied from the persisted generator request. This is
    /// kept beside (and explicitly separate from) the materialized relation
    /// records below; it is never counted as emitted coverage by itself.
    #[serde(default)]
    pub requested_dataflow_goal: Option<String>,
    /// For the two exact memory-dataflow goals, whether a matching concrete
    /// target relation was reconstructed from this manifest's emitted source
    /// sites and access records. `None` means the request did not ask for an
    /// address/data-late memory target.
    #[serde(default)]
    pub requested_memory_goal_materialized: Option<bool>,
    /// For a focused RV64 width-state goal, whether both harts emitted the
    /// requested word-result and an adjacent full-width consumer whose source
    /// is the word-result destination.
    #[serde(default)]
    pub requested_width_goal_materialized: Option<bool>,
    /// For a focused register WAW goal, whether both harts contain a concrete
    /// older-write -> younger-write -> consumer chain reconstructed from the
    /// instruction source manifest and decoded GPR versions.
    #[serde(default)]
    pub requested_register_waw_goal_materialized: Option<bool>,
    /// WAW-shaped fragments whose instruction stream could not be decoded
    /// completely enough to establish exact GPR versions.
    #[serde(default)]
    pub malformed_register_waw_target_fragment_count: usize,
    /// WAW-shaped fragments whose streams were readable but did not contain
    /// the required same-register write/write/young-version-consumer chain.
    #[serde(default)]
    pub missing_register_waw_target_fragment_count: usize,
    /// Per-instance same-register WAW witnesses rebuilt from emitted
    /// instructions and their decoded register operands. These are static
    /// source facts, not evidence that the sites retired.
    #[serde(default)]
    pub materialized_register_waw_targets: Vec<FragmentRegisterWriteAfterWriteTargetCoverage>,
    /// S07's optional result-consumer chain, rebuilt from the final loadback,
    /// emitted GPR operands, instruction roles, and the separately bounded
    /// generic post-core integer-dataflow slot.
    #[serde(default)]
    pub known_image_mirror_loadback_consumers: Vec<FragmentKnownImageLoadbackConsumerCoverage>,
    /// Parseable Scene IR instances with a concrete memory target relation.
    #[serde(default)]
    pub memory_relation_metadata_fragment_count: usize,
    /// Parseable Scene IR instances that omit the optional memory relation.
    #[serde(default)]
    pub missing_memory_relation_fragment_count: usize,
    /// Scene IR instances whose present memory relation could not be parsed or
    /// whose target sites do not match the persisted instruction/access
    /// manifest. Such records are not included in materialized coverage.
    #[serde(default)]
    pub malformed_memory_relation_fragment_count: usize,
    /// Exact memory-dataflow goals and opcode targets reconstructed from each
    /// generated fragment. These are static emitted-source facts, not proof
    /// that the target retired or was observed by a CPU.
    #[serde(default)]
    pub materialized_memory_targets: Vec<FragmentMemoryDataflowTargetCoverage>,
    /// Parseable Scene IR instances with the exact catalog-backed width-state
    /// relation reconstructed from emitted instruction sites.
    #[serde(default)]
    pub width_relation_metadata_fragment_count: usize,
    /// Requested width-goal instances with no width relation annotation.
    #[serde(default)]
    pub missing_width_relation_fragment_count: usize,
    /// Width annotations that failed reconstruction against the emitted
    /// instruction manifest or request-supported opcode domain.
    #[serde(default)]
    pub malformed_width_relation_fragment_count: usize,
    /// Exact per-instance width-state relation sites and fixed input witness.
    #[serde(default)]
    pub materialized_width_targets: Vec<FragmentWidthStateTransitionTargetCoverage>,
}

/// One catalog-backed width-state relation reconstructed from a generated
/// fragment's exact instruction manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentWidthStateTransitionTargetCoverage {
    pub instance_id: u64,
    pub order_index: usize,
    pub scenario: Option<FragmentScenario>,
    pub kind: FragmentKind,
    pub variant: String,
    pub target_mnemonic: String,
    pub hart_relations: Vec<FragmentWidthStateTransitionHartCoverage>,
}

/// Actual target/consumer ordinals plus the fixed witness whose word sign bit
/// is 1, making RV64 sign extension observable to the consumer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentWidthStateTransitionHartCoverage {
    pub hart_id: u32,
    pub target_ordinal: usize,
    pub target_destination_register: u8,
    pub input_left_register: u8,
    pub input_right_register: Option<u8>,
    pub input_left_value: u64,
    pub input_right_value: Option<u64>,
    pub input_immediate: Option<i64>,
    pub word_result: u32,
    pub sign_extended_result: u64,
    pub consumer_ordinal: usize,
    pub consumer_mnemonic: String,
    pub consumer_source_register: u8,
}

/// One register WAW relation rebuilt from concrete emitted GPR writes and
/// reads. The older and younger version numbers are post-write identities;
/// `consumer_source_version` is the version read before the consumer writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentRegisterWriteAfterWriteTargetCoverage {
    pub instance_id: u64,
    pub order_index: usize,
    pub kind: FragmentKind,
    pub variant: String,
    pub hart_relations: Vec<FragmentRegisterWriteAfterWriteHartCoverage>,
}

/// Exact per-hart WAW site triplet reconstructed from the instruction
/// manifest, rather than inferred from producer/consumer association edges.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentRegisterWriteAfterWriteHartCoverage {
    pub hart_id: u32,
    pub register_number: u8,
    pub older_write_ordinal: usize,
    pub older_write_mnemonic: String,
    pub older_write_version: u64,
    pub younger_write_ordinal: usize,
    pub younger_write_mnemonic: String,
    pub younger_write_version: u64,
    pub consumer_ordinal: usize,
    pub consumer_mnemonic: String,
    pub consumer_source_register: u8,
    pub consumer_source_version: u64,
}

/// Static source evidence for S07's final shared-word loadback consumer.
/// This does not claim retirement or dynamic observation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentKnownImageLoadbackConsumerCoverage {
    pub instance_id: u64,
    pub order_index: usize,
    pub status: FragmentKnownImageLoadbackConsumerStatus,
    pub hart_relations: Vec<FragmentKnownImageLoadbackConsumerHartCoverage>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FragmentKnownImageLoadbackConsumerStatus {
    Materialized,
    FixedPath,
    NoEligibleAlu,
    MissingConsumer,
    MalformedEvidence,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentKnownImageLoadbackConsumerHartCoverage {
    pub hart_id: u32,
    pub loadback_ordinal: usize,
    pub accumulator_register: u8,
    /// Half-open source range for only the S07 chain; the later generic
    /// integer-dataflow slot is intentionally excluded.
    pub consumer_first_ordinal: Option<usize>,
    pub consumer_end_ordinal: Option<usize>,
    pub consumer_operation_count: usize,
}

/// One focused address/data-late memory target reconstructed from a concrete
/// generated fragment rather than inferred from request focus alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentMemoryDataflowTargetCoverage {
    pub instance_id: u64,
    pub order_index: usize,
    pub scenario: Option<FragmentScenario>,
    pub kind: FragmentKind,
    pub variant: String,
    pub goal: String,
    pub target_mnemonic: String,
    pub hart_relations: Vec<FragmentMemoryDataflowHartCoverage>,
}

/// Emitted-source sites and address/data bindings for one hart's exact memory
/// target. Ordinals index traceable instructions in that fragment's manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentMemoryDataflowHartCoverage {
    pub hart_id: u32,
    pub target_ordinal: usize,
    pub producer_ordinals: Vec<usize>,
    pub address_register: u8,
    pub address_index_register: Option<u8>,
    pub target_byte_offset: u64,
    pub target_width_bytes: u8,
    pub store_data_register: Option<u8>,
    pub readback_ordinal: Option<usize>,
    pub readback_destination_register: Option<u8>,
    pub consumer_ordinal: Option<usize>,
}

/// Static Scene/Slot relation-pair evidence aggregated across instances.
/// Endpoint order is canonicalized by `(hart_id, ordinal)` within each
/// instance; related-site references are association links and do not imply a
/// direction for the architectural dependency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentDataflowRelationPairCount {
    /// The handbook scenario when the fragment variant has a registered ID.
    pub scenario: Option<FragmentScenario>,
    pub kind: FragmentKind,
    pub variant: String,
    pub cross_hart: bool,
    pub left_role: String,
    pub left_mnemonic: String,
    pub left_hart_id: u32,
    pub left_stage_id: Option<String>,
    pub right_role: String,
    pub right_mnemonic: String,
    pub right_hart_id: u32,
    pub right_stage_id: Option<String>,
    /// Number of unique static site pairs of this grouped shape.
    pub materialized_pair_occurrences: usize,
}

/// One unique related-site edge from a concrete generated fragment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentDataflowRelationSite {
    pub instance_id: u64,
    pub order_index: usize,
    pub scenario: Option<FragmentScenario>,
    pub kind: FragmentKind,
    pub variant: String,
    pub left_hart_id: u32,
    pub left_ordinal: usize,
    pub left_role: String,
    pub left_mnemonic: String,
    pub left_stage_id: Option<String>,
    pub right_hart_id: u32,
    pub right_ordinal: usize,
    pub right_role: String,
    pub right_mnemonic: String,
    pub right_stage_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PersistedSceneInstance {
    #[serde(default)]
    slot_support: Option<PersistedSlotSupport>,
    #[serde(default)]
    target_slots: Option<Vec<PersistedTargetSlot>>,
}

#[derive(Debug, Deserialize)]
struct PersistedMemoryDataflowRelation {
    goal: DataflowRelationGoal,
    target_mnemonic: String,
    hart_relations: Vec<PersistedMemoryDataflowHartRelation>,
}

#[derive(Debug, Deserialize)]
struct PersistedMemoryDataflowHartRelation {
    hart_id: u32,
    target_ordinal: usize,
    producer_ordinals: Vec<usize>,
    address_register: u8,
    #[serde(default)]
    address_index_register: Option<u8>,
    target_byte_offset: u64,
    target_width_bytes: u8,
    #[serde(default)]
    store_data_register: Option<u8>,
    #[serde(default)]
    readback_ordinal: Option<usize>,
    #[serde(default)]
    readback_destination_register: Option<u8>,
    #[serde(default)]
    consumer_ordinal: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct PersistedWidthStateTransition {
    target_mnemonic: String,
    hart_relations: Vec<PersistedWidthStateTransitionHartRelation>,
}

#[derive(Debug, Deserialize)]
struct PersistedWidthStateTransitionHartRelation {
    hart_id: u32,
    target_ordinal: usize,
    target_destination_register: u8,
    input_left_register: u8,
    input_right_register: Option<u8>,
    input_left_value: u64,
    input_right_value: Option<u64>,
    input_immediate: Option<i64>,
    word_result: u32,
    sign_extended_result: u64,
    consumer_ordinal: usize,
    consumer_mnemonic: String,
    consumer_source_register: u8,
}

#[derive(Debug, Deserialize)]
struct PersistedDataflowSite {
    hart_id: u32,
    ordinal: usize,
    mnemonic: String,
    #[serde(default)]
    roles: Vec<String>,
    #[serde(default)]
    related_sites: Vec<PersistedDataflowReference>,
    #[serde(default)]
    stage_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PersistedDataflowReference {
    hart_id: u32,
    ordinal: usize,
}

#[derive(Debug, Default, Deserialize)]
struct PersistedSlotSupport {
    #[serde(default)]
    randomization_requested: bool,
    #[serde(default)]
    builder_has_random_slot: bool,
    #[serde(default)]
    target_families: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct PersistedTargetSlot {
    family: String,
    hart_id: u32,
    first_ordinal: usize,
    last_ordinal: usize,
    #[serde(default)]
    mnemonics: Vec<String>,
    #[serde(default)]
    sites: Vec<PersistedTargetSite>,
}

#[derive(Debug, Deserialize)]
struct PersistedTargetSite {
    ordinal: usize,
    #[serde(default)]
    mnemonic: String,
    #[serde(default)]
    instruction_role: Option<String>,
}

/// Explicit comparison between the supported generation domain and a program's
/// actual emitted shapes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentCoverageReport {
    pub xlen: XLen,
    pub enabled_extensions: Vec<String>,
    /// Pinned provenance of the real-instruction/extension catalog used to
    /// derive both support and slot-eligibility facts.
    #[serde(default)]
    pub catalog_repository: String,
    #[serde(default)]
    pub catalog_branch: String,
    #[serde(default)]
    pub catalog_commit: String,
    /// Complete request-scoped instruction directory used to derive the
    /// support and slot-eligibility summaries below. Persisting the rows lets
    /// saved reports retain the full requested XLEN/extension catalog rather
    /// than only mnemonic aggregates and emitted-source projections.
    #[serde(default)]
    pub instruction_policy_inventory: Option<InstructionPolicyInventory>,
    pub implemented_shape_count: usize,
    pub supported_shape_count: usize,
    /// Supported shapes that survive request weights and are eligible for
    /// selection. This is the candidate domain, not proof of selection.
    pub enabled_shape_count: usize,
    /// Distinct eligible shapes that appear in the final plan.
    pub emitted_shape_count: usize,
    /// Candidate instances that appear in the final plan's manifest.
    pub emitted_instance_count: usize,
    /// Shapes that made it into the persisted plan. Failed or discarded
    /// candidate selections are not retained in the plan and cannot be
    /// counted here.
    #[serde(default)]
    pub selected_shape_count: usize,
    /// Instances selected into this plan. In complete composed plans this is
    /// equal to `emitted_instance_count`; both remain visible as separate
    /// generation stages for consumers.
    #[serde(default)]
    pub selected_instance_count: usize,
    /// Actual emitted mnemonic occurrences partitioned by kind, variant and
    /// hart, reconstructed from each instance's persisted source manifest.
    #[serde(default)]
    pub emitted_mnemonic_kind_coverage: Vec<FragmentMnemonicCoverage>,
    /// Nonzero when a plan contains a shape unavailable under its own stored
    /// request or a shape name absent from the implementation registry.
    pub emitted_unsupported_shape_count: usize,
    /// Nonzero when the plan contains a supported shape whose kind weight is
    /// zero in the stored request.
    pub emitted_disabled_shape_count: usize,
    /// Distinct supported mnemonic spellings. Proven aliases remain separate
    /// here because this is name inventory, not functional-instruction
    /// coverage; alias-deduplicated capability counts live in
    /// `instruction_family_coverage`.
    pub supported_catalog_mnemonic_count: usize,
    /// Distinct mnemonic spellings which the active request can place in an
    /// enabled, certified randomized integer-ALU slot. Proven aliases can
    /// appear separately; use family-level functional counts to deduplicate.
    /// This is narrower than ISA support and is not an instruction allow-list.
    #[serde(default)]
    pub eligible_random_alu_slot_mnemonic_count: usize,
    #[serde(default)]
    pub eligible_random_amo_slot_mnemonic_count: usize,
    #[serde(default)]
    pub eligible_random_memory_slot_mnemonic_count: usize,
    #[serde(default)]
    pub eligible_random_fp_slot_mnemonic_count: usize,
    #[serde(default)]
    pub eligible_random_vector_slot_mnemonic_count: usize,
    #[serde(default)]
    pub eligible_random_branch_slot_mnemonic_count: usize,
    pub emitted_supported_mnemonic_count: usize,
    pub emitted_unsupported_mnemonic_count: usize,
    pub supported_not_emitted_mnemonic_count: usize,
    pub emitted_uncatalogued_mnemonic_count: usize,
    /// Distinct source mnemonics and occurrences explicitly attributed to a
    /// random emitter. Unlike `body_source_count`, these do not include fixed
    /// scenario/protocol operations in the BODY range.
    #[serde(default)]
    pub randomized_body_mnemonic_count: usize,
    #[serde(default)]
    pub randomized_body_source_occurrences: usize,
    /// Per-status counts for every catalog record supported by this exact
    /// XLEN/extension request. These are modeling-policy facts, not a
    /// generation allow-list.
    pub supported_policy_status_counts: Vec<InstructionPolicyStatusCount>,
    /// Complete catalog partition by exact encoding metadata status. The
    /// supported sub-counts reflect this request's XLEN and extension set;
    /// missing/malformed metadata remains visible rather than being dropped.
    #[serde(default)]
    pub encoding_identity_status_counts: Vec<InstructionPolicyEncodingIdentityCount>,
    /// Address-level CSR policy rows from the pinned standard CSR catalog,
    /// including catalog writability/privilege/extension metadata. Only the
    /// narrow FP alias subset is observable under the existing complete-FP
    /// gate; catalogued rows without effect rules and unknown/platform-specific
    /// targets remain fail-closed. This is policy metadata, not emitted or
    /// retired CSR coverage.
    #[serde(default)]
    pub csr_target_policies: Vec<InstructionPolicyCsrTargetPolicy>,
    /// Compact count of the address-level CSR policy table above. Missing in
    /// older reports; never inferred from emitted mnemonics.
    #[serde(default)]
    pub csr_target_policy_status_counts: Vec<InstructionPolicyCsrTargetStatusCount>,
    /// Per-status counts among catalogued mnemonics present in the source
    /// manifest. These are static source occurrences, not actual execution or
    /// retirement coverage. Uncatalogued assembler mnemonics have no policy
    /// status and are not included.
    #[serde(default)]
    pub emitted_policy_status_counts: Vec<InstructionPolicyEmissionCount>,
    /// Per-family catalog denominator and static source-plan coverage. It is
    /// deliberately not called dynamic or retired instruction coverage.
    #[serde(default)]
    pub instruction_family_coverage: Vec<InstructionFamilyCoverage>,
    /// Full-catalog denominator and static evidence grouped by per-XLEN
    /// primary extension. Dynamic execution stages are intentionally unknown
    /// here and are filled by the execution runner's own report.
    #[serde(default)]
    pub instruction_extension_coverage: Vec<InstructionExtensionCoverage>,
    /// Planned family availability and candidate-matching source sites from
    /// Scene/Slot manifests. These do not establish randomized selection or
    /// retirement. Absent in older serialized reports.
    #[serde(default)]
    pub target_slot_coverage: FragmentTargetSlotCoverage,
    /// Static dataflow-role annotations reconstructed from Scene IR. This is
    /// not retired-instruction coverage, and old manifests are counted apart.
    #[serde(default)]
    pub dataflow_role_coverage: FragmentDataflowRoleCoverage,
    /// Static related-site pairs reconstructed from Scene IR. These describe
    /// producer/consumer and cross-hart payload links, not dynamic execution.
    #[serde(default)]
    pub dataflow_relation_coverage: FragmentDataflowRelationCoverage,
    /// The selected target and generation/execution stages copied from the
    /// schedule metadata. `None` for programs not produced by the coverage
    /// scheduler; unset stages remain unknown, never inferred as success.
    #[serde(default)]
    pub scheduled_target_coverage: Option<ScheduledTargetCoverage>,
    /// Source-level cost breakdown reconstructed from sealed fragment
    /// boundaries and instruction roles. Role-site buckets may overlap (for
    /// example, a focused target can also be a producer); the canonical
    /// instruction totals remain the per-hart phase counts below. This is
    /// generation evidence, not retirement or runtime-cost measurement.
    #[serde(default)]
    pub emission_cost_coverage: FragmentEmissionCostCoverage,
    /// Per-handbook-scene random-slot categories, current capability status,
    /// protected core boundaries, and persisted randomized-span evidence.
    /// This is static generation evidence; runtime exercise remains unknown.
    #[serde(default)]
    pub scenario_slot_policies: Vec<FragmentScenarioSlotPolicyCoverage>,
    pub shapes: Vec<FragmentShapeCoverage>,
    pub instructions: Vec<FragmentInstructionCoverage>,
}

/// Cost/density accounting for the actual sealed source manifest. Missing or
/// malformed older Scene IR is reported as unavailable for role breakdowns;
/// it never changes the canonical INIT/BODY/shell counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FragmentEmissionCostCoverage {
    /// Version of the sealed-source accounting projection. `None` denotes a
    /// report written before this projection was versioned. New plan reports
    /// use version 2, which binds dataflow-role sites to sealed roles/spans
    /// and records explicit scheduled-target completion observations.
    #[serde(default)]
    pub accounting_version: Option<u32>,
    pub instance_count: usize,
    pub total_traceable_source_occurrences: usize,
    pub init_source_occurrences: usize,
    pub ready_done_shell_source_occurrences: usize,
    pub fixed_body_source_occurrences: usize,
    pub randomized_body_source_occurrences: usize,
    /// Poll/retry/expected-trap rows are subsets of BODY or a specialized
    /// dynamic path; keep them separate as explanatory counts, not additive
    /// instruction classes.
    pub poll_source_occurrences: usize,
    pub retry_source_occurrences: usize,
    pub expected_trap_source_occurrences: usize,
    /// Per-role sites are reconstructed from persisted Scene IR and can
    /// overlap each other. None means role evidence was unavailable or
    /// malformed for that instance.
    pub producer_site_occurrences: usize,
    pub target_site_occurrences: usize,
    pub consumer_site_occurrences: usize,
    pub independent_pressure_site_occurrences: usize,
    /// RandomBody-only subsets of the overlapping dataflow-site buckets.
    /// These keep fixed scenario targets and protocol steps from inflating
    /// effective randomized BODY density.
    #[serde(default)]
    pub randomized_producer_site_occurrences: usize,
    #[serde(default)]
    pub randomized_target_site_occurrences: usize,
    #[serde(default)]
    pub randomized_consumer_site_occurrences: usize,
    #[serde(default)]
    pub randomized_independent_pressure_site_occurrences: usize,
    /// S17 code artifacts are sealed data/code-version payloads and do not
    /// appear as ordinary per-hart source ordinals. Count their typed source
    /// lines separately from the installed architectural instructions.
    pub system_code_version_count: usize,
    pub system_code_artifact_source_occurrences: usize,
    pub random_system_code_alu_source_occurrences: usize,
    pub fixed_system_code_version_count: usize,
    pub role_evidence_available_instance_count: usize,
    pub role_evidence_unavailable_instance_count: usize,
    pub candidate_rejection_total: usize,
    #[serde(default)]
    pub candidate_rejection_examples: Vec<String>,
    /// Completion feedback is scoped to the coverage target attached to this
    /// plan. It is not inferred to be whole-testcase or RTL completion data.
    #[serde(default)]
    pub scheduled_target_normal_completion_observations: usize,
    #[serde(default)]
    pub scheduled_target_normal_completed_count: usize,
    #[serde(default)]
    pub instances: Vec<FragmentInstanceEmissionCost>,
}

/// Sealed-source phase counts for one fragment instance, split by hart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentInstanceEmissionCost {
    pub instance_id: u64,
    pub order_index: usize,
    pub kind: FragmentKind,
    pub variant: String,
    pub total_traceable_source_occurrences: usize,
    pub init_source_occurrences: usize,
    pub ready_done_shell_source_occurrences: usize,
    pub fixed_body_source_occurrences: usize,
    pub randomized_body_source_occurrences: usize,
    pub poll_source_occurrences: usize,
    pub retry_source_occurrences: usize,
    pub expected_trap_source_occurrences: usize,
    pub producer_site_occurrences: usize,
    pub target_site_occurrences: usize,
    pub consumer_site_occurrences: usize,
    pub independent_pressure_site_occurrences: usize,
    #[serde(default)]
    pub randomized_producer_site_occurrences: usize,
    #[serde(default)]
    pub randomized_target_site_occurrences: usize,
    #[serde(default)]
    pub randomized_consumer_site_occurrences: usize,
    #[serde(default)]
    pub randomized_independent_pressure_site_occurrences: usize,
    #[serde(default)]
    pub system_code_version_count: usize,
    pub system_code_artifact_source_occurrences: usize,
    pub random_system_code_alu_source_occurrences: usize,
    pub fixed_system_code_version_count: usize,
    pub role_evidence_available: bool,
    /// Dataflow-role sites retaining their ordinal, sealed role, and all
    /// containing named spans so role counts can be recomputed.
    #[serde(default)]
    pub role_sites: Vec<FragmentRoleSiteCost>,
    #[serde(default)]
    pub harts: Vec<FragmentHartEmissionCost>,
}

/// Per-hart counts. `ready_done_shell_source_occurrences` includes the
/// emitted READY and DONE shell outside INIT/BODY, since old manifests do
/// not split those two marker pairs into independent boundaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FragmentHartEmissionCost {
    pub hart_id: u32,
    pub total_traceable_source_occurrences: usize,
    pub init_source_occurrences: usize,
    pub ready_done_shell_source_occurrences: usize,
    pub fixed_body_source_occurrences: usize,
    pub randomized_body_source_occurrences: usize,
    pub poll_source_occurrences: usize,
    pub retry_source_occurrences: usize,
    pub expected_trap_source_occurrences: usize,
    pub producer_site_occurrences: usize,
    pub target_site_occurrences: usize,
    pub consumer_site_occurrences: usize,
    pub independent_pressure_site_occurrences: usize,
    #[serde(default)]
    pub randomized_producer_site_occurrences: usize,
    #[serde(default)]
    pub randomized_target_site_occurrences: usize,
    #[serde(default)]
    pub randomized_consumer_site_occurrences: usize,
    #[serde(default)]
    pub randomized_independent_pressure_site_occurrences: usize,
    #[serde(default)]
    pub role_sites: Vec<FragmentRoleSiteCost>,
}

/// A source site with exact dataflow and sealed-manifest provenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentRoleSiteCost {
    pub hart_id: u32,
    pub ordinal: usize,
    pub dataflow_roles: Vec<String>,
    pub instruction_role: String,
    pub in_body: bool,
    pub span_ids: Vec<String>,
}


/// Whether a catalog instruction can be produced by a randomized slot in one
/// of the currently implemented multihart scenarios.
///
/// This is a construction inventory, not an instruction allow-list. The
/// `Constructible` result means an existing scene slot can emit the exact
/// catalog mnemonic under the request's XLEN, extension set, and platform
/// facts. `enabled_for_sampling` separately records the request's kind weight
/// and scenario focus. Fixed protocol instructions outside randomized slots
/// remain covered by the ordinary program source manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InstructionSceneConstructionStatus {
    Constructible,
    Unmodelled,
    /// The instruction form is not available for this request's XLEN or
    /// enabled extension set.
    ProfileUnsupported,
    /// The instruction is in profile, but the concrete scene lacks a required
    /// platform, resource, or observation contract.
    #[serde(alias = "PLATFORM_UNSUPPORTED")]
    PlatformUnsupported,
}

/// Generation stages recorded for the one coverage target attached to a
/// persisted program. Values come from the scheduler/runner; this library
/// does not infer retirement or differential comparison from source text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledTargetCoverage {
    pub target_id: String,
    pub previous_count: u64,
    pub selection_seed: u64,
    pub root_seed: Option<u64>,
    pub candidate_attempt: Option<u32>,
    pub request_seed: u64,
    pub selected: bool,
    pub constructed: bool,
    pub emitted: Option<bool>,
    pub retired: Option<bool>,
    pub normal_completed: Option<bool>,
    /// Whether the target instruction was skipped by the exception handler.
    /// The current persisted scheduler record does not provide this signal,
    /// so it remains `None`; it must not be inferred from normal completion.
    #[serde(default)]
    pub exception_skipped: Option<bool>,
    pub fully_observed: Option<bool>,
    pub compared: Option<bool>,
    pub comparison_match: Option<bool>,
    pub reason: Option<String>,
}

/// Existing randomized emission families that can construct an exact
/// instruction mnemonic in a scenario.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InstructionRandomSlotFamily {
    IntegerAlu,
    OrdinaryAmo,
    ScalarMemory,
    FpArithmetic,
    VectorArithmetic,
    /// Two-register conditional branch with a generator-owned local-forward
    /// target in one of the closed REG control-flow shapes.
    ConditionalBranch,
}

/// Per-instruction status for one of the B0-B4/S01-S22 scenario shapes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionSceneConstructionCoverage {
    pub scenario: FragmentScenario,
    pub kind: FragmentKind,
    pub variant: String,
    pub status: InstructionSceneConstructionStatus,
    /// Target instruction support from the active XLEN and exact extension
    /// request. Kept separate from scene support so a consumer can explain
    /// which side of the conjunction excluded a candidate.
    pub instruction_supported_by_request: bool,
    /// The scene variant passes the same platform, observation, width, layout,
    /// and capability selector used by generation, with sampling weights
    /// removed.
    pub scene_supported_by_request: bool,
    /// Whether this scene matches the request's prioritized first shape.
    /// Other enabled scenes remain eligible as companion fragments.
    #[serde(default)]
    pub matches_focused_variant: bool,
    /// The scene passes the caller's sampling weights and may be selected as
    /// either the focused first fragment or a companion.
    pub enabled_for_sampling: bool,
    /// Why a constructible scene is or is not eligible in this request.
    /// Focus affects priority, not companion eligibility.
    #[serde(default)]
    pub sampling_reason: String,
    /// Exact currently implemented random slot families for this mnemonic.
    /// Empty for unsupported or unmodelled instruction/scene pairs.
    pub constructible_slot_families: Vec<InstructionRandomSlotFamily>,
    /// Explanation of the construction status. Unsupported scenes use the
    /// selector's combined architecture/platform/resource/observation domain;
    /// an exact blocker is reported where catalog/profile metadata identifies
    /// it directly.
    #[serde(default)]
    pub construction_reason: String,
}

/// Extension catalog version information attached to an instruction form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionCoverageExtensionVersion {
    pub extension: String,
    pub version: Option<String>,
    pub state: Option<String>,
}

/// One normalized instruction form and its exact scene-slot construction
/// status. `metadata` is copied from the checked-in Unified DB-derived
/// instruction catalog; duplicate case-insensitive mnemonic records are
/// coalesced only when form metadata agrees after excluding pairwise alias and
/// overlap links.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentInstructionGenerationCatalogEntry {
    pub canonical_mnemonic: String,
    /// Stable form identity within the pinned catalog revision. Different
    /// forms sharing a mnemonic remain separate entries.
    #[serde(default)]
    pub catalog_form_id: String,
    /// Every source row represented by this canonical mnemonic. This normally
    /// contains one index; it makes any source-row de-duplication auditable.
    pub catalog_indices: Vec<usize>,
    pub metadata: InstructionPolicyInventoryRow,
    pub extension_versions: Vec<InstructionCoverageExtensionVersion>,
    pub scene_coverage: Vec<InstructionSceneConstructionCoverage>,
}

/// Complete multihart randomized-instruction construction catalog for one
/// request profile.
///
/// Catalog records that are not currently constructible remain in `entries`
/// with per-scenario `Unmodelled` or `PlatformUnsupported` status. Exact
/// encoding and semantic-alias relationships are retained when the pinned
/// catalog provides enough metadata to prove them. Unknown aliases remain
/// separate; coverage and scheduling never infer identity from spelling.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentInstructionGenerationCatalog {
    pub schema_version: u32,
    pub catalog_repository: String,
    pub catalog_branch: String,
    pub catalog_commit: String,
    pub xlen: XLen,
    pub enabled_extensions: Vec<String>,
    pub randomized_slots_enabled: bool,
    pub source_catalog_record_count: usize,
    pub canonical_instruction_count: usize,
    /// Number of unique normalized catalog forms. A mnemonic may have more
    /// than one form and therefore contribute multiple entries here.
    #[serde(default)]
    pub canonical_form_count: usize,
    /// Source rows beyond one representative for each identical normalized
    /// form. This is row coalescing, not an assertion that they are semantic
    /// aliases.
    #[serde(default)]
    pub duplicate_form_record_count: usize,
    /// Source records beyond one representative per distinct mnemonic. This
    /// is a name-level count, not a semantic-alias count.
    pub duplicate_mnemonic_record_count: usize,
    /// Scope statement for this catalog's identity and alias handling.
    pub instruction_identity_scope: String,
    /// All stable scene identifiers and their request-derived availability.
    pub scenes: Vec<FragmentCatalogScene>,
    pub entries: Vec<FragmentInstructionGenerationCatalogEntry>,
    /// Request-specific shortfall totals by construction status. Detailed
    /// reasons remain on each instruction-form/scene row in `entries`.
    #[serde(default)]
    pub construction_status_counts: Vec<InstructionConstructionStatusCount>,
    /// Constructible scene/form pairs excluded by randomization or kind
    /// sampling weight. Shape focus only prioritizes a first candidate and
    /// does not exclude companion scenes.
    #[serde(default)]
    pub sampling_disabled_scene_form_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionConstructionStatusCount {
    pub status: InstructionSceneConstructionStatus,
    pub instruction_form_count: usize,
    pub scene_form_pair_count: usize,
}

/// Request-derived availability for one existing scenario shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentCatalogScene {
    pub scenario: FragmentScenario,
    pub kind: FragmentKind,
    pub variant: String,
    pub implemented: bool,
    pub supported_by_request: bool,
    /// Whether this is the request's prioritized first shape. A focus mismatch
    /// does not exclude the scene from companion sampling.
    #[serde(default)]
    pub matches_focused_variant: bool,
    pub enabled_for_sampling: bool,
    #[serde(default)]
    pub sampling_reason: String,
}

impl FragmentInstructionGenerationCatalog {
    /// Export every unique normalized catalog form and identify the existing
    /// randomized scene slots that can construct it.
    ///
    /// No mnemonic allow-list is introduced: candidate slot families are
    /// derived from the same instruction metadata and request domains used by
    /// the emitters. Different mnemonic spellings are retained as catalog
    /// records, while proven semantic aliases are linked in their metadata and
    /// collapsed only for functional-coverage scheduling.
    pub fn for_request(request: &FragmentProgramRequest) -> Result<Self, String> {
        request.validate()?;

        // The generation-only row view skips pairwise identity analysis. The
        // exported directory must distinguish real forms from aliases, so
        // retain the complete request-derived inventory and its exact
        // alias/overlap facts on each entry.
        let inventory = InstructionPolicyInventory::for_request(request)?;
        let mut candidate_request = unfocused_request(request);
        for kind in FragmentKind::ALL {
            candidate_request
                .kind_weights
                .insert(kind.as_str().to_string(), 1.0);
        }

        let enabled_domain = selectable_variants_for_request(request);
        let supported_domain = selectable_variants_for_request(&candidate_request);
        let scenario_scenes = FragmentScenario::ALL
            .into_iter()
            .map(|scenario| {
                let (kind, variant) = scenario.shape();
                let supported_by_request =
                    supported_domain.iter().any(|(candidate_kind, shape)| {
                        *candidate_kind == kind && shape.name == variant
                    });
                let focus_matches = request
                    .focus_variant
                    .as_deref()
                    .is_some_and(|focus| focus == format!("{}::{variant}", kind.as_str()));
                let kind_has_weight = request
                    .kind_weights
                    .get(kind.as_str())
                    .is_some_and(|weight| *weight > 0.0);
                let enabled_for_sampling = enabled_domain.iter().any(|(candidate_kind, shape)| {
                    *candidate_kind == kind && shape.name == variant
                });
                let sampling_reason = scenario_sampling_reason(
                    request,
                    kind,
                    variant,
                    supported_by_request,
                    enabled_for_sampling,
                    kind_has_weight,
                    focus_matches,
                );
                FragmentCatalogScene {
                    scenario,
                    kind,
                    variant: variant.to_string(),
                    implemented: true,
                    supported_by_request,
                    matches_focused_variant: focus_matches,
                    enabled_for_sampling,
                    sampling_reason,
                }
            })
            .collect::<Vec<_>>();

        let amo_domain = candidate_request
            .supported_amo_opcodes()
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        let memory_domain = candidate_request
            .supported_scalar_memory_opcodes()
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        // These helpers scan the complete instruction catalog. Compute their
        // domains once per request instead of once for every catalog
        // instruction in the FP, Vector, and branch scene rows below.
        let fp_domain = candidate_request
            .supported_fp_opcodes()
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        let vector_domain = candidate_request
            .supported_vector_opcodes()
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        let branch_domain = candidate_request
            .supported_conditional_branch_opcodes()
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();

        let extension_versions = checked_in_extension_catalog()
            .extensions
            .iter()
            .map(|extension| {
                (
                    extension.name.to_string(),
                    InstructionCoverageExtensionVersion {
                        extension: extension.name.to_string(),
                        version: extension.version.clone(),
                        state: extension.state.clone(),
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();

        let source_catalog_record_count = inventory.rows.len();
        let mut grouped = BTreeMap::<String, Vec<InstructionPolicyInventoryRow>>::new();
        for row in inventory.rows {
            grouped
                .entry(row.mnemonic.to_ascii_lowercase())
                .or_default()
                .push(row);
        }
        let mut normalized_forms = Vec::<(String, Vec<InstructionPolicyInventoryRow>)>::new();
        for (canonical_mnemonic, mut rows) in grouped {
            rows.sort_by_key(|row| row.catalog_index);
            let mut forms = Vec::<Vec<InstructionPolicyInventoryRow>>::new();
            for row in rows {
                let same_form = forms.iter().position(|form| {
                    same_normalized_catalog_form(&form[0], &row, &canonical_mnemonic)
                });
                if let Some(index) = same_form {
                    forms[index].push(row);
                } else {
                    forms.push(vec![row]);
                }
            }
            for form in forms {
                normalized_forms.push((canonical_mnemonic.clone(), form));
            }
        }
        normalized_forms.sort_by(|(left_name, left_rows), (right_name, right_rows)| {
            (left_name, left_rows[0].catalog_index).cmp(&(right_name, right_rows[0].catalog_index))
        });
        let mut supported_form_ids_by_mnemonic = BTreeMap::<String, Vec<String>>::new();
        for (mnemonic, form_rows) in &normalized_forms {
            if form_rows[0].supported_by_request {
                supported_form_ids_by_mnemonic
                    .entry(mnemonic.clone())
                    .or_default()
                    .push(format!(
                        "{}#catalog-row-{}",
                        mnemonic, form_rows[0].catalog_index
                    ));
            }
        }
        for forms in supported_form_ids_by_mnemonic.values_mut() {
            forms.sort();
        }
        let mut entries = Vec::with_capacity(normalized_forms.len());
        for (canonical_mnemonic, mut rows) in normalized_forms {
            rows.sort_by_key(|row| row.catalog_index);
            let mut metadata = rows[0].clone();
            metadata.mnemonic = canonical_mnemonic.clone();
            let catalog_indices = rows.iter().map(|row| row.catalog_index).collect::<Vec<_>>();
            let catalog_form_id = format!(
                "{}#catalog-row-{}",
                canonical_mnemonic, metadata.catalog_index
            );
            let supported_form_ids = supported_form_ids_by_mnemonic
                .get(&canonical_mnemonic)
                .cloned()
                .unwrap_or_default();
            let can_bind_catalog_form_by_mnemonic = supported_form_ids.len() == 1;
            let ambiguous_form_reason = format!(
                "this profile has multiple supported catalog forms for mnemonic `{canonical_mnemonic}` ({}), but existing randomized emitters accept mnemonic focus only and cannot select `{catalog_form_id}` independently",
                supported_form_ids.join(", ")
            );

            let mut extension_names = std::collections::BTreeSet::new();
            extension_names.insert(metadata.primary_extension.clone());
            extension_names.extend(metadata.required_extensions.iter().cloned());
            let instruction_extensions = extension_names
                .into_iter()
                .filter_map(|extension| extension_versions.get(&extension).cloned())
                .collect::<Vec<_>>();
            let scene_coverage = scenario_scenes
                .iter()
                .map(|scene| {
                    let families = instruction_slot_families_for_scene(
                        &metadata,
                        request,
                        &candidate_request,
                        &amo_domain,
                        &memory_domain,
                        &fp_domain,
                        &vector_domain,
                        &branch_domain,
                        can_bind_catalog_form_by_mnemonic,
                        scene,
                    );
                    let status = if !metadata.supported_by_request {
                        InstructionSceneConstructionStatus::ProfileUnsupported
                    } else if !scene.supported_by_request {
                        InstructionSceneConstructionStatus::PlatformUnsupported
                    } else if !can_bind_catalog_form_by_mnemonic {
                        InstructionSceneConstructionStatus::Unmodelled
                    } else if families.is_empty() {
                        InstructionSceneConstructionStatus::Unmodelled
                    } else {
                        InstructionSceneConstructionStatus::Constructible
                    };
                    let construction_reason = match status {
                        InstructionSceneConstructionStatus::Constructible => format!(
                            "the request-supported `{}` scene has a matching randomized slot family for this instruction form",
                            scene.variant
                        ),
                        InstructionSceneConstructionStatus::Unmodelled
                            if !can_bind_catalog_form_by_mnemonic => ambiguous_form_reason.clone(),
                        InstructionSceneConstructionStatus::Unmodelled
                            if scene.variant == "fp-rounding"
                                && metadata.family == InstructionPolicyFamily::FloatingPoint
                                && metadata
                                    .mnemonic
                                    .split('.')
                                    .any(|component| component == "h") =>
                        {
                            "the request supports this half-precision FP form, but fp-rounding only emits same-format arithmetic with one FP destination, two or three FP sources, and dynamic rounding; Zfhmin conversions seed supported Zfh arithmetic, while standalone conversions and other operand shapes remain UNMODELLED rather than profile-unsupported".into()
                        }
                        InstructionSceneConstructionStatus::Unmodelled => format!(
                            "the instruction and `{}` scene are supported, but no currently implemented randomized slot family emits this exact instruction form",
                            scene.variant
                        ),
                        InstructionSceneConstructionStatus::ProfileUnsupported => {
                            metadata.policy_reason.clone()
                        }
                        InstructionSceneConstructionStatus::PlatformUnsupported => {
                            scene_support_reason(request, scene.kind, &scene.variant)
                        }
                    };
                    let randomized_body_available = request.randomization
                        == FragmentRandomization::On
                        && request.body_length_range.max > 0;
                    let focus_matches = request
                        .focus_variant
                        .as_deref()
                        .is_some_and(|focus| {
                            focus == format!("{}::{}", scene.kind.as_str(), scene.variant)
                        });
                    let enabled_for_sampling = status
                        == InstructionSceneConstructionStatus::Constructible
                        && randomized_body_available
                        && scene.enabled_for_sampling;
                    let sampling_reason = if status
                        != InstructionSceneConstructionStatus::Constructible
                    {
                        format!("not sampled because construction status is {status:?}")
                    } else if !randomized_body_available {
                        "randomized slot operations are disabled or the maximum BODY budget is zero".into()
                    } else if !request
                        .kind_weights
                        .get(scene.kind.as_str())
                        .is_some_and(|weight| *weight > 0.0)
                    {
                        format!("kind `{}` has zero sampling weight", scene.kind.as_str())
                    } else if !scene.enabled_for_sampling {
                        scene.sampling_reason.clone()
                    } else if !focus_matches && request.focus_variant.is_some() {
                        format!(
                            "eligible as a companion scene; request focus `{}` is prioritized first",
                            request.focus_variant.as_deref().unwrap_or_default()
                        )
                    } else {
                        "enabled for randomized target sampling and prioritized first".into()
                    };
                    InstructionSceneConstructionCoverage {
                        scenario: scene.scenario,
                        kind: scene.kind,
                        variant: scene.variant.clone(),
                        status,
                        instruction_supported_by_request: metadata.supported_by_request,
                        scene_supported_by_request: scene.supported_by_request,
                        matches_focused_variant: focus_matches,
                        enabled_for_sampling,
                        sampling_reason,
                        constructible_slot_families: families,
                        construction_reason,
                    }
                })
                .collect();
            entries.push(FragmentInstructionGenerationCatalogEntry {
                canonical_mnemonic,
                catalog_form_id,
                catalog_indices,
                metadata,
                extension_versions: instruction_extensions,
                scene_coverage,
            });
        }

        let canonical_instruction_count = entries
            .iter()
            .map(|entry| entry.canonical_mnemonic.as_str())
            .collect::<BTreeSet<_>>()
            .len();
        let canonical_form_count = entries.len();
        let mut partitioned_indices = entries
            .iter()
            .flat_map(|entry| entry.catalog_indices.iter().copied())
            .collect::<Vec<_>>();
        partitioned_indices.sort_unstable();
        if partitioned_indices.len() != source_catalog_record_count
            || partitioned_indices
                .iter()
                .copied()
                .ne(0..source_catalog_record_count)
        {
            return Err(format!(
                "fragment instruction catalog normalization did not partition all source rows exactly once (expected {source_catalog_record_count}, got {})",
                partitioned_indices.len()
            ));
        }
        let mut status_counts =
            BTreeMap::<InstructionSceneConstructionStatus, (BTreeSet<usize>, usize)>::new();
        let mut sampling_disabled_scene_form_count = 0usize;
        for (form_index, entry) in entries.iter().enumerate() {
            for scene in &entry.scene_coverage {
                let counts = status_counts.entry(scene.status).or_default();
                counts.0.insert(form_index);
                counts.1 += 1;
                if scene.status == InstructionSceneConstructionStatus::Constructible
                    && !scene.enabled_for_sampling
                {
                    sampling_disabled_scene_form_count += 1;
                }
            }
        }
        let construction_status_counts = status_counts
            .into_iter()
            .map(
                |(status, (forms, scene_form_pair_count))| InstructionConstructionStatusCount {
                    status,
                    instruction_form_count: forms.len(),
                    scene_form_pair_count,
                },
            )
            .collect();

        Ok(Self {
            // Schema 3 preserves distinct catalog forms and separates
            // architecture-profile support from scene/platform support.
            schema_version: 3,
            catalog_repository: inventory.catalog_repository,
            catalog_branch: inventory.catalog_branch,
            catalog_commit: inventory.catalog_commit,
            xlen: request.xlen,
            enabled_extensions: request.enabled_extensions.iter().cloned().collect(),
            randomized_slots_enabled: request.randomization == FragmentRandomization::On
                && request.body_length_range.max > 0,
            source_catalog_record_count,
            canonical_instruction_count,
            canonical_form_count,
            duplicate_form_record_count: source_catalog_record_count
                .saturating_sub(canonical_form_count),
            duplicate_mnemonic_record_count: source_catalog_record_count
                .saturating_sub(canonical_instruction_count),
            instruction_identity_scope: format!(
                "one row per normalized instruction form, grouped only when form metadata agrees after normalizing source-row identity and excluding pairwise relation fields; distinct forms sharing one mnemonic remain separate. Form identity is anchored to the pinned catalog source row and revision. Proven semantic aliases and possible encoding overlaps are retained in metadata; missing identity remains unknown. {}",
                inventory.encoding_metadata_scope
            ),
            scenes: scenario_scenes,
            entries,
            construction_status_counts,
            sampling_disabled_scene_form_count,
        })
    }
}

fn scenario_sampling_reason(
    request: &FragmentProgramRequest,
    kind: FragmentKind,
    variant: &str,
    supported: bool,
    enabled: bool,
    kind_has_weight: bool,
    focus_matches: bool,
) -> String {
    if !supported {
        return scene_support_reason(request, kind, variant);
    }
    if !kind_has_weight {
        return format!("kind `{}` has zero sampling weight", kind.as_str());
    }
    if !enabled {
        return "scene is supported, but a request-specific selector did not enable it".into();
    }
    if focus_matches {
        format!("scene `{variant}` is prioritized first and remains in the sampling domain")
    } else if let Some(focus) = request.focus_variant.as_deref() {
        format!(
            "scene `{variant}` is eligible as a companion; request focus `{focus}` is prioritized first"
        )
    } else {
        format!("scene `{variant}` is enabled for sampling")
    }
}

fn scene_support_reason(
    request: &FragmentProgramRequest,
    kind: FragmentKind,
    variant: &str,
) -> String {
    let Some(shape) = super::kinds::variant_shapes(kind)
        .iter()
        .find(|shape| shape.name == variant)
    else {
        return format!("scene `{variant}` is not present in the implementation registry");
    };
    let required = shape.requires;
    let available = request.capabilities;
    let mut missing = Vec::new();
    for (needed, present, name) in [
        (
            required.misaligned_complete,
            available.misaligned_complete,
            "misaligned-complete byte effects",
        ),
        (required.lrsc, available.lrsc, "bounded LR/SC support"),
        (
            required.atomic_cas,
            available.atomic_cas,
            "guaranteed-success atomic CAS support",
        ),
        (
            required.code_patch,
            available.code_patch,
            "writable executable code slot and fence.i",
        ),
        (
            required.translation,
            available.translation,
            "stable page-table window and sfence.vma",
        ),
        (
            required.cache_block,
            available.cache_block,
            "whole-block content-preserving CMO",
        ),
        (
            required.fp,
            available.fp,
            "complete FP-state observation contract",
        ),
        (
            required.vector,
            available.vector,
            "complete Vector-state observation contract",
        ),
    ] {
        if needed && !present {
            missing.push(name);
        }
    }
    if !missing.is_empty() {
        return format!(
            "scene `{variant}` requires missing platform/observation contract(s): {}",
            missing.join(", ")
        );
    }
    if !request.execution_profile.admits_poll() {
        return format!(
            "scene `{variant}` requires disabled asynchronous interrupts and a handler without uncontrolled counter writes"
        );
    }
    let Some(shared_bytes) = super::kinds::required_shared_bytes(shape, request) else {
        return format!(
            "scene `{variant}` requires a supported profile with an attested cache-block size"
        );
    };
    if shared_bytes.max(8) > request.layout.shared_rw_size {
        return format!(
            "scene `{variant}` requires {} shared writable bytes, but the request provides {}",
            shared_bytes.max(8),
            request.layout.shared_rw_size
        );
    }
    let required_words = shape.control_words.saturating_add(4);
    if request.max_control_words < required_words {
        return format!(
            "scene `{variant}` requires {required_words} one-shot control words, but the request provides {}",
            request.max_control_words
        );
    }
    if !request.supports_variant_isa(variant, request.capabilities.cas_width_bytes) {
        return format!(
            "scene `{variant}` needs fixed instructions/extensions not supported by the active RV{} profile",
            request.xlen.bits()
        );
    }
    if variant == "dataflow-mesh"
        && (request.randomization != FragmentRandomization::On || request.body_length_range.max < 5)
    {
        return "dataflow-mesh requires randomized BODY generation with a maximum budget of at least five operations".into();
    }
    if variant == "forward-diamond"
        && (request.randomization != FragmentRandomization::On
            || request.body_length_range.max == 0)
    {
        return "forward-diamond requires a positive randomized BODY budget".into();
    }
    format!(
        "scene `{variant}` is outside the request's architecture, execution-profile, platform, memory-layout, or observation support domain"
    )
}

fn instruction_slot_families_for_scene(
    instruction: &InstructionPolicyInventoryRow,
    request: &FragmentProgramRequest,
    candidate_request: &FragmentProgramRequest,
    amo_domain: &std::collections::BTreeSet<String>,
    memory_domain: &std::collections::BTreeSet<String>,
    fp_domain: &std::collections::BTreeSet<String>,
    vector_domain: &std::collections::BTreeSet<String>,
    branch_domain: &std::collections::BTreeSet<String>,
    can_bind_catalog_form_by_mnemonic: bool,
    scene: &FragmentCatalogScene,
) -> Vec<InstructionRandomSlotFamily> {
    if !instruction.supported_by_request
        || !scene.supported_by_request
        || !can_bind_catalog_form_by_mnemonic
    {
        return Vec::new();
    }

    let mnemonic = &instruction.mnemonic;
    let mut families = Vec::new();
    if request
        .alu_ops
        .iter()
        .any(|operation| operation == mnemonic)
        && alu_slot_can_emit_for_request(candidate_request, mnemonic)
    {
        // `scene.supported_by_request` and `instruction.supported_by_request`
        // were derived from this same all-kinds candidate request above. The
        // ALU dataflow predicate below mirrors `variant_has_alu_slot`'s
        // opcode-specific rule, so re-calling it here would revalidate the
        // full request and rescan every selectable shape for every
        // instruction/scene pair.
        families.push(InstructionRandomSlotFamily::IntegerAlu);
    }
    if scene.kind == FragmentKind::PrivateMem && scene.variant == "private-memory-mix" {
        if amo_slot_can_emit_for_request(candidate_request, mnemonic, amo_domain) {
            families.push(InstructionRandomSlotFamily::OrdinaryAmo);
        }
        if memory_domain.contains(mnemonic)
            && scalar_memory_slot_can_emit_for_request(candidate_request, mnemonic)
        {
            families.push(InstructionRandomSlotFamily::ScalarMemory);
        }
    }
    if scene.kind == FragmentKind::OrderedShared
        && scene.variant == "fp-rounding"
        && fp_domain.contains(mnemonic)
    {
        families.push(InstructionRandomSlotFamily::FpArithmetic);
    }
    if scene.kind == FragmentKind::OrderedShared
        && scene.variant == "vector-frozen"
        && vector_domain.contains(mnemonic)
    {
        families.push(InstructionRandomSlotFamily::VectorArithmetic);
    }
    if scene.kind == FragmentKind::Reg
        && matches!(
            scene.variant.as_str(),
            "dependent-branch" | "forward-diamond"
        )
        && branch_domain.contains(mnemonic)
    {
        families.push(InstructionRandomSlotFamily::ConditionalBranch);
    }
    families
}

/// Compare the catalog-derived instruction-form fields while ignoring facts
/// that identify a particular source row or describe pairwise relationships
/// between rows. Request-derived support/policy fields are excluded because
/// they are not part of the architectural form itself.
fn same_normalized_catalog_form(
    left: &InstructionPolicyInventoryRow,
    right: &InstructionPolicyInventoryRow,
    canonical_mnemonic: &str,
) -> bool {
    left.mnemonic.eq_ignore_ascii_case(canonical_mnemonic)
        && right.mnemonic.eq_ignore_ascii_case(canonical_mnemonic)
        && left.isa_bases == right.isa_bases
        && left.primary_extension == right.primary_extension
        && left.required_extensions == right.required_extensions
        && left.assembly_syntax_kind == right.assembly_syntax_kind
        && left.assembly_syntax == right.assembly_syntax
        && left.encoding_bytes == right.encoding_bytes
        && left.instruction_version == right.instruction_version
        && left.instruction_version_provenance == right.instruction_version_provenance
        && left.primary_extension_version == right.primary_extension_version
        && left.encoding_match_pattern == right.encoding_match_pattern
        && left.encoding_mask_pattern == right.encoding_mask_pattern
        && left.encoding_bit_width == right.encoding_bit_width
        && left.encoding_variables == right.encoding_variables
        && left.pseudoinstructions == right.pseudoinstructions
        && left.family == right.family
        && left.semantics == right.semantics
        && left.memory_access == right.memory_access
        && left.operands == right.operands
        && left.fixed_operands == right.fixed_operands
}

impl FragmentCoverageReport {
    /// Sum actual source-manifest occurrences for one emitted kind and
    /// mnemonic across variants and harts. This is static emission evidence;
    /// use the scheduled-target execution fields for the limited runtime
    /// observations supplied by the runner.
    pub fn emitted_source_count_for(&self, kind: FragmentKind, mnemonic: &str) -> usize {
        self.emitted_mnemonic_kind_coverage
            .iter()
            .filter(|coverage| {
                coverage.kind == kind && coverage.mnemonic.eq_ignore_ascii_case(mnemonic)
            })
            .map(|coverage| coverage.emitted_count)
            .sum()
    }

    /// Report the complete implementation registry against a request. All
    /// variants are checked independently of their kind weight, while
    /// `enabled_for_sampling` reflects the request exactly.
    pub fn for_request(request: &FragmentProgramRequest) -> Result<Self, String> {
        Self::for_request_with_alias_representatives(request).map(|(report, _)| report)
    }

    fn for_request_with_alias_representatives(
        request: &FragmentProgramRequest,
    ) -> Result<(Self, BTreeMap<usize, usize>), String> {
        request.validate()?;

        let enabled_domain = selectable_variants_for_request(request);
        let mut all_kinds_request = unfocused_request(request);
        for kind in FragmentKind::ALL {
            all_kinds_request
                .kind_weights
                .insert(kind.as_str().to_string(), 1.0);
        }
        let supported_domain = selectable_variants_for_request(&all_kinds_request);

        let mut shapes = Vec::new();
        for kind in FragmentKind::ALL {
            for shape in variant_shapes(kind) {
                let scenario = FragmentScenario::ALL
                    .into_iter()
                    .find(|scenario| scenario.shape() == (kind, shape.name));
                shapes.push(FragmentShapeCoverage {
                    scenario,
                    kind,
                    variant: shape.name.to_string(),
                    implemented: true,
                    supported: supported_domain.iter().any(|(candidate_kind, candidate)| {
                        *candidate_kind == kind && candidate.name == shape.name
                    }),
                    matches_focused_variant: request
                        .focus_variant
                        .as_deref()
                        .is_some_and(|focus| focus == format!("{}::{}", kind.as_str(), shape.name)),
                    enabled_for_sampling: enabled_domain.iter().any(
                        |(candidate_kind, candidate)| {
                            *candidate_kind == kind && candidate.name == shape.name
                        },
                    ),
                    selected_instances: 0,
                    emitted_instances: 0,
                    executed_instances: None,
                });
            }
        }

        let instruction_inventory = InstructionPolicyInventory::for_request(request)?;
        let alias_representatives = semantic_alias_representatives(&instruction_inventory.rows);
        let supported_policy_status_counts =
            instruction_inventory.supported_policy_status_counts.clone();
        let catalog_repository = instruction_inventory.catalog_repository.clone();
        let catalog_branch = instruction_inventory.catalog_branch.clone();
        let catalog_commit = instruction_inventory.catalog_commit.clone();
        let persisted_instruction_inventory = instruction_inventory.clone();
        let instructions = supported_instruction_domain(
            instruction_inventory,
            request,
            &enabled_domain,
            &supported_domain,
        );
        let mut report = Self::with_counts(
            request.xlen,
            request.enabled_extensions.iter().cloned().collect(),
            catalog_repository,
            catalog_branch,
            catalog_commit,
            Some(persisted_instruction_inventory),
            shapes,
            instructions,
            supported_policy_status_counts,
            FragmentTargetSlotCoverage::default(),
            FragmentDataflowRoleCoverage::default(),
            FragmentDataflowRelationCoverage::default(),
            None,
            &alias_representatives,
        );
        report.scenario_slot_policies = build_scenario_slot_policy_coverage(
            &report.shapes,
            request.randomization,
            None,
        )?;
        Ok((report, alias_representatives))
    }

    /// Derive the stored request from the program manifest and add actual
    /// per-shape emission counts. Unsupported or unknown emitted records stay
    /// visible in the report so offline tooling can diagnose stale manifests.
    pub fn for_program(program: &ComposedFragmentProgram) -> Result<Self, String> {
        Self::for_record(&program.record)
    }

    /// Build the same report directly from a persisted manifest record. This
    /// keeps CLI and offline-manifest consumers independent of the in-memory
    /// composed-program wrapper.
    pub fn for_record(record: &FragmentPlanRecord) -> Result<Self, String> {
        let request: FragmentProgramRequest = serde_json::from_str(&record.generator_request)
            .map_err(|error| format!("invalid persisted fragment request: {error}"))?;
        if record.xlen != request.xlen {
            return Err(format!(
                "persisted fragment XLEN mismatch: record declares RV{} but generator request declares RV{}",
                record.xlen.bits(),
                request.xlen.bits(),
            ));
        }
        let (mut report, alias_representatives) =
            Self::for_request_with_alias_representatives(&request)?;

        let mut emitted_mnemonics = BTreeMap::<String, (usize, usize, usize, usize)>::new();
        for coverage in fragment_source_mnemonic_coverage(record) {
            let counts = emitted_mnemonics.entry(coverage.mnemonic).or_default();
            counts.0 += coverage.emitted_count;
            counts.1 += coverage.body_source_count;
            counts.2 += coverage.outside_body_source_count;
            counts.3 += coverage.system_code_source_count;
        }
        let catalogued: std::collections::BTreeSet<_> =
            crate::catalog_audit::checked_in_instruction_catalog()
                .iter()
                .map(|instruction| instruction.name.as_str())
                .collect();
        let mut ambiguous_form_mnemonics = BTreeSet::new();
        for (
            mnemonic,
            (
                emitted_source_count,
                body_source_count,
                outside_body_source_count,
                system_code_source_count,
            ),
        ) in emitted_mnemonics
        {
            let matching_catalog_forms = report
                .instructions
                .iter()
                .enumerate()
                .filter(|(_, coverage)| {
                    coverage.mnemonic == mnemonic && coverage.catalog_index.is_some()
                })
                .map(|(index, _)| index)
                .collect::<Vec<_>>();
            let supported_catalog_forms = matching_catalog_forms
                .iter()
                .copied()
                .filter(|index| report.instructions[*index].supported_by_request == Some(true))
                .collect::<Vec<_>>();
            let uniquely_attributable_form = match supported_catalog_forms.as_slice() {
                [index] => Some(*index),
                [] => match matching_catalog_forms.as_slice() {
                    [index] => Some(*index),
                    _ => None,
                },
                _ => None,
            };
            if let Some(index) = uniquely_attributable_form {
                let coverage = &mut report.instructions[index];
                coverage.emitted_source_count = emitted_source_count;
                coverage.body_source_count = body_source_count;
                coverage.outside_body_source_count = outside_body_source_count;
                coverage.system_code_source_count = system_code_source_count;
            } else {
                let is_catalogued = catalogued.contains(mnemonic.as_str());
                let has_ambiguous_forms =
                    !supported_catalog_forms.is_empty() || matching_catalog_forms.len() > 1;
                let matching_form_count = if supported_catalog_forms.is_empty() {
                    matching_catalog_forms.len()
                } else {
                    supported_catalog_forms.len()
                };
                if has_ambiguous_forms {
                    ambiguous_form_mnemonics.insert(mnemonic.clone());
                }
                report.instructions.push(FragmentInstructionCoverage {
                    supported_by_request: is_catalogued
                        .then(|| request.supports_instruction(&mnemonic)),
                    catalog_index: None,
                    primary_extension: None,
                    required_extensions: Vec::new(),
                    explicitly_focused_target: false,
                    eligible_random_alu_slot: false,
                    eligible_random_amo_slot: false,
                    eligible_random_memory_slot: false,
                    eligible_random_branch_slot: false,
                    eligible_random_fp_slot: false,
                    eligible_random_vector_slot: false,
                    random_slot_eligibility: Vec::new(),
                    policy_status: None,
                    policy_reason: has_ambiguous_forms.then(|| format!(
                        "the source manifest records mnemonic `{mnemonic}` only, but {matching_form_count} catalog forms share that spelling ({} supported by this request); source occurrences are retained here without attributing them to an exact form",
                        supported_catalog_forms.len(),
                    )),
                    csr_access_policy: None,
                    policy_family: None,
                    encoding_identity_status: None,
                    mnemonic,
                    catalogued: is_catalogued,
                    emitted_source_count,
                    randomized_body_source_count: 0,
                    body_source_count,
                    outside_body_source_count,
                    system_code_source_count,
                });
            }
        }
        report
            .instructions
            .sort_by(|left, right| left.mnemonic.cmp(&right.mnemonic));

        let mut emitted = BTreeMap::<(FragmentKind, String), usize>::new();
        for fragment in &record.fragments {
            *emitted
                .entry((fragment.kind, fragment.variant.clone()))
                .or_default() += 1;
        }

        for shape in &mut report.shapes {
            if let Some(count) = emitted.remove(&(shape.kind, shape.variant.clone())) {
                shape.selected_instances = count;
                shape.emitted_instances = count;
            }
        }
        for ((kind, variant), count) in emitted {
            report.shapes.push(FragmentShapeCoverage {
                scenario: None,
                kind,
                variant,
                implemented: false,
                supported: false,
                matches_focused_variant: false,
                enabled_for_sampling: false,
                selected_instances: count,
                emitted_instances: count,
                executed_instances: None,
            });
        }

        report
            .shapes
            .sort_by(|left, right| (left.kind, &left.variant).cmp(&(right.kind, &right.variant)));
        report.target_slot_coverage = target_slot_coverage(record, &report.instructions);
        let mut randomized_sites = BTreeMap::<String, usize>::new();
        for target in &report.target_slot_coverage.candidate_mnemonic_matches {
            *randomized_sites.entry(target.mnemonic.clone()).or_default() +=
                target.random_body_source_occurrences;
        }
        for instruction in &mut report.instructions {
            let randomized_source_count = randomized_sites
                .get(&instruction.mnemonic)
                .copied()
                .unwrap_or_default();
            instruction.randomized_body_source_count =
                if ambiguous_form_mnemonics.contains(&instruction.mnemonic) {
                    if instruction.catalog_index.is_none() && instruction.catalogued {
                        randomized_source_count
                    } else {
                        0
                    }
                } else {
                    randomized_source_count
                };
        }
        let (role_coverage, relation_coverage) = dataflow_coverage(record, &request);
        report.dataflow_role_coverage = role_coverage;
        report.dataflow_relation_coverage = relation_coverage;
        let scheduled_target_coverage =
            record
                .coverage_schedule
                .as_ref()
                .map(|schedule| ScheduledTargetCoverage {
                    target_id: schedule.target_id.clone(),
                    previous_count: schedule.previous_count,
                    selection_seed: schedule.selection_seed,
                    root_seed: schedule.root_seed,
                    candidate_attempt: schedule.candidate_attempt,
                    request_seed: schedule.request_seed,
                    selected: schedule.selected,
                    constructed: schedule.constructed,
                    emitted: schedule.emitted,
                    retired: schedule.retired,
                    normal_completed: schedule.normal_completed,
                    exception_skipped: None,
                    fully_observed: schedule.fully_observed,
                    compared: schedule.compared,
                    comparison_match: schedule.comparison_match,
                    reason: schedule.reason.clone(),
                });
        let mut report = Self::with_counts(
            report.xlen,
            report.enabled_extensions,
            report.catalog_repository,
            report.catalog_branch,
            report.catalog_commit,
            report.instruction_policy_inventory,
            report.shapes,
            report.instructions,
            report.supported_policy_status_counts,
            report.target_slot_coverage,
            report.dataflow_role_coverage,
            report.dataflow_relation_coverage,
            scheduled_target_coverage,
            &alias_representatives,
        );
        report.scenario_slot_policies = build_scenario_slot_policy_coverage(
            &report.shapes,
            request.randomization,
            Some(record),
        )?;
        report.emitted_mnemonic_kind_coverage = fragment_source_mnemonic_coverage(record);
        report.emission_cost_coverage = fragment_emission_cost_coverage(record);
        Ok(report)
    }

    fn with_counts(
        xlen: XLen,
        enabled_extensions: Vec<String>,
        catalog_repository: String,
        catalog_branch: String,
        catalog_commit: String,
        instruction_policy_inventory: Option<InstructionPolicyInventory>,
        shapes: Vec<FragmentShapeCoverage>,
        instructions: Vec<FragmentInstructionCoverage>,
        supported_policy_status_counts: Vec<InstructionPolicyStatusCount>,
        target_slot_coverage: FragmentTargetSlotCoverage,
        dataflow_role_coverage: FragmentDataflowRoleCoverage,
        dataflow_relation_coverage: FragmentDataflowRelationCoverage,
        scheduled_target_coverage: Option<ScheduledTargetCoverage>,
        alias_representatives: &BTreeMap<usize, usize>,
    ) -> Self {
        let implemented_shape_count = shapes.iter().filter(|shape| shape.implemented).count();
        let supported_shape_count = shapes.iter().filter(|shape| shape.supported).count();
        let enabled_shape_count = shapes
            .iter()
            .filter(|shape| shape.enabled_for_sampling)
            .count();
        let emitted_shape_count = shapes
            .iter()
            .filter(|shape| shape.emitted_instances > 0)
            .count();
        let emitted_instance_count = shapes.iter().map(|shape| shape.emitted_instances).sum();
        let selected_shape_count = shapes
            .iter()
            .filter(|shape| shape.selected_instances > 0)
            .count();
        let selected_instance_count = shapes.iter().map(|shape| shape.selected_instances).sum();
        let emitted_unsupported_shape_count = shapes
            .iter()
            .filter(|shape| shape.emitted_instances > 0 && !shape.supported)
            .count();
        let emitted_disabled_shape_count = shapes
            .iter()
            .filter(|shape| {
                shape.emitted_instances > 0 && shape.supported && !shape.enabled_for_sampling
            })
            .count();
        let supported_catalog_mnemonic_count = distinct_mnemonic_count(
            instructions
                .iter()
                .filter(|instruction| instruction.supported_by_request == Some(true)),
        );
        let eligible_random_alu_slot_mnemonic_count = distinct_mnemonic_count(
            instructions
                .iter()
                .filter(|instruction| instruction.eligible_random_alu_slot),
        );
        let eligible_random_amo_slot_mnemonic_count = distinct_mnemonic_count(
            instructions
                .iter()
                .filter(|instruction| instruction.eligible_random_amo_slot),
        );
        let eligible_random_memory_slot_mnemonic_count = distinct_mnemonic_count(
            instructions
                .iter()
                .filter(|instruction| instruction.eligible_random_memory_slot),
        );
        let eligible_random_fp_slot_mnemonic_count = distinct_mnemonic_count(
            instructions
                .iter()
                .filter(|instruction| instruction.eligible_random_fp_slot),
        );
        let eligible_random_vector_slot_mnemonic_count = distinct_mnemonic_count(
            instructions
                .iter()
                .filter(|instruction| instruction.eligible_random_vector_slot),
        );
        let eligible_random_branch_slot_mnemonic_count = distinct_mnemonic_count(
            instructions
                .iter()
                .filter(|instruction| instruction.eligible_random_branch_slot),
        );
        let randomized_sites_by_mnemonic = instructions
            .iter()
            .filter(|instruction| instruction.randomized_body_source_count > 0)
            .map(|instruction| {
                (
                    instruction.mnemonic.to_ascii_lowercase(),
                    instruction.randomized_body_source_count,
                )
            })
            .collect::<BTreeMap<_, _>>();
        let randomized_body_mnemonic_count = randomized_sites_by_mnemonic.len();
        let randomized_body_source_occurrences = randomized_sites_by_mnemonic.values().sum();
        let emitted_supported_mnemonic_count =
            distinct_mnemonic_count(instructions.iter().filter(|instruction| {
                instruction.emitted_source_count > 0
                    && instruction.supported_by_request == Some(true)
            }));
        let emitted_unsupported_mnemonic_count =
            distinct_mnemonic_count(instructions.iter().filter(|instruction| {
                instruction.emitted_source_count > 0
                    && instruction.supported_by_request == Some(false)
            }));
        let supported_not_emitted_mnemonic_count =
            distinct_mnemonic_count(instructions.iter().filter(|instruction| {
                instruction.supported_by_request == Some(true)
                    && instruction.emitted_source_count == 0
            }));
        let emitted_uncatalogued_mnemonic_count =
            distinct_mnemonic_count(instructions.iter().filter(|instruction| {
                instruction.emitted_source_count > 0 && !instruction.catalogued
            }));
        let mut emitted_by_policy_status =
            BTreeMap::<InstructionPolicyStatus, (usize, usize)>::new();
        let mut emitted_policy_mnemonics = BTreeSet::new();
        for instruction in &instructions {
            let (Some(status), true) = (instruction.policy_status, instruction.catalogued) else {
                continue;
            };
            if instruction.emitted_source_count == 0 {
                continue;
            }
            if !emitted_policy_mnemonics.insert((status, instruction.mnemonic.to_ascii_lowercase()))
            {
                continue;
            }
            let counts = emitted_by_policy_status.entry(status).or_default();
            counts.0 += 1;
            counts.1 += instruction.emitted_source_count;
        }
        let emitted_policy_status_counts = emitted_by_policy_status
            .into_iter()
            .map(|(status, (emitted_mnemonic_count, emitted_source_count))| {
                InstructionPolicyEmissionCount {
                    status,
                    emitted_mnemonic_count,
                    emitted_source_count,
                }
            })
            .collect();
        let mut encoding_identity_counts =
            BTreeMap::<InstructionPolicyEncodingIdentityStatus, (usize, usize)>::new();
        for instruction in &instructions {
            let (Some(status), true) =
                (instruction.encoding_identity_status, instruction.catalogued)
            else {
                continue;
            };
            let counts = encoding_identity_counts.entry(status).or_default();
            counts.0 += 1;
            if instruction.supported_by_request == Some(true) {
                counts.1 += 1;
            }
        }
        let encoding_identity_status_counts = encoding_identity_counts
            .into_iter()
            .map(
                |(status, (catalog_record_count, supported_catalog_record_count))| {
                    InstructionPolicyEncodingIdentityCount {
                        status,
                        catalog_record_count,
                        supported_catalog_record_count,
                    }
                },
            )
            .collect();
        let csr_target_policies = instruction_policy_inventory
            .as_ref()
            .map(|inventory| inventory.csr_target_policies.clone())
            .unwrap_or_default();
        let csr_target_policy_status_counts = instruction_policy_inventory
            .as_ref()
            .map(|inventory| inventory.csr_target_policy_status_counts.clone())
            .unwrap_or_default();
        let instruction_family_coverage =
            family_coverage(&instructions, &target_slot_coverage, alias_representatives);
        let instruction_extension_coverage =
            extension_coverage(&instructions, &target_slot_coverage);

        Self {
            xlen,
            enabled_extensions,
            catalog_repository,
            catalog_branch,
            catalog_commit,
            instruction_policy_inventory,
            implemented_shape_count,
            supported_shape_count,
            enabled_shape_count,
            emitted_shape_count,
            emitted_instance_count,
            selected_shape_count,
            selected_instance_count,
            emitted_mnemonic_kind_coverage: Vec::new(),
            emitted_unsupported_shape_count,
            emitted_disabled_shape_count,
            supported_catalog_mnemonic_count,
            eligible_random_alu_slot_mnemonic_count,
            eligible_random_amo_slot_mnemonic_count,
            eligible_random_memory_slot_mnemonic_count,
            eligible_random_fp_slot_mnemonic_count,
            eligible_random_vector_slot_mnemonic_count,
            eligible_random_branch_slot_mnemonic_count,
            emitted_supported_mnemonic_count,
            emitted_unsupported_mnemonic_count,
            supported_not_emitted_mnemonic_count,
            emitted_uncatalogued_mnemonic_count,
            randomized_body_mnemonic_count,
            randomized_body_source_occurrences,
            supported_policy_status_counts,
            encoding_identity_status_counts,
            csr_target_policies,
            csr_target_policy_status_counts,
            emitted_policy_status_counts,
            instruction_family_coverage,
            instruction_extension_coverage,
            target_slot_coverage,
            dataflow_role_coverage,
            dataflow_relation_coverage,
            scheduled_target_coverage,
            emission_cost_coverage: FragmentEmissionCostCoverage::default(),
            scenario_slot_policies: Vec::new(),
            shapes,
            instructions,
        }
    }
}

fn fragment_emission_cost_coverage(record: &FragmentPlanRecord) -> FragmentEmissionCostCoverage {
    let mut coverage = FragmentEmissionCostCoverage {
        accounting_version: Some(2),
        candidate_rejection_total: record
            .candidate_rejections
            .as_ref()
            .map(|summary| summary.total_count)
            .unwrap_or_default(),
        candidate_rejection_examples: record
            .candidate_rejections
            .as_ref()
            .map(|summary| summary.details.iter().take(8).cloned().collect())
            .unwrap_or_default(),
        ..FragmentEmissionCostCoverage::default()
    };
    if let Some(normal_completed) = record
        .coverage_schedule
        .as_ref()
        .and_then(|schedule| schedule.normal_completed)
    {
        coverage.scheduled_target_normal_completion_observations = 1;
        coverage.scheduled_target_normal_completed_count = if normal_completed { 1 } else { 0 };
    }

    for fragment in &record.fragments {
        coverage.instance_count += 1;
        let scene_value = fragment
            .scene_ir_json
            .as_deref()
            .and_then(|json| serde_json::from_str::<serde_json::Value>(json).ok())
            ;
        let scene_roles = scene_value
            .as_ref()
            .and_then(|scene| scene.get("dataflow_sites"))
            .and_then(serde_json::Value::as_array)
            .cloned();
        let role_evidence_available = scene_roles.is_some()
            && fragment.instruction_manifest.iter().enumerate().all(|(hart, instructions)| {
                fragment
                    .instruction_roles
                    .get(hart)
                    .is_some_and(|roles| roles.len() == instructions.len())
            });
        if role_evidence_available {
            coverage.role_evidence_available_instance_count += 1;
        } else {
            coverage.role_evidence_unavailable_instance_count += 1;
        }

        let mut instance = FragmentInstanceEmissionCost {
            instance_id: fragment.instance_id,
            order_index: fragment.order_index,
            kind: fragment.kind,
            variant: fragment.variant.clone(),
            total_traceable_source_occurrences: 0,
            init_source_occurrences: 0,
            ready_done_shell_source_occurrences: 0,
            fixed_body_source_occurrences: 0,
            randomized_body_source_occurrences: 0,
            poll_source_occurrences: 0,
            retry_source_occurrences: 0,
            expected_trap_source_occurrences: 0,
            producer_site_occurrences: 0,
            target_site_occurrences: 0,
            consumer_site_occurrences: 0,
            independent_pressure_site_occurrences: 0,
            randomized_producer_site_occurrences: 0,
            randomized_target_site_occurrences: 0,
            randomized_consumer_site_occurrences: 0,
            randomized_independent_pressure_site_occurrences: 0,
            system_code_version_count: 0,
            system_code_artifact_source_occurrences: 0,
            random_system_code_alu_source_occurrences: 0,
            fixed_system_code_version_count: 0,
            role_evidence_available,
            role_sites: Vec::new(),
            harts: Vec::new(),
        };

        if let Some(system) = &fragment.system {
            for version in &system.code_versions {
                instance.system_code_version_count += 1;
                instance.system_code_artifact_source_occurrences += version.instructions.len();
                if version.mode
                    == riscv_instruction_types::FragmentCodeVersionMode::Random
                    && version.randomization_planned
                    && version.randomization_emitted
                {
                    instance.random_system_code_alu_source_occurrences +=
                        version.random_alu_instruction_count;
                }
                if version.mode
                    == riscv_instruction_types::FragmentCodeVersionMode::Fixed
                {
                    instance.fixed_system_code_version_count += 1;
                }
            }
        }

        for hart in 0..fragment.instruction_manifest.len() {
            let instructions = &fragment.instruction_manifest[hart];
            let total = instructions.len();
            let seal = fragment.seals.get(hart);
            let valid_seal = seal.filter(|seal| {
                seal.init_end <= seal.body_start
                    && seal.body_start <= seal.body_end
                    && seal.body_end <= seal.end
                    && seal.end <= total
            });
            let roles = fragment.instruction_roles.get(hart);
            let mut hart_cost = FragmentHartEmissionCost {
                hart_id: hart as u32,
                total_traceable_source_occurrences: total,
                ..FragmentHartEmissionCost::default()
            };

            if let Some(seal) = valid_seal {
                let body_len = seal.body_end - seal.body_start;
                hart_cost.init_source_occurrences = seal.init_end;
                hart_cost.ready_done_shell_source_occurrences = total
                    .saturating_sub(seal.init_end)
                    .saturating_sub(body_len);
                if let Some(roles) = roles.filter(|roles| roles.len() == total) {
                    hart_cost.randomized_body_source_occurrences =
                        (seal.body_start..seal.body_end)
                            .filter(|ordinal| {
                                roles.get(*ordinal)
                                    == Some(&riscv_instruction_types::FragmentInstructionRole::RandomBody)
                            })
                            .count();
                    hart_cost.fixed_body_source_occurrences = body_len
                        .saturating_sub(hart_cost.randomized_body_source_occurrences);
                    hart_cost.poll_source_occurrences = (seal.body_start..seal.body_end)
                        .filter(|ordinal| {
                            roles.get(*ordinal)
                                == Some(&riscv_instruction_types::FragmentInstructionRole::Poll)
                        })
                        .count();
                    hart_cost.retry_source_occurrences = (seal.body_start..seal.body_end)
                        .filter(|ordinal| {
                            roles.get(*ordinal)
                                == Some(&riscv_instruction_types::FragmentInstructionRole::Retry)
                        })
                        .count();
                    hart_cost.expected_trap_source_occurrences =
                        (seal.body_start..seal.body_end)
                            .filter(|ordinal| {
                                roles.get(*ordinal)
                                    == Some(&riscv_instruction_types::FragmentInstructionRole::ExpectedTrap)
                            })
                            .count();

                    let (role_sites, role_counts) = dataflow_role_site_costs(
                        scene_roles.as_deref(),
                        hart as u32,
                        seal,
                        roles,
                        scene_value.as_ref(),
                    );
                    hart_cost.role_sites = role_sites;
                    hart_cost.producer_site_occurrences = role_counts.producer;
                    hart_cost.target_site_occurrences = role_counts.target;
                    hart_cost.consumer_site_occurrences = role_counts.consumer;
                    hart_cost.independent_pressure_site_occurrences = role_counts.pressure;
                    hart_cost.randomized_producer_site_occurrences =
                        role_counts.randomized_producer;
                    hart_cost.randomized_target_site_occurrences = role_counts.randomized_target;
                    hart_cost.randomized_consumer_site_occurrences =
                        role_counts.randomized_consumer;
                    hart_cost.randomized_independent_pressure_site_occurrences =
                        role_counts.randomized_pressure;
                }
            }

            instance.total_traceable_source_occurrences +=
                hart_cost.total_traceable_source_occurrences;
            instance.init_source_occurrences += hart_cost.init_source_occurrences;
            instance.ready_done_shell_source_occurrences +=
                hart_cost.ready_done_shell_source_occurrences;
            instance.fixed_body_source_occurrences += hart_cost.fixed_body_source_occurrences;
            instance.randomized_body_source_occurrences +=
                hart_cost.randomized_body_source_occurrences;
            instance.poll_source_occurrences += hart_cost.poll_source_occurrences;
            instance.retry_source_occurrences += hart_cost.retry_source_occurrences;
            instance.expected_trap_source_occurrences +=
                hart_cost.expected_trap_source_occurrences;
            instance.producer_site_occurrences += hart_cost.producer_site_occurrences;
            instance.target_site_occurrences += hart_cost.target_site_occurrences;
            instance.consumer_site_occurrences += hart_cost.consumer_site_occurrences;
            instance.independent_pressure_site_occurrences +=
                hart_cost.independent_pressure_site_occurrences;
            instance.randomized_producer_site_occurrences +=
                hart_cost.randomized_producer_site_occurrences;
            instance.randomized_target_site_occurrences +=
                hart_cost.randomized_target_site_occurrences;
            instance.randomized_consumer_site_occurrences +=
                hart_cost.randomized_consumer_site_occurrences;
            instance.randomized_independent_pressure_site_occurrences +=
                hart_cost.randomized_independent_pressure_site_occurrences;
            instance.role_sites.extend(hart_cost.role_sites.iter().cloned());
            instance.harts.push(hart_cost);
        }

        coverage.total_traceable_source_occurrences +=
            instance.total_traceable_source_occurrences;
        coverage.init_source_occurrences += instance.init_source_occurrences;
        coverage.ready_done_shell_source_occurrences +=
            instance.ready_done_shell_source_occurrences;
        coverage.fixed_body_source_occurrences += instance.fixed_body_source_occurrences;
        coverage.randomized_body_source_occurrences +=
            instance.randomized_body_source_occurrences;
        coverage.poll_source_occurrences += instance.poll_source_occurrences;
        coverage.retry_source_occurrences += instance.retry_source_occurrences;
        coverage.expected_trap_source_occurrences +=
            instance.expected_trap_source_occurrences;
        coverage.producer_site_occurrences += instance.producer_site_occurrences;
        coverage.target_site_occurrences += instance.target_site_occurrences;
        coverage.consumer_site_occurrences += instance.consumer_site_occurrences;
        coverage.independent_pressure_site_occurrences +=
            instance.independent_pressure_site_occurrences;
        coverage.randomized_producer_site_occurrences +=
            instance.randomized_producer_site_occurrences;
        coverage.randomized_target_site_occurrences +=
            instance.randomized_target_site_occurrences;
        coverage.randomized_consumer_site_occurrences +=
            instance.randomized_consumer_site_occurrences;
        coverage.randomized_independent_pressure_site_occurrences +=
            instance.randomized_independent_pressure_site_occurrences;
        coverage.system_code_version_count += instance.system_code_version_count;
        coverage.system_code_artifact_source_occurrences +=
            instance.system_code_artifact_source_occurrences;
        coverage.random_system_code_alu_source_occurrences +=
            instance.random_system_code_alu_source_occurrences;
        coverage.fixed_system_code_version_count += instance.fixed_system_code_version_count;
        coverage.instances.push(instance);
    }

    coverage
}

#[derive(Debug, Default)]
struct FragmentDataflowSiteCounts {
    producer: usize,
    target: usize,
    consumer: usize,
    pressure: usize,
    randomized_producer: usize,
    randomized_target: usize,
    randomized_consumer: usize,
    randomized_pressure: usize,
}

fn sealed_role_label(role: riscv_instruction_types::FragmentInstructionRole) -> &'static str {
    use riscv_instruction_types::FragmentInstructionRole as Role;
    match role {
        Role::RandomBody => "RANDOM_BODY",
        Role::MustNotRetire => "MUST_NOT_RETIRE",
        Role::RequiredStep => "REQUIRED_STEP",
        Role::Poll => "POLL",
        Role::ExpectedTrap => "EXPECTED_TRAP",
        Role::Retry => "RETRY",
    }
}

fn dataflow_role_site_costs(
    sites: Option<&[serde_json::Value]>,
    hart_id: u32,
    seal: &riscv_instruction_types::FragmentHartSealRecord,
    instruction_roles: &[riscv_instruction_types::FragmentInstructionRole],
    scene: Option<&serde_json::Value>,
) -> (Vec<FragmentRoleSiteCost>, FragmentDataflowSiteCounts) {
    let emitter_spans = scene
        .and_then(|scene| scene.get("emitter_spans"))
        .and_then(serde_json::Value::as_array);
    let mut roles_by_ordinal = BTreeMap::<usize, BTreeSet<String>>::new();
    if let Some(sites) = sites {
        for site in sites {
            if site.get("hart_id").and_then(serde_json::Value::as_u64)
                != Some(u64::from(hart_id))
            {
                continue;
            }
            let Some(ordinal) = site
                .get("ordinal")
                .and_then(serde_json::Value::as_u64)
                .and_then(|ordinal| usize::try_from(ordinal).ok())
            else {
                continue;
            };
            if ordinal < seal.body_start || ordinal >= seal.body_end {
                continue;
            }
            let Some(site_roles) = site
                .get("roles")
                .and_then(serde_json::Value::as_array)
            else {
                continue;
            };
            let entry = roles_by_ordinal.entry(ordinal).or_default();
            entry.extend(
                site_roles
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_string),
            );
        }
    }

    let mut counts = FragmentDataflowSiteCounts::default();
    let mut result = Vec::with_capacity(roles_by_ordinal.len());
    for (ordinal, dataflow_roles) in roles_by_ordinal {
        let Some(instruction_role) = instruction_roles.get(ordinal).copied() else {
            continue;
        };
        let randomized = instruction_role
            == riscv_instruction_types::FragmentInstructionRole::RandomBody;
        let has_role = |names: &[&str]| names.iter().any(|name| dataflow_roles.contains(*name));
        let producer = has_role(&["Producer"]);
        let target = has_role(&["FocusedTarget", "RandomizedTarget"]);
        let consumer = has_role(&["Consumer"]);
        let pressure = has_role(&["IndependentPressure"]);
        counts.producer += if producer { 1 } else { 0 };
        counts.target += if target { 1 } else { 0 };
        counts.consumer += if consumer { 1 } else { 0 };
        counts.pressure += if pressure { 1 } else { 0 };
        if randomized {
            counts.randomized_producer += if producer { 1 } else { 0 };
            counts.randomized_target += if target { 1 } else { 0 };
            counts.randomized_consumer += if consumer { 1 } else { 0 };
            counts.randomized_pressure += if pressure { 1 } else { 0 };
        }
        result.push(FragmentRoleSiteCost {
            hart_id,
            ordinal,
            dataflow_roles: dataflow_roles.into_iter().collect(),
            instruction_role: sealed_role_label(instruction_role).to_string(),
            in_body: true,
            span_ids: emitter_spans
                .into_iter()
                .flatten()
                .filter(|span| {
                    span.get("hart_id").and_then(serde_json::Value::as_u64)
                        == Some(u64::from(hart_id))
                        && span
                            .get("first_ordinal")
                            .and_then(serde_json::Value::as_u64)
                            .and_then(|first| usize::try_from(first).ok())
                            .is_some_and(|first| ordinal >= first)
                        && span
                            .get("end_ordinal")
                            .and_then(serde_json::Value::as_u64)
                            .and_then(|end| usize::try_from(end).ok())
                            .is_some_and(|end| ordinal < end)
                })
                .filter_map(|span| span.get("slot_id").and_then(serde_json::Value::as_str))
                .map(str::to_string)
                .collect(),
        });
    }
    (result, counts)
}

fn distinct_mnemonic_count<'a>(
    instructions: impl Iterator<Item = &'a FragmentInstructionCoverage>,
) -> usize {
    instructions
        .map(|instruction| instruction.mnemonic.to_ascii_lowercase())
        .collect::<BTreeSet<_>>()
        .len()
}

/// Map every catalog row to the lowest row ID in its proven semantic-alias
/// component. Rows with unknown alias metadata retain their own identity.
fn semantic_alias_representatives(
    rows: &[InstructionPolicyInventoryRow],
) -> BTreeMap<usize, usize> {
    let mut neighbors = BTreeMap::<usize, BTreeSet<usize>>::new();
    for row in rows {
        neighbors.entry(row.catalog_index).or_default();
        let Some(aliases) = row.semantic_alias_catalog_indices.as_ref() else {
            continue;
        };
        for alias in aliases {
            neighbors
                .entry(row.catalog_index)
                .or_default()
                .insert(*alias);
            neighbors
                .entry(*alias)
                .or_default()
                .insert(row.catalog_index);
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

fn functional_coverage_identity(
    instruction: &FragmentInstructionCoverage,
    alias_representatives: &BTreeMap<usize, usize>,
) -> String {
    instruction
        .catalog_index
        .map(|catalog_index| {
            format!(
                "catalog:{}",
                alias_representatives
                    .get(&catalog_index)
                    .copied()
                    .unwrap_or(catalog_index)
            )
        })
        .unwrap_or_else(|| format!("mnemonic:{}", instruction.mnemonic.to_ascii_lowercase()))
}

fn family_coverage(
    instructions: &[FragmentInstructionCoverage],
    target_slots: &FragmentTargetSlotCoverage,
    alias_representatives: &BTreeMap<usize, usize>,
) -> Vec<InstructionFamilyCoverage> {
    let mut counts = BTreeMap::<InstructionPolicyFamily, InstructionFamilyCoverage>::new();
    let mut ordinary_candidates = BTreeSet::<(InstructionPolicyFamily, String)>::new();
    let mut ordinary_body_functions = BTreeSet::<(InstructionPolicyFamily, String)>::new();
    let mut randomized_slot_eligible = BTreeSet::<(InstructionPolicyFamily, String)>::new();
    let mut randomized_body_functions = BTreeSet::<(InstructionPolicyFamily, String)>::new();
    for instruction in instructions {
        let Some(family) = instruction.policy_family else {
            continue;
        };
        let identity = functional_coverage_identity(instruction, alias_representatives);
        let count = counts
            .entry(family)
            .or_insert_with(|| InstructionFamilyCoverage {
                family: format!("{family:?}"),
                ..InstructionFamilyCoverage::default()
            });
        count.catalog_instruction_count += 1;
        if instruction.supported_by_request == Some(true) {
            count.supported_instruction_count += 1;
        }
        if instruction.explicitly_focused_target {
            count.explicitly_focused_target_records += 1;
        }
        let ordinary_candidate = instruction.supported_by_request == Some(true)
            && matches!(
                instruction.policy_status,
                Some(
                    InstructionPolicyStatus::Direct
                        | InstructionPolicyStatus::DomainRestricted
                        | InstructionPolicyStatus::CapsuleRequired
                        | InstructionPolicyStatus::EnvControlled
                )
            );
        if ordinary_candidate && ordinary_candidates.insert((family, identity.clone())) {
            count.ordinary_function_candidate_count += 1;
        }
        if ordinary_candidate {
            if instruction.body_source_count > 0 {
                if ordinary_body_functions.insert((family, identity.clone())) {
                    count.ordinary_function_body_mnemonic_count += 1;
                }
                count.ordinary_function_body_source_occurrences += instruction.body_source_count;
            }
        }
        let slot_eligible = instruction
            .random_slot_eligibility
            .iter()
            .any(|slot| slot.eligible);
        if slot_eligible && randomized_slot_eligible.insert((family, identity.clone())) {
            count.randomized_slot_eligible_count += 1;
        }
        if instruction.randomized_body_source_count > 0 {
            if randomized_body_functions.insert((family, identity)) {
                count.randomized_body_mnemonic_count += 1;
            }
            count.randomized_body_source_occurrences += instruction.randomized_body_source_count;
        }
        count.body_source_occurrences += instruction.body_source_count;
    }

    let slot_family = |family: &str| match family {
        "IntegerAlu" => Some(InstructionPolicyFamily::GprArithmetic),
        "ScalarMemory" => Some(InstructionPolicyFamily::ScalarMemory),
        "OrdinaryAmo" => Some(InstructionPolicyFamily::Atomic),
        "FpArithmetic" => Some(InstructionPolicyFamily::FloatingPoint),
        "VectorArithmetic" => Some(InstructionPolicyFamily::Vector),
        "ConditionalBranch" => Some(InstructionPolicyFamily::BranchJump),
        _ => None,
    };
    for target in &target_slots.candidate_mnemonic_matches {
        if !target.eligible_by_request {
            continue;
        }
        let Some(family) = slot_family(&target.family) else {
            continue;
        };
        if let Some(count) = counts.get_mut(&family) {
            count.candidate_matching_body_source_occurrences +=
                target.candidate_matching_source_occurrences;
        }
    }
    counts.into_values().collect()
}

fn extension_coverage(
    instructions: &[FragmentInstructionCoverage],
    target_slots: &FragmentTargetSlotCoverage,
) -> Vec<InstructionExtensionCoverage> {
    let catalog = crate::catalog_audit::checked_in_extension_catalog();
    let mut counts = BTreeMap::<String, InstructionExtensionCoverage>::new();
    let mut unique_owner_by_mnemonic = BTreeMap::<&str, Option<&str>>::new();

    for instruction in instructions.iter().filter(|row| row.catalogued) {
        let (Some(extension), Some(_catalog_index)) = (
            instruction.primary_extension.as_deref(),
            instruction.catalog_index,
        ) else {
            continue;
        };
        let count =
            counts
                .entry(extension.to_string())
                .or_insert_with(|| InstructionExtensionCoverage {
                    extension: extension.to_string(),
                    catalog_extension_version: catalog
                        .extensions
                        .iter()
                        .find(|metadata| metadata.name.as_str() == extension)
                        .and_then(|metadata| metadata.version.clone()),
                    ..InstructionExtensionCoverage::default()
                });
        count.catalog_instruction_records += 1;
        if instruction.supported_by_request == Some(true) {
            count.request_supported_records += 1;
            if instruction.emitted_source_count == 0 {
                count.supported_not_emitted_records += 1;
            }
        }
        if instruction.explicitly_focused_target {
            count.explicitly_focused_target_records += 1;
        }
        if instruction
            .random_slot_eligibility
            .iter()
            .any(|slot| slot.eligible)
        {
            count.randomized_slot_eligible_records += 1;
        }
        if instruction.emitted_source_count > 0 {
            count.static_emitted_source_records += 1;
            count.static_emitted_source_occurrences += instruction.emitted_source_count;
        }
        if instruction.body_source_count > 0 {
            count.static_body_source_records += 1;
            count.static_body_source_occurrences += instruction.body_source_count;
        }

        match unique_owner_by_mnemonic.entry(&instruction.mnemonic) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(Some(extension));
            }
            std::collections::btree_map::Entry::Occupied(mut entry) => {
                // If a future catalog revision has multiple forms under one
                // source mnemonic, the source line alone cannot identify which
                // row emitted it. Keep that target evidence unattributed.
                entry.insert(None);
            }
        }
    }

    for target in &target_slots.candidate_mnemonic_matches {
        if !target.eligible_by_request {
            continue;
        }
        let Some(Some(extension)) = unique_owner_by_mnemonic.get(target.mnemonic.as_str()) else {
            continue;
        };
        if let Some(count) = counts.get_mut(*extension) {
            count.candidate_matching_target_source_occurrences +=
                target.candidate_matching_source_occurrences;
            count.randomized_target_source_occurrences += target.random_body_source_occurrences;
        }
    }

    counts.into_values().collect()
}

fn target_slot_coverage(
    record: &FragmentPlanRecord,
    instructions: &[FragmentInstructionCoverage],
) -> FragmentTargetSlotCoverage {
    let mut result = FragmentTargetSlotCoverage::default();
    let mut planned_families = BTreeMap::<String, FragmentTargetFamilyCoverage>::new();
    let mut materialized_targets =
        BTreeMap::<(String, String), (usize, BTreeMap<u32, usize>, BTreeMap<u32, usize>)>::new();

    for fragment in &record.fragments {
        let Some(scene_json) = fragment.scene_ir_json.as_deref() else {
            result.scene_metadata_unavailable_fragment_count += 1;
            continue;
        };
        let Ok(scene) = serde_json::from_str::<PersistedSceneInstance>(scene_json) else {
            result.scene_metadata_unavailable_fragment_count += 1;
            continue;
        };
        let (Some(slot_support), Some(target_slots)) = (scene.slot_support, scene.target_slots)
        else {
            // Older Scene/Slot JSON can deserialize structurally while still
            // lacking the exact target-slot fields needed for this report.
            result.scene_metadata_unavailable_fragment_count += 1;
            continue;
        };
        result.scene_metadata_fragment_count += 1;

        // Scene-level support is derived from the request's maximum budget.
        // It is not active for an individual instance whose sampled budget is
        // zero, even if fixed instructions in its BODY happen to use a
        // candidate mnemonic. Keep the metadata row, but do not report it as
        // an active random-slot instance or accept its candidate matches.
        let active_random_slot = fragment.body_length > 0
            && slot_support.randomization_requested
            && slot_support.builder_has_random_slot;
        if !active_random_slot {
            continue;
        }

        for family in slot_support.target_families {
            let entry = planned_families.entry(family.clone()).or_insert_with(|| {
                FragmentTargetFamilyCoverage {
                    family,
                    ..FragmentTargetFamilyCoverage::default()
                }
            });
            entry.planned_fragment_instances += 1;
        }

        let mut traceable_by_hart = BTreeMap::<u32, Vec<(usize, String)>>::new();
        for (hart_index, source_instructions) in fragment.instruction_manifest.iter().enumerate() {
            let hart_id = hart_index as u32;
            let mut ordinal = 0usize;
            let mut traceable = Vec::new();
            for source in source_instructions {
                let Some(mnemonic) = source_mnemonic_if_traceable(source) else {
                    continue;
                };
                traceable.push((ordinal, mnemonic));
                ordinal += 1;
            }
            traceable_by_hart.insert(hart_id, traceable);
        }

        for slot in target_slots {
            let family = slot.family;
            let Some(traceable) = traceable_by_hart.get(&slot.hart_id) else {
                continue;
            };
            let mnemonic_set = slot
                .mnemonics
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>();
            let provenance_by_ordinal = slot
                .sites
                .into_iter()
                .map(|site| (site.ordinal, (site.mnemonic, site.instruction_role)))
                .collect::<BTreeMap<_, _>>();
            let mut sites_in_slot = BTreeMap::<String, (usize, usize)>::new();
            for (ordinal, mnemonic) in traceable.iter().filter(|(ordinal, mnemonic)| {
                *ordinal >= slot.first_ordinal
                    && *ordinal <= slot.last_ordinal
                    && mnemonic_set.contains(mnemonic)
            }) {
                let entry = sites_in_slot.entry(mnemonic.clone()).or_default();
                entry.0 += 1;
                if provenance_by_ordinal
                    .get(ordinal)
                    .is_some_and(|(site_mnemonic, role)| {
                        site_mnemonic == mnemonic && role.as_deref() == Some("RANDOM_BODY")
                    })
                {
                    entry.1 += 1;
                }
            }
            if sites_in_slot.is_empty() {
                // A stale slot range or mnemonic must not count as a
                // materialized target merely because the metadata names it.
                continue;
            }
            let family_entry = planned_families.entry(family.clone()).or_insert_with(|| {
                FragmentTargetFamilyCoverage {
                    family: family.clone(),
                    ..FragmentTargetFamilyCoverage::default()
                }
            });
            family_entry.candidate_matching_slot_count += 1;

            for (mnemonic, (site_count, random_body_count)) in sites_in_slot {
                materialized_targets
                    .entry((family.clone(), mnemonic))
                    .and_modify(|counts| {
                        counts.0 += 1;
                        *counts.1.entry(slot.hart_id).or_default() += site_count;
                        *counts.2.entry(slot.hart_id).or_default() += random_body_count;
                    })
                    .or_insert_with(|| {
                        let mut by_hart = BTreeMap::new();
                        by_hart.insert(slot.hart_id, site_count);
                        let mut random_body_by_hart = BTreeMap::new();
                        random_body_by_hart.insert(slot.hart_id, random_body_count);
                        (1, by_hart, random_body_by_hart)
                    });
            }
        }
    }

    for ((family, mnemonic), (slot_count, by_hart, random_body_by_hart)) in materialized_targets {
        let eligible_by_request = instructions.iter().any(|instruction| {
            instruction.mnemonic == mnemonic
                && match family.as_str() {
                    "IntegerAlu" => instruction.eligible_random_alu_slot,
                    "OrdinaryAmo" => instruction.eligible_random_amo_slot,
                    "ScalarMemory" => instruction.eligible_random_memory_slot,
                    "ConditionalBranch" => instruction.eligible_random_branch_slot,
                    "FpArithmetic" => instruction.eligible_random_fp_slot,
                    "VectorArithmetic" => instruction.eligible_random_vector_slot,
                    _ => false,
                }
        });
        let site_occurrences = by_hart.values().sum();
        let random_body_site_occurrences = random_body_by_hart.values().sum();
        let family_entry = planned_families.entry(family.clone()).or_insert_with(|| {
            FragmentTargetFamilyCoverage {
                family: family.clone(),
                ..FragmentTargetFamilyCoverage::default()
            }
        });
        family_entry.candidate_matching_source_occurrences += site_occurrences;
        result
            .candidate_mnemonic_matches
            .push(FragmentTargetMnemonicCoverage {
                family,
                mnemonic,
                eligible_by_request,
                candidate_matching_slot_count: slot_count,
                candidate_matching_source_occurrences: site_occurrences,
                random_body_source_occurrences: random_body_site_occurrences,
                candidate_matching_source_occurrences_by_hart: by_hart
                    .into_iter()
                    .map(|(hart_id, site_occurrences)| TargetHartSiteCount {
                        hart_id,
                        site_occurrences,
                    })
                    .collect(),
                random_body_source_occurrences_by_hart: random_body_by_hart
                    .into_iter()
                    .map(|(hart_id, site_occurrences)| TargetHartSiteCount {
                        hart_id,
                        site_occurrences,
                    })
                    .collect(),
            });
    }
    result.planned_families = planned_families.into_values().collect();
    result
}

fn dataflow_coverage(
    record: &FragmentPlanRecord,
    request: &FragmentProgramRequest,
) -> (
    FragmentDataflowRoleCoverage,
    FragmentDataflowRelationCoverage,
) {
    type RelationKey = (
        FragmentKind,
        String,
        bool,
        String,
        String,
        u32,
        Option<String>,
        String,
        String,
        u32,
        Option<String>,
    );

    let mut role_coverage = FragmentDataflowRoleCoverage::default();
    let mut relation_coverage = FragmentDataflowRelationCoverage::default();
    let mut role_counts = BTreeMap::<(String, String, u32), usize>::new();
    let mut relation_counts = BTreeMap::<RelationKey, usize>::new();
    let mut relation_sites = Vec::new();
    relation_coverage.requested_dataflow_goal = request
        .focus_dataflow_relation
        .map(|goal| dataflow_goal_name(goal).to_string());
    relation_coverage.requested_memory_goal_materialized = request
        .focus_dataflow_relation
        .is_some_and(|goal| {
            matches!(
                goal,
                DataflowRelationGoal::AddressLate | DataflowRelationGoal::DataLate
            )
        })
        .then_some(false);
    relation_coverage.requested_width_goal_materialized = (request.focus_dataflow_relation
        == Some(DataflowRelationGoal::WidthStateTransition))
    .then_some(false);
    relation_coverage.requested_register_waw_goal_materialized = (request.focus_dataflow_relation
        == Some(DataflowRelationGoal::WriteAfterWrite))
    .then_some(false);

    for fragment in &record.fragments {
        collect_register_waw_target_coverage(fragment, request, &mut relation_coverage);
        collect_known_image_loadback_consumer_coverage(fragment, request, &mut relation_coverage);
        let Some(scene_json) = fragment.scene_ir_json.as_deref() else {
            role_coverage.scene_metadata_unavailable_fragment_count += 1;
            relation_coverage.scene_metadata_unavailable_fragment_count += 1;
            continue;
        };
        let Ok(scene) = serde_json::from_str::<serde_json::Value>(scene_json) else {
            role_coverage.scene_metadata_unavailable_fragment_count += 1;
            relation_coverage.scene_metadata_unavailable_fragment_count += 1;
            continue;
        };
        let Some(fields) = scene.as_object() else {
            role_coverage.scene_metadata_unavailable_fragment_count += 1;
            relation_coverage.scene_metadata_unavailable_fragment_count += 1;
            continue;
        };
        collect_memory_target_coverage(fragment, fields, request, &mut relation_coverage);
        collect_width_target_coverage(fragment, fields, request, &mut relation_coverage);
        let Some(dataflow_sites) = fields.get("dataflow_sites") else {
            // This is the normal compatibility path for older persisted Scene
            // IR. Keep it separate from missing or malformed Scene metadata.
            role_coverage.missing_dataflow_sites_fragment_count += 1;
            relation_coverage.missing_dataflow_sites_fragment_count += 1;
            continue;
        };
        let Some(sites) = validated_dataflow_sites(dataflow_sites, &fragment.instruction_manifest)
        else {
            role_coverage.malformed_dataflow_sites_fragment_count += 1;
            relation_coverage.malformed_dataflow_sites_fragment_count += 1;
            continue;
        };

        role_coverage.dataflow_metadata_fragment_count += 1;
        relation_coverage.dataflow_metadata_fragment_count += 1;
        let sites_by_id = sites
            .iter()
            .map(|site| ((site.hart_id, site.ordinal), site))
            .collect::<BTreeMap<_, _>>();
        for site in &sites {
            let mnemonic = site.mnemonic.to_ascii_lowercase();
            for role in &site.roles {
                *role_counts
                    .entry((role.clone(), mnemonic.clone(), site.hart_id))
                    .or_default() += 1;
            }
        }

        // A same-hart register dependency is recorded from both its producer
        // and consumer. Count the unique unordered site pair once; cross-hart
        // payload links are usually one-sided and are normalized the same way.
        let mut unique_pairs = std::collections::BTreeSet::new();
        for site in &sites {
            let site_id = (site.hart_id, site.ordinal);
            for related in &site.related_sites {
                let related_id = (related.hart_id, related.ordinal);
                let pair = if site_id < related_id {
                    (site_id, related_id)
                } else {
                    (related_id, site_id)
                };
                if !unique_pairs.insert(pair) {
                    continue;
                }
                let Some(left) = sites_by_id.get(&pair.0) else {
                    continue;
                };
                let Some(right) = sites_by_id.get(&pair.1) else {
                    continue;
                };
                let mut left_roles = left.roles.clone();
                left_roles.sort();
                let mut right_roles = right.roles.clone();
                right_roles.sort();
                relation_sites.push(FragmentDataflowRelationSite {
                    instance_id: fragment.instance_id,
                    order_index: fragment.order_index,
                    scenario: FragmentScenario::ALL.into_iter().find(|scenario| {
                        scenario.shape() == (fragment.kind, fragment.variant.as_str())
                    }),
                    kind: fragment.kind,
                    variant: fragment.variant.clone(),
                    left_hart_id: pair.0.0,
                    left_ordinal: pair.0.1,
                    left_role: left_roles.join("+"),
                    left_mnemonic: left.mnemonic.to_ascii_lowercase(),
                    left_stage_id: left.stage_id.clone(),
                    right_hart_id: pair.1.0,
                    right_ordinal: pair.1.1,
                    right_role: right_roles.join("+"),
                    right_mnemonic: right.mnemonic.to_ascii_lowercase(),
                    right_stage_id: right.stage_id.clone(),
                });
                let key = (
                    fragment.kind,
                    fragment.variant.clone(),
                    pair.0.0 != pair.1.0,
                    left_roles.join("+"),
                    left.mnemonic.to_ascii_lowercase(),
                    pair.0.0,
                    left.stage_id.clone(),
                    right_roles.join("+"),
                    right.mnemonic.to_ascii_lowercase(),
                    pair.1.0,
                    right.stage_id.clone(),
                );
                *relation_counts.entry(key).or_default() += 1;
            }
        }
        relation_coverage.materialized_relation_pair_count += unique_pairs.len();
    }

    role_coverage.materialized_role_sites = role_counts
        .into_iter()
        .map(
            |((role, mnemonic, hart_id), materialized_site_occurrences)| {
                FragmentDataflowRoleSiteCount {
                    role,
                    mnemonic,
                    hart_id,
                    materialized_site_occurrences,
                }
            },
        )
        .collect();
    relation_coverage.materialized_relation_pairs = relation_counts
        .into_iter()
        .map(
            |(
                (
                    kind,
                    variant,
                    cross_hart,
                    left_role,
                    left_mnemonic,
                    left_hart_id,
                    left_stage_id,
                    right_role,
                    right_mnemonic,
                    right_hart_id,
                    right_stage_id,
                ),
                materialized_pair_occurrences,
            )| {
                FragmentDataflowRelationPairCount {
                    scenario: FragmentScenario::ALL
                        .into_iter()
                        .find(|scenario| scenario.shape() == (kind, variant.as_str())),
                    kind,
                    variant,
                    cross_hart,
                    left_role,
                    left_mnemonic,
                    left_hart_id,
                    left_stage_id,
                    right_role,
                    right_mnemonic,
                    right_hart_id,
                    right_stage_id,
                    materialized_pair_occurrences,
                }
            },
        )
        .collect();
    relation_coverage.materialized_relation_sites = relation_sites;
    if let Some(goal) = request.focus_dataflow_relation.filter(|goal| {
        matches!(
            goal,
            DataflowRelationGoal::AddressLate | DataflowRelationGoal::DataLate
        )
    }) {
        let requested_target = request
            .focus_memory_opcode
            .as_deref()
            .map(str::to_ascii_lowercase);
        relation_coverage.requested_memory_goal_materialized = Some(
            relation_coverage
                .materialized_memory_targets
                .iter()
                .any(|target| {
                    target.goal == dataflow_goal_name(goal)
                        && requested_target.as_deref().is_some_and(|mnemonic| {
                            mnemonic.eq_ignore_ascii_case(&target.target_mnemonic)
                        })
                }),
        );
    }
    if request.focus_dataflow_relation == Some(DataflowRelationGoal::WidthStateTransition) {
        relation_coverage.requested_width_goal_materialized = Some(
            relation_coverage
                .materialized_width_targets
                .iter()
                .any(|target| {
                    request.focus_alu_opcode.as_deref().is_some_and(|mnemonic| {
                        mnemonic.eq_ignore_ascii_case(&target.target_mnemonic)
                    })
                }),
        );
    }
    (role_coverage, relation_coverage)
}

/// Rebuild the WAW triplet directly from the actual source manifest. Related
/// Scene/Slot edges are associations and omit register identity, so they are
/// not sufficient to certify that both writes target one GPR or that the
/// consumer reads the younger version.
fn collect_register_waw_target_coverage(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    request: &FragmentProgramRequest,
    coverage: &mut FragmentDataflowRelationCoverage,
) {
    if request.focus_dataflow_relation != Some(DataflowRelationGoal::WriteAfterWrite) {
        return;
    }
    let (target_kind, target_variant) = DataflowRelationGoal::WriteAfterWrite.required_shape();
    if (fragment.kind, fragment.variant.as_str()) != (target_kind, target_variant) {
        return;
    }

    let hart_relations = (0..2u32)
        .map(|hart_id| reconstruct_register_waw_hart_relation(fragment, request, hart_id))
        .collect::<Result<Vec<_>, _>>();
    match hart_relations {
        Err(()) => coverage.malformed_register_waw_target_fragment_count += 1,
        Ok(relations) if relations.iter().all(Option::is_some) => {
            let hart_relations = relations.into_iter().flatten().collect::<Vec<_>>();
            if hart_relations.len() != 2
                || hart_relations
                    .iter()
                    .map(|relation| relation.hart_id)
                    .collect::<BTreeSet<_>>()
                    != BTreeSet::from([0, 1])
            {
                coverage.malformed_register_waw_target_fragment_count += 1;
                return;
            }
            coverage.materialized_register_waw_targets.push(
                FragmentRegisterWriteAfterWriteTargetCoverage {
                    instance_id: fragment.instance_id,
                    order_index: fragment.order_index,
                    kind: fragment.kind,
                    variant: fragment.variant.clone(),
                    hart_relations,
                },
            );
            coverage.requested_register_waw_goal_materialized = Some(true);
        }
        Ok(_) => coverage.missing_register_waw_target_fragment_count += 1,
    }
}

/// Reconstruct S07's loadback consumer from the final source and effect
/// manifests. The generic post-core integer-dataflow range comes from the
/// persisted Scene node and is used only as the boundary after this separate
/// S07 chain.
fn collect_known_image_loadback_consumer_coverage(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    request: &FragmentProgramRequest,
    coverage: &mut FragmentDataflowRelationCoverage,
) {
    if (fragment.kind, fragment.variant.as_str()) != FragmentScenario::S07.shape() {
        return;
    }
    let malformed = || FragmentKnownImageLoadbackConsumerCoverage {
        instance_id: fragment.instance_id,
        order_index: fragment.order_index,
        status: FragmentKnownImageLoadbackConsumerStatus::MalformedEvidence,
        hart_relations: Vec::new(),
    };
    let Ok(spec) = serde_json::from_str::<FragmentSpec>(&fragment.descriptor_json) else {
        coverage
            .known_image_mirror_loadback_consumers
            .push(malformed());
        return;
    };
    if spec.kind != fragment.kind
        || spec.variant != fragment.variant
        || spec.body_length != fragment.body_length
        || fragment.instruction_manifest.len() != 2
        || fragment.instruction_roles.len() != 2
        || fragment.seals.len() != 2
    {
        coverage
            .known_image_mirror_loadback_consumers
            .push(malformed());
        return;
    }

    let loadbacks = (0..2u32)
        .map(|hart_id| reconstruct_known_image_loadback(fragment, request, hart_id))
        .collect::<Result<Vec<_>, _>>();
    let Ok(loadbacks) = loadbacks else {
        coverage
            .known_image_mirror_loadback_consumers
            .push(malformed());
        return;
    };
    let mut hart_relations = loadbacks
        .iter()
        .map(|(hart_id, loadback_ordinal, accumulator_register)| {
            FragmentKnownImageLoadbackConsumerHartCoverage {
                hart_id: *hart_id,
                loadback_ordinal: *loadback_ordinal,
                accumulator_register: *accumulator_register,
                consumer_first_ordinal: None,
                consumer_end_ordinal: None,
                consumer_operation_count: 0,
            }
        })
        .collect::<Vec<_>>();

    let fixed_path = request.randomization == FragmentRandomization::Off || spec.body_length == 0;
    if fixed_path {
        let no_random_consumer = loadbacks.iter().all(|(hart_id, loadback_ordinal, _)| {
            let hart = *hart_id as usize;
            let Some(seal) = fragment.seals.get(hart) else {
                return false;
            };
            fragment.instruction_roles[hart]
                .get(loadback_ordinal.saturating_add(1)..seal.body_end)
                .is_some_and(|roles| {
                    !roles.contains(&riscv_instruction_types::FragmentInstructionRole::RandomBody)
                })
        });
        coverage.known_image_mirror_loadback_consumers.push(
            FragmentKnownImageLoadbackConsumerCoverage {
                instance_id: fragment.instance_id,
                order_index: fragment.order_index,
                status: if no_random_consumer {
                    FragmentKnownImageLoadbackConsumerStatus::FixedPath
                } else {
                    FragmentKnownImageLoadbackConsumerStatus::MalformedEvidence
                },
                hart_relations,
            },
        );
        return;
    }

    if !request_has_positive_left_input_alu(request, &spec) {
        let no_random_consumer = loadbacks.iter().all(|(hart_id, loadback_ordinal, _)| {
            let hart = *hart_id as usize;
            let Some(seal) = fragment.seals.get(hart) else {
                return false;
            };
            fragment.instruction_roles[hart]
                .get(loadback_ordinal.saturating_add(1)..seal.body_end)
                .is_some_and(|roles| {
                    !roles.contains(&riscv_instruction_types::FragmentInstructionRole::RandomBody)
                })
        });
        coverage.known_image_mirror_loadback_consumers.push(
            FragmentKnownImageLoadbackConsumerCoverage {
                instance_id: fragment.instance_id,
                order_index: fragment.order_index,
                status: if no_random_consumer {
                    FragmentKnownImageLoadbackConsumerStatus::NoEligibleAlu
                } else {
                    FragmentKnownImageLoadbackConsumerStatus::MalformedEvidence
                },
                hart_relations,
            },
        );
        return;
    }

    let Some(scene_json) = fragment.scene_ir_json.as_deref() else {
        coverage
            .known_image_mirror_loadback_consumers
            .push(malformed());
        return;
    };
    let Ok(scene) = serde_json::from_str::<serde_json::Value>(scene_json) else {
        coverage
            .known_image_mirror_loadback_consumers
            .push(malformed());
        return;
    };
    let Some(tail_ranges) = known_image_generic_tail_ranges(&scene) else {
        coverage
            .known_image_mirror_loadback_consumers
            .push(malformed());
        return;
    };

    let mut valid = true;
    for (index, (hart_id, loadback_ordinal, accumulator_register)) in loadbacks.iter().enumerate() {
        let hart = *hart_id as usize;
        let Some((tail_first, tail_end)) = tail_ranges.get(hart_id).copied() else {
            valid = false;
            continue;
        };
        let Some(seal) = fragment.seals.get(hart) else {
            valid = false;
            continue;
        };
        if *loadback_ordinal >= tail_first
            || tail_first >= tail_end
            || tail_end > seal.body_end
            || tail_first.saturating_sub(loadback_ordinal + 1) != spec.body_length
        {
            valid = false;
            continue;
        }
        let mut previous_destination = *accumulator_register;
        for ordinal in loadback_ordinal + 1..tail_first {
            let Some(source) = fragment.instruction_manifest[hart]
                .iter()
                .filter(|source| source_mnemonic_if_traceable(source).is_some())
                .nth(ordinal)
            else {
                valid = false;
                break;
            };
            let Some(role) = fragment.instruction_roles[hart].get(ordinal) else {
                valid = false;
                break;
            };
            let Ok(instruction) = RiscvInstruction::decode_asm_with_context(
                source,
                match request.xlen {
                    XLen::X32 => IsaDecodeContext::RV32,
                    XLen::X64 => IsaDecodeContext::RV64,
                },
            ) else {
                valid = false;
                break;
            };
            let operands = instruction.register_operands();
            let sources = integer_register_numbers(&operands, RuntimeOperandUsage::Source);
            let destination = unique_integer_register(&operands, RuntimeOperandUsage::Destination);
            if *role != riscv_instruction_types::FragmentInstructionRole::RandomBody
                || !request_gpr_alu_site(&instruction, request)
                || !instruction.memory_operands().is_empty()
                || destination != Some(*accumulator_register)
                || !sources.contains(&previous_destination)
                || fragment
                    .accesses
                    .iter()
                    .any(|access| access.hart_id == *hart_id && access.traceable_ordinal == ordinal)
            {
                valid = false;
                break;
            }
            previous_destination = destination.unwrap_or(previous_destination);
        }
        if valid {
            if let Some(relation) = hart_relations.get_mut(index) {
                relation.consumer_first_ordinal = Some(loadback_ordinal + 1);
                relation.consumer_end_ordinal = Some(tail_first);
                relation.consumer_operation_count = tail_first - (loadback_ordinal + 1);
            }
        }
    }
    coverage.known_image_mirror_loadback_consumers.push(
        FragmentKnownImageLoadbackConsumerCoverage {
            instance_id: fragment.instance_id,
            order_index: fragment.order_index,
            status: if valid {
                FragmentKnownImageLoadbackConsumerStatus::Materialized
            } else {
                FragmentKnownImageLoadbackConsumerStatus::MissingConsumer
            },
            hart_relations,
        },
    );
}

fn reconstruct_known_image_loadback(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    request: &FragmentProgramRequest,
    hart_id: u32,
) -> Result<(u32, usize, u8), ()> {
    let hart = hart_id as usize;
    let sources = fragment.instruction_manifest.get(hart).ok_or(())?;
    let roles = fragment.instruction_roles.get(hart).ok_or(())?;
    let seal = fragment.seals.get(hart).ok_or(())?;
    let traceable = sources
        .iter()
        .filter(|source| source_mnemonic_if_traceable(source).is_some())
        .collect::<Vec<_>>();
    if traceable.len() != seal.end || roles.len() != seal.end || seal.body_start > seal.body_end {
        return Err(());
    }
    let width = match request.xlen {
        XLen::X32 => 4,
        XLen::X64 => 8,
    };
    let candidates = fragment
        .accesses
        .iter()
        .filter(|access| {
            access.hart_id == hart_id
                && access.object_id == riscv_instruction_types::fragments::FRAGMENT_DATA_SYMBOL
                && access.byte_offset == fragment.shared_rw_base
                && access.width_bytes == width
                && !access.write
                && !access.poll
                && seal.body_start <= access.traceable_ordinal
                && access.traceable_ordinal < seal.body_end
        })
        .collect::<Vec<_>>();
    let last_ordinal = candidates
        .iter()
        .map(|access| access.traceable_ordinal)
        .max()
        .ok_or(())?;
    if candidates
        .iter()
        .filter(|access| access.traceable_ordinal == last_ordinal)
        .count()
        != 1
        || fragment.accesses.iter().any(|access| {
            access.hart_id == hart_id && access.traceable_ordinal == last_ordinal && access.write
        })
        || roles.get(last_ordinal)
            != Some(&riscv_instruction_types::FragmentInstructionRole::RequiredStep)
    {
        return Err(());
    }
    let source = *traceable.get(last_ordinal).ok_or(())?;
    let instruction = RiscvInstruction::decode_asm_with_context(
        source,
        match request.xlen {
            XLen::X32 => IsaDecodeContext::RV32,
            XLen::X64 => IsaDecodeContext::RV64,
        },
    )
    .map_err(|_| ())?;
    let mnemonic = source_mnemonic_if_traceable(source).ok_or(())?;
    let Some((decoded_width, _, is_load)) = request.scalar_memory_operation(&mnemonic) else {
        return Err(());
    };
    let destination = unique_integer_register(
        &instruction.register_operands(),
        RuntimeOperandUsage::Destination,
    )
    .filter(|register| {
        *register != 0
            && fragment
                .writable_registers
                .get(hart)
                .is_some_and(|registers| registers.contains(register))
            && !fragment
                .temp_registers
                .get(hart)
                .is_some_and(|registers| registers.contains(register))
    })
    .ok_or(())?;
    if !is_load
        || decoded_width != width
        || instruction.memory_operands().len() != 1
        || instruction.instruction_metadata().is_some_and(|metadata| {
            metadata
                .concurrency_semantics()
                .is_some_and(|semantics| semantics.atomic_operation.is_some())
        })
    {
        return Err(());
    }
    Ok((hart_id, last_ordinal, destination))
}

fn request_has_positive_left_input_alu(
    request: &FragmentProgramRequest,
    spec: &FragmentSpec,
) -> bool {
    request.alu_ops.iter().any(|mnemonic| {
        if !request.supports_instruction(mnemonic)
            || spec.opcode_weights.get(mnemonic).copied().unwrap_or(1.0) <= 0.0
        {
            return false;
        }
        let shape = super::spec::integer_alu_shape(mnemonic, request.xlen).or_else(|| {
            randomized_focused_integer_alu_shape(mnemonic, request.xlen)
                .map(|focused| focused.dataflow)
        });
        shape.is_some_and(|shape| {
            !matches!(shape, super::spec::IntegerAluShape::ImmediateOnly { .. })
        })
    })
}

fn known_image_generic_tail_ranges(
    scene: &serde_json::Value,
) -> Option<BTreeMap<u32, (usize, usize)>> {
    let nodes = scene.get("materialized_nodes")?.as_array()?;
    let matching = nodes
        .iter()
        .filter(|node| {
            node.get("id").and_then(serde_json::Value::as_str) == Some("integer-dataflow-slot")
        })
        .collect::<Vec<_>>();
    if matching.len() != 1 {
        return None;
    }
    let emissions = matching[0].get("emissions")?.as_array()?;
    let mut ranges = BTreeMap::new();
    for emission in emissions {
        let hart_id = u32::try_from(emission.get("hart_id")?.as_u64()?).ok()?;
        let first = usize::try_from(emission.get("first_ordinal")?.as_u64()?).ok()?;
        let end = usize::try_from(emission.get("end_ordinal")?.as_u64()?).ok()?;
        if first >= end || ranges.insert(hart_id, (first, end)).is_some() {
            return None;
        }
    }
    (ranges.len() == 2 && ranges.contains_key(&0) && ranges.contains_key(&1)).then_some(ranges)
}

/// Reconstruct a same-register older-write -> younger-write -> consumer
/// relation for one hart. Version counters start at BODY entry because only
/// relative versions created and consumed inside this sealed BODY are relevant
/// to this target; every BODY instruction is decoded so an intervening write
/// cannot be hidden by a malformed or incomplete source manifest.
fn reconstruct_register_waw_hart_relation(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    request: &FragmentProgramRequest,
    hart_id: u32,
) -> Result<Option<FragmentRegisterWriteAfterWriteHartCoverage>, ()> {
    use riscv_instruction_types::FragmentInstructionRole;

    let hart = hart_id as usize;
    let sources = fragment.instruction_manifest.get(hart).ok_or(())?;
    let roles = fragment.instruction_roles.get(hart).ok_or(())?;
    let seal = fragment.seals.get(hart).ok_or(())?;
    let traceable = sources
        .iter()
        .filter(|source| source_mnemonic_if_traceable(source).is_some())
        .collect::<Vec<_>>();
    if traceable.len() != seal.end
        || roles.len() != seal.end
        || seal.body_start > seal.body_end
        || seal.body_end > seal.end
    {
        return Err(());
    }
    if seal.body_start == seal.body_end {
        return Ok(None);
    }
    let decode_context = match request.xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };

    #[derive(Clone)]
    struct BodySite {
        ordinal: usize,
        mnemonic: String,
        role: FragmentInstructionRole,
        source_versions: Vec<(u8, u64)>,
    }

    let mut versions = [0u64; 32];
    let mut writes_by_register: [Vec<(usize, String, u64, FragmentInstructionRole)>; 32] =
        std::array::from_fn(|_| Vec::new());
    let mut body_sites = Vec::with_capacity(seal.body_end - seal.body_start);
    for ordinal in seal.body_start..seal.body_end {
        let source = *traceable.get(ordinal).ok_or(())?;
        let instruction =
            RiscvInstruction::decode_asm_with_context(source, decode_context).map_err(|_| ())?;
        let mnemonic = source_mnemonic_if_traceable(source).ok_or(())?;
        let role = *roles.get(ordinal).ok_or(())?;
        let operands = instruction.register_operands();
        let mut source_versions = Vec::new();
        for operand in operands.iter().filter(|operand| {
            operand.register.bank == RegisterBank::Integer
                && matches!(
                    operand.usage,
                    RuntimeOperandUsage::Source | RuntimeOperandUsage::MemoryBase
                )
        }) {
            let register = operand.register.physical_number;
            if register >= 32 {
                return Err(());
            }
            source_versions.push((register, versions[register as usize]));
        }
        let destinations = operands
            .iter()
            .filter(|operand| {
                operand.register.bank == RegisterBank::Integer
                    && operand.usage == RuntimeOperandUsage::Destination
            })
            .map(|operand| operand.register.physical_number)
            .collect::<Vec<_>>();
        if destinations.len() > 1 || destinations.iter().any(|register| *register >= 32) {
            return Err(());
        }
        body_sites.push(BodySite {
            ordinal,
            mnemonic: mnemonic.clone(),
            role,
            source_versions,
        });
        if let Some(register) = destinations
            .first()
            .copied()
            .filter(|register| *register != 0)
        {
            let next_version = versions[register as usize].checked_add(1).ok_or(())?;
            versions[register as usize] = next_version;
            writes_by_register[register as usize].push((ordinal, mnemonic, next_version, role));
        }
    }

    let mut witnesses = Vec::new();
    for register in 1..32u8 {
        let writes = &writes_by_register[register as usize];
        for (write_index, pair) in writes.windows(2).enumerate() {
            let (older_ordinal, older_mnemonic, older_version, older_role) = &pair[0];
            let (younger_ordinal, younger_mnemonic, younger_version, younger_role) = &pair[1];
            if *older_role != FragmentInstructionRole::RandomBody
                || *younger_role != FragmentInstructionRole::RandomBody
                || older_ordinal >= younger_ordinal
                || older_version.checked_add(1) != Some(*younger_version)
            {
                continue;
            }
            let next_write_ordinal = writes.get(write_index + 2).map(|write| write.0);
            let Some(consumer) = body_sites.iter().find(|site| {
                site.ordinal > *younger_ordinal
                    && next_write_ordinal.is_none_or(|next_write| site.ordinal < next_write)
                    && site.role == FragmentInstructionRole::RandomBody
                    && site.source_versions.contains(&(register, *younger_version))
            }) else {
                continue;
            };
            witnesses.push(FragmentRegisterWriteAfterWriteHartCoverage {
                hart_id,
                register_number: register,
                older_write_ordinal: *older_ordinal,
                older_write_mnemonic: older_mnemonic.clone(),
                older_write_version: *older_version,
                younger_write_ordinal: *younger_ordinal,
                younger_write_mnemonic: younger_mnemonic.clone(),
                younger_write_version: *younger_version,
                consumer_ordinal: consumer.ordinal,
                consumer_mnemonic: consumer.mnemonic.clone(),
                consumer_source_register: register,
                consumer_source_version: *younger_version,
            });
        }
    }
    witnesses.sort_by_key(|witness| {
        (
            witness.older_write_ordinal,
            witness.younger_write_ordinal,
            witness.consumer_ordinal,
            witness.register_number,
        )
    });
    Ok(witnesses.into_iter().next())
}

fn dataflow_goal_name(goal: DataflowRelationGoal) -> &'static str {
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

fn collect_width_target_coverage(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    scene_fields: &serde_json::Map<String, serde_json::Value>,
    request: &FragmentProgramRequest,
    coverage: &mut FragmentDataflowRelationCoverage,
) {
    if request.focus_dataflow_relation != Some(DataflowRelationGoal::WidthStateTransition) {
        return;
    }
    let (target_kind, target_variant) = DataflowRelationGoal::WidthStateTransition.required_shape();
    let Some(target_opcode) = request.focus_alu_opcode.as_deref() else {
        return;
    };
    if (fragment.kind, fragment.variant.as_str()) != (target_kind, target_variant) {
        // A relation goal can coexist with unrelated fragments in the same
        // composed program. They are not failed width-target attempts.
        return;
    }
    let Ok(descriptor) = serde_json::from_str::<serde_json::Value>(&fragment.descriptor_json)
    else {
        return;
    };
    let Some(descriptor_opcode) = descriptor
        .get("focused_alu_opcode")
        .and_then(serde_json::Value::as_str)
    else {
        // Repeated or variety-pass instances may use the required shape
        // without owning the explicitly focused relation target.
        return;
    };
    if !descriptor_opcode.eq_ignore_ascii_case(target_opcode) {
        return;
    }
    let Some(value) = scene_fields.get("width_state_transition") else {
        coverage.missing_width_relation_fragment_count += 1;
        return;
    };
    if value.is_null() {
        coverage.missing_width_relation_fragment_count += 1;
        return;
    }
    let Ok(relation) = serde_json::from_value::<PersistedWidthStateTransition>(value.clone())
    else {
        coverage.malformed_width_relation_fragment_count += 1;
        return;
    };
    if !valid_width_state_transition(fragment, request, &relation) {
        coverage.malformed_width_relation_fragment_count += 1;
        return;
    }

    coverage.width_relation_metadata_fragment_count += 1;
    coverage
        .materialized_width_targets
        .push(FragmentWidthStateTransitionTargetCoverage {
            instance_id: fragment.instance_id,
            order_index: fragment.order_index,
            scenario: FragmentScenario::ALL
                .into_iter()
                .find(|scenario| scenario.shape() == (fragment.kind, fragment.variant.as_str())),
            kind: fragment.kind,
            variant: fragment.variant.clone(),
            target_mnemonic: relation.target_mnemonic,
            hart_relations: relation
                .hart_relations
                .into_iter()
                .map(|hart| FragmentWidthStateTransitionHartCoverage {
                    hart_id: hart.hart_id,
                    target_ordinal: hart.target_ordinal,
                    target_destination_register: hart.target_destination_register,
                    input_left_register: hart.input_left_register,
                    input_right_register: hart.input_right_register,
                    input_left_value: hart.input_left_value,
                    input_right_value: hart.input_right_value,
                    input_immediate: hart.input_immediate,
                    word_result: hart.word_result,
                    sign_extended_result: hart.sign_extended_result,
                    consumer_ordinal: hart.consumer_ordinal,
                    consumer_mnemonic: hart.consumer_mnemonic,
                    consumer_source_register: hart.consumer_source_register,
                })
                .collect(),
        });
}

/// A persisted width annotation is accepted only when both exact target sites
/// decode to the requested RV64 word opcode, their immediate/GPR witness is
/// present in the source manifest, and the adjacent full-width consumer reads
/// the target destination.
fn valid_width_state_transition(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    request: &FragmentProgramRequest,
    relation: &PersistedWidthStateTransition,
) -> bool {
    let Some(target_mnemonic) = request.focus_alu_opcode.as_deref() else {
        return false;
    };
    if request.xlen != XLen::X64
        || request.focus_dataflow_relation != Some(DataflowRelationGoal::WidthStateTransition)
        || (fragment.kind, fragment.variant.as_str())
            != DataflowRelationGoal::WidthStateTransition.required_shape()
        || relation.target_mnemonic.is_empty()
        || !relation
            .target_mnemonic
            .eq_ignore_ascii_case(target_mnemonic)
        || relation.hart_relations.len() != 2
        || fragment.instruction_manifest.len() != 2
        || fragment.seals.len() != 2
        || fragment.instruction_roles.len() != 2
        || !request
            .supported_width_state_transition_opcodes()
            .iter()
            .any(|mnemonic| mnemonic.eq_ignore_ascii_case(target_mnemonic))
    {
        return false;
    }
    let Some(witness) = width_state_transition_input_witness(target_mnemonic, request.xlen) else {
        return false;
    };
    let consumers = request.supported_full_width_alu_consumer_opcodes();
    if consumers.is_empty() {
        return false;
    }
    let decode_context = IsaDecodeContext::RV64;
    let mut seen_harts = std::collections::BTreeSet::new();
    for hart in &relation.hart_relations {
        if hart.hart_id >= 2 || !seen_harts.insert(hart.hart_id) {
            return false;
        }
        let index = hart.hart_id as usize;
        let traceable: Vec<_> = fragment.instruction_manifest[index]
            .iter()
            .filter(|source| source_mnemonic_if_traceable(source).is_some())
            .collect();
        let Some(seal) = fragment.seals.get(index) else {
            return false;
        };
        let Some(roles) = fragment.instruction_roles.get(index) else {
            return false;
        };
        let in_body = |ordinal: usize| seal.body_start <= ordinal && ordinal < seal.body_end;
        let decode_site = |ordinal: usize| -> Option<RiscvInstruction> {
            RiscvInstruction::decode_asm_with_context(*traceable.get(ordinal)?, decode_context).ok()
        };
        let Some(target) = decode_site(hart.target_ordinal) else {
            return false;
        };
        let Some(consumer) = decode_site(hart.consumer_ordinal) else {
            return false;
        };
        let target_operands = target.register_operands();
        let target_destination =
            unique_integer_register(&target_operands, RuntimeOperandUsage::Destination);
        let source_for = |operands: &[riscv_instruction_types::RuntimeRegisterOperand],
                          name: &str| {
            operands
                .iter()
                .find(|operand| {
                    operand.name == name
                        && operand.usage == RuntimeOperandUsage::Source
                        && operand.register.bank == RegisterBank::Integer
                })
                .map(|operand| operand.register.physical_number)
        };
        let target_left = source_for(&target_operands, "xs1");
        let target_right = source_for(&target_operands, "xs2");
        let Some(target_left) = target_left else {
            return false;
        };
        let expected_right = witness.immediate.is_none().then_some(witness.right);
        let actual_immediate = instruction_last_immediate(&target);
        let consumer_mnemonic = source_mnemonic_if_traceable(&consumer.to_string());
        let consumer_sources =
            integer_register_numbers(&consumer.register_operands(), RuntimeOperandUsage::Source);
        let target_instructions = if witness.immediate.is_some() {
            hart.target_ordinal
                .checked_sub(1)
                .map(|ordinal| vec![(ordinal, target_left, witness.left)])
        } else {
            hart.target_ordinal
                .checked_sub(2)
                .zip(target_right)
                .map(|(first, right)| {
                    vec![
                        (first, target_left, witness.left),
                        (first + 1, right, witness.right),
                    ]
                })
        };
        let inputs_match = target_instructions.is_some_and(|inputs| {
            inputs.into_iter().all(|(ordinal, register, value)| {
                let Some(instruction) = decode_site(ordinal) else {
                    return false;
                };
                let RiscvInstruction::Pseudo(
                    riscv_instruction_types::PseudoInstruction::LoadImmediate {
                        rd, immediate, ..
                    },
                ) = instruction
                else {
                    return false;
                };
                rd.to_string() == format!("x{register}") && immediate.as_i64() as u64 == value
            })
        });
        let sign_extended_result = (witness.word_result as i32 as i64) as u64;
        if !in_body(hart.target_ordinal)
            || !in_body(hart.consumer_ordinal)
            || hart.consumer_ordinal != hart.target_ordinal + 1
            || roles.get(hart.target_ordinal)
                != Some(&riscv_instruction_types::FragmentInstructionRole::RandomBody)
            || roles.get(hart.consumer_ordinal)
                != Some(&riscv_instruction_types::FragmentInstructionRole::RandomBody)
            || source_mnemonic_if_traceable(&target.to_string())
                .is_none_or(|mnemonic| !mnemonic.eq_ignore_ascii_case(target_mnemonic))
            || !target.memory_operands().is_empty()
            || target_destination != Some(hart.target_destination_register)
            || hart.target_destination_register == 0
            || target_left != hart.input_left_register
            || target_right != hart.input_right_register
            || hart.input_left_value != witness.left
            || hart.input_right_value != expected_right
            || hart.input_immediate != witness.immediate
            || (witness.immediate.is_some() && actual_immediate != witness.immediate)
            || (witness.immediate.is_none() && actual_immediate.is_some())
            || !inputs_match
            || hart.word_result != witness.word_result
            || hart.word_result & 0x8000_0000 == 0
            || hart.sign_extended_result != sign_extended_result
            || hart.sign_extended_result == u64::from(hart.word_result)
            || consumer_mnemonic
                .as_deref()
                .is_none_or(|mnemonic| !mnemonic.eq_ignore_ascii_case(&hart.consumer_mnemonic))
            || !consumers.iter().any(|mnemonic| {
                consumer_mnemonic
                    .as_deref()
                    .is_some_and(|actual| mnemonic.eq_ignore_ascii_case(actual))
            })
            || hart.consumer_source_register != hart.target_destination_register
            || !consumer_sources.contains(&hart.target_destination_register)
        {
            return false;
        }
    }
    seen_harts.len() == 2 && seen_harts.contains(&0) && seen_harts.contains(&1)
}

fn instruction_last_immediate(instruction: &RiscvInstruction) -> Option<i64> {
    instruction
        .to_string()
        .rsplit(',')
        .next()?
        .trim()
        .parse::<i64>()
        .ok()
}

fn collect_memory_target_coverage(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    scene_fields: &serde_json::Map<String, serde_json::Value>,
    request: &FragmentProgramRequest,
    coverage: &mut FragmentDataflowRelationCoverage,
) {
    let Some(value) = scene_fields.get("memory_dataflow_relation") else {
        coverage.missing_memory_relation_fragment_count += 1;
        return;
    };
    if value.is_null() {
        coverage.missing_memory_relation_fragment_count += 1;
        return;
    }
    let Ok(relation) = serde_json::from_value::<PersistedMemoryDataflowRelation>(value.clone())
    else {
        coverage.malformed_memory_relation_fragment_count += 1;
        return;
    };
    if !valid_memory_dataflow_relation(fragment, request, &relation) {
        coverage.malformed_memory_relation_fragment_count += 1;
        return;
    }

    coverage.memory_relation_metadata_fragment_count += 1;
    coverage
        .materialized_memory_targets
        .push(FragmentMemoryDataflowTargetCoverage {
            instance_id: fragment.instance_id,
            order_index: fragment.order_index,
            scenario: FragmentScenario::ALL
                .into_iter()
                .find(|scenario| scenario.shape() == (fragment.kind, fragment.variant.as_str())),
            kind: fragment.kind,
            variant: fragment.variant.clone(),
            goal: dataflow_goal_name(relation.goal).to_string(),
            target_mnemonic: relation.target_mnemonic.to_ascii_lowercase(),
            hart_relations: relation
                .hart_relations
                .into_iter()
                .map(|hart| FragmentMemoryDataflowHartCoverage {
                    hart_id: hart.hart_id,
                    target_ordinal: hart.target_ordinal,
                    producer_ordinals: hart.producer_ordinals,
                    address_register: hart.address_register,
                    address_index_register: hart.address_index_register,
                    target_byte_offset: hart.target_byte_offset,
                    target_width_bytes: hart.target_width_bytes,
                    store_data_register: hart.store_data_register,
                    readback_ordinal: hart.readback_ordinal,
                    readback_destination_register: hart.readback_destination_register,
                    consumer_ordinal: hart.consumer_ordinal,
                })
                .collect(),
        });
}

/// A persisted memory-relation annotation counts as emitted evidence only if
/// its two exact opcode sites and byte accesses still line up with this
/// fragment's static source manifest.
fn valid_memory_dataflow_relation(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    request: &FragmentProgramRequest,
    relation: &PersistedMemoryDataflowRelation,
) -> bool {
    if relation.target_mnemonic.is_empty()
        || relation.hart_relations.len() != 2
        || fragment.instruction_manifest.len() != 2
        || request.focus_dataflow_relation != Some(relation.goal)
        || request
            .focus_memory_opcode
            .as_deref()
            .is_none_or(|mnemonic| !mnemonic.eq_ignore_ascii_case(&relation.target_mnemonic))
    {
        return false;
    }
    let Some((target_width, target_is_store, _)) =
        request.scalar_memory_operation(&relation.target_mnemonic)
    else {
        return false;
    };
    if relation.goal == DataflowRelationGoal::DataLate && !target_is_store {
        return false;
    }
    let decode_context = match request.xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let mut seen_harts = std::collections::BTreeSet::new();
    for hart in &relation.hart_relations {
        if hart.hart_id >= 2 || !seen_harts.insert(hart.hart_id) || hart.target_width_bytes == 0 {
            return false;
        }
        let Some(sites) = fragment.instruction_manifest.get(hart.hart_id as usize) else {
            return false;
        };
        let traceable: Vec<_> = sites
            .iter()
            .filter(|source| source_mnemonic_if_traceable(source).is_some())
            .collect();
        let decode_site = |ordinal: usize| -> Option<RiscvInstruction> {
            RiscvInstruction::decode_asm_with_context(*traceable.get(ordinal)?, decode_context).ok()
        };
        let Some(target) = decode_site(hart.target_ordinal) else {
            return false;
        };
        let target_mnemonic = source_mnemonic_if_traceable(&target.to_string());
        let target_shape = target_mnemonic
            .as_deref()
            .and_then(|mnemonic| request.scalar_memory_operation(mnemonic));
        let target_memories = target.memory_operands();
        let target_operands = target.register_operands();
        let target_base =
            unique_integer_register(&target_operands, RuntimeOperandUsage::MemoryBase);
        let target_data = unique_integer_register(&target_operands, RuntimeOperandUsage::Source);
        let target_destination =
            unique_integer_register(&target_operands, RuntimeOperandUsage::Destination);
        let runtime_address_target = relation.goal == DataflowRelationGoal::AddressLate
            && request.randomization == FragmentRandomization::On
            && request.rng_scheme.uses_isolated_v5_behavior()
            && fragment.body_length > 0;
        // Composed manifests keep runtime-bounded accesses in the typed
        // dynamic-access table, not the fixed-offset access table. Validate
        // the dynamic row here; the independent runtime-address verifier below
        // checks its complete envelope and reconstructed register chain.
        let target_access_matches = if runtime_address_target {
            fragment
                .dynamic_accesses
                .iter()
                .filter(|access| {
                    access.hart_id == hart.hart_id
                        && access.traceable_ordinal == hart.target_ordinal
                        && access.object_id == riscv_instruction_types::FRAGMENT_DATA_SYMBOL
                        && !access.poll
                        && access.write == target_is_store
                        && access.width_bytes == hart.target_width_bytes
                })
                .count()
                == 1
        } else {
            fragment
                .accesses
                .iter()
                .filter(|access| {
                    access.hart_id == hart.hart_id
                        && access.traceable_ordinal == hart.target_ordinal
                        && !access.poll
                        && access.write == target_is_store
                        && access.byte_offset == hart.target_byte_offset
                        && access.width_bytes == hart.target_width_bytes
                })
                .count()
                == 1
        };
        let Some(seal) = fragment.seals.get(hart.hart_id as usize) else {
            return false;
        };
        let in_body = |ordinal: usize| seal.body_start <= ordinal && ordinal < seal.body_end;
        if target_shape
            .is_none_or(|(width, is_store, _)| width != target_width || is_store != target_is_store)
            || target_mnemonic
                .as_deref()
                .is_none_or(|mnemonic| !mnemonic.eq_ignore_ascii_case(&relation.target_mnemonic))
            || hart.target_width_bytes != target_width
            || target_memories.len() != 1
            || target_memories[0].access
                != (RuntimeMemoryAccess::Fixed {
                    bytes: u16::from(target_width),
                })
            || target_base != Some(hart.address_register)
            || target_is_store != target_data.is_some()
            || (target_is_store && hart.store_data_register != target_data)
            || (!target_is_store && hart.store_data_register.is_some())
            || (target_is_store && target_destination.is_some())
            || (!target_is_store && target_destination.is_none())
            || !target_access_matches
            || hart.producer_ordinals.is_empty()
            || hart
                .producer_ordinals
                .iter()
                .any(|ordinal| *ordinal >= hart.target_ordinal || *ordinal >= traceable.len())
            || !in_body(hart.target_ordinal)
        {
            return false;
        }

        match relation.goal {
            DataflowRelationGoal::AddressLate => {
                if runtime_address_target {
                    if hart.readback_ordinal.is_some()
                        || hart.readback_destination_register.is_some()
                        || !valid_v5_runtime_address_relation(
                            fragment,
                            request,
                            &relation.target_mnemonic,
                            hart,
                            &traceable,
                            seal,
                        )
                    {
                        return false;
                    }
                    continue;
                }

                // Legacy and randomization-off streams retain their
                // comparison-based selector. Their historical relation only
                // records the final address ADD, so keep that manifest shape
                // intact while independently checking the V5 stream below.
                let Some(producer_ordinal) = hart.producer_ordinals.first().copied() else {
                    return false;
                };
                let Some(producer) = decode_site(producer_ordinal) else {
                    return false;
                };
                let producer_mnemonic = source_mnemonic_if_traceable(&producer.to_string());
                let producer_operands = producer.register_operands();
                let producer_destination =
                    unique_integer_register(&producer_operands, RuntimeOperandUsage::Destination);
                let producer_sources =
                    integer_register_numbers(&producer_operands, RuntimeOperandUsage::Source);
                let Some(address_index) = hart.address_index_register else {
                    return false;
                };
                if hart.producer_ordinals.len() != 1
                    || producer_ordinal.checked_add(1) != Some(hart.target_ordinal)
                    || !in_body(producer_ordinal)
                    || producer_mnemonic.as_deref() != Some("add")
                    || producer_destination != Some(hart.address_register)
                    || hart.address_register == 0
                    || producer_sources.len() != 2
                    || !producer_sources.contains(&hart.address_register)
                    || address_index == 0
                    || address_index == hart.address_register
                    || !producer_sources.contains(&address_index)
                    || hart.readback_ordinal.is_some()
                    || hart.readback_destination_register.is_some()
                    || hart.consumer_ordinal.is_some()
                {
                    return false;
                }
            }
            DataflowRelationGoal::DataLate => {
                let Some(readback_ordinal) = hart.readback_ordinal else {
                    return false;
                };
                let Some(consumer_ordinal) = hart.consumer_ordinal else {
                    return false;
                };
                let Some(first_ordinal) = hart.producer_ordinals.first().copied() else {
                    return false;
                };
                let Some(second_ordinal) = hart.producer_ordinals.get(1).copied() else {
                    return false;
                };
                let (Some(first), Some(second), Some(readback), Some(consumer)) = (
                    decode_site(first_ordinal),
                    decode_site(second_ordinal),
                    decode_site(readback_ordinal),
                    decode_site(consumer_ordinal),
                ) else {
                    return false;
                };
                let first_destination = unique_integer_register(
                    &first.register_operands(),
                    RuntimeOperandUsage::Destination,
                );
                let second_operands = second.register_operands();
                let second_destination =
                    unique_integer_register(&second_operands, RuntimeOperandUsage::Destination);
                let second_sources =
                    integer_register_numbers(&second_operands, RuntimeOperandUsage::Source);
                let readback_operands = readback.register_operands();
                let readback_destination =
                    unique_integer_register(&readback_operands, RuntimeOperandUsage::Destination);
                let readback_shape = source_mnemonic_if_traceable(&readback.to_string())
                    .as_deref()
                    .and_then(|mnemonic| request.scalar_memory_operation(mnemonic));
                let readback_memories = readback.memory_operands();
                let readback_base =
                    unique_integer_register(&readback_operands, RuntimeOperandUsage::MemoryBase);
                let consumer_sources = integer_register_numbers(
                    &consumer.register_operands(),
                    RuntimeOperandUsage::Source,
                );
                let target_store_access_matches = fragment
                    .accesses
                    .iter()
                    .filter(|access| {
                        access.hart_id == hart.hart_id
                            && access.traceable_ordinal == hart.target_ordinal
                            && access.write
                            && !access.poll
                            && access.byte_offset == hart.target_byte_offset
                            && access.width_bytes == hart.target_width_bytes
                    })
                    .count()
                    == 1;
                let readback_load_access_matches = fragment
                    .accesses
                    .iter()
                    .filter(|access| {
                        access.hart_id == hart.hart_id
                            && access.traceable_ordinal == readback_ordinal
                            && !access.write
                            && !access.poll
                            && access.byte_offset == hart.target_byte_offset
                            && access.width_bytes == hart.target_width_bytes
                    })
                    .count()
                    == 1;
                if hart.producer_ordinals.len() != 2
                    || first_ordinal.checked_add(1) != Some(second_ordinal)
                    || second_ordinal.checked_add(1) != Some(hart.target_ordinal)
                    || hart.target_ordinal.checked_add(1) != Some(readback_ordinal)
                    || readback_ordinal.checked_add(1) != Some(consumer_ordinal)
                    || readback_ordinal >= traceable.len()
                    || consumer_ordinal >= traceable.len()
                    || ![
                        first_ordinal,
                        second_ordinal,
                        hart.target_ordinal,
                        readback_ordinal,
                        consumer_ordinal,
                    ]
                    .into_iter()
                    .all(in_body)
                    || !request_gpr_alu_site(&first, request)
                    || !request_gpr_alu_site(&second, request)
                    || !request_gpr_alu_site(&consumer, request)
                    || first_destination.is_none_or(|register| register == 0)
                    || second_destination != hart.store_data_register
                    || hart.store_data_register.is_none()
                    || hart.store_data_register == Some(0)
                    || !first_destination.is_some_and(|register| second_sources.contains(&register))
                    || readback_shape
                        .is_none_or(|(width, is_store, _)| width != target_width || is_store)
                    || readback_memories.len() != 1
                    || readback_memories[0].access
                        != (RuntimeMemoryAccess::Fixed {
                            bytes: u16::from(target_width),
                        })
                    || readback_base != Some(hart.address_register)
                    || readback_destination != hart.readback_destination_register
                    || hart.readback_destination_register.is_none()
                    || hart.readback_destination_register == Some(0)
                    || !readback_destination
                        .is_some_and(|register| consumer_sources.contains(&register))
                    || hart.address_index_register.is_some()
                    || !target_store_access_matches
                    || !readback_load_access_matches
                {
                    return false;
                }
            }
            _ => return false,
        }
    }
    seen_harts.len() == 2 && seen_harts.contains(&0) && seen_harts.contains(&1)
}

/// Independently rebuild the V5 selector -> ANDI -> optional SLLI -> ADD ->
/// focused-access chain from the emitted instruction manifest. Scene IR's
/// `producer_ordinals` are compared with the rebuilt ordinals only after the
/// concrete register versions and bounded dynamic-access envelope agree.
/// This is static emitted evidence; normal retirement/value flow is recorded
/// separately by the differential runner.
fn valid_v5_runtime_address_relation(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    request: &FragmentProgramRequest,
    target_mnemonic: &str,
    relation: &PersistedMemoryDataflowHartRelation,
    traceable: &[&String],
    seal: &riscv_instruction_types::FragmentHartSealRecord,
) -> bool {
    use riscv_instruction_types::FragmentInstructionRole;

    let width = relation.target_width_bytes;
    let dynamic_accesses = fragment
        .dynamic_accesses
        .iter()
        .filter(|access| {
            access.hart_id == relation.hart_id
                && access.traceable_ordinal == relation.target_ordinal
        })
        .collect::<Vec<_>>();
    let [dynamic] = dynamic_accesses.as_slice() else {
        return false;
    };
    let Some((_, is_store, _)) = request.scalar_memory_operation(target_mnemonic) else {
        return false;
    };
    let Some(maximum_span) = dynamic
        .address_maximum_offset
        .checked_sub(dynamic.address_minimum_offset)
    else {
        return false;
    };
    let Some(slot_count) = maximum_span
        .checked_div(u64::from(width.max(1)))
        .and_then(|last_index| last_index.checked_add(1))
    else {
        return false;
    };
    let Some(expected_end) = dynamic.address_maximum_offset.checked_add(u64::from(width)) else {
        return false;
    };
    if width == 0
        || !width.is_power_of_two()
        || dynamic.record_version != riscv_instruction_types::FRAGMENT_DYNAMIC_ACCESS_RECORD_VERSION
        || dynamic.object_id != riscv_instruction_types::FRAGMENT_DATA_SYMBOL
        || dynamic.base_register != relation.address_register
        || dynamic.displacement != 0
        || dynamic.width_bytes != width
        || dynamic.write != is_store
        || dynamic.poll
        || dynamic.invariant
        || dynamic.address_step_bytes != u64::from(width)
        || maximum_span % u64::from(width) != 0
        || !(2..=8).contains(&slot_count)
        || !slot_count.is_power_of_two()
        || dynamic.ownership_start != dynamic.address_minimum_offset
        || dynamic.ownership_end != expected_end
        || relation.target_byte_offset < dynamic.address_minimum_offset
        || relation.target_byte_offset > dynamic.address_maximum_offset
        || (relation.target_byte_offset - dynamic.address_minimum_offset) % u64::from(width) != 0
        || relation.address_register == 0
        || seal.body_start > relation.target_ordinal
        || relation.target_ordinal >= seal.body_end
    {
        return false;
    }

    let Some(roles) = fragment.instruction_roles.get(relation.hart_id as usize) else {
        return false;
    };
    let decode_site = |ordinal: usize| -> Option<RiscvInstruction> {
        let source = traceable.get(ordinal)?;
        RiscvInstruction::decode_asm_with_context(
            source,
            match request.xlen {
                XLen::X32 => IsaDecodeContext::RV32,
                XLen::X64 => IsaDecodeContext::RV64,
            },
        )
        .ok()
    };
    let previous_gpr_definition = |before: usize, register: u8| -> Option<usize> {
        (0..before).rev().find(|ordinal| {
            decode_site(*ordinal).is_some_and(|instruction| {
                unique_integer_register(
                    &instruction.register_operands(),
                    RuntimeOperandUsage::Destination,
                ) == Some(register)
            })
        })
    };
    let Some(final_add_ordinal) = relation.target_ordinal.checked_sub(1) else {
        return false;
    };
    let Some(final_add) = decode_site(final_add_ordinal) else {
        return false;
    };
    let Some(target) = decode_site(relation.target_ordinal) else {
        return false;
    };
    let load_consumer_valid = if is_store {
        relation.consumer_ordinal.is_none()
    } else {
        let Some(target_result) = unique_integer_register(
            &target.register_operands(),
            RuntimeOperandUsage::Destination,
        ) else {
            return false;
        };
        let Some(consumer_ordinal) = relation.consumer_ordinal else {
            return false;
        };
        let Some(consumer) = decode_site(consumer_ordinal) else {
            return false;
        };
        consumer_ordinal == relation.target_ordinal.saturating_add(1)
            && target_result != 0
            && seal.body_start <= consumer_ordinal
            && consumer_ordinal < seal.body_end
            && matches!(
                roles.get(consumer_ordinal),
                Some(FragmentInstructionRole::RandomBody)
            )
            && request_gpr_alu_site(&consumer, request)
            && integer_register_numbers(
                &consumer.register_operands(),
                RuntimeOperandUsage::Source,
            )
            .contains(&target_result)
    };
    let final_sources =
        integer_register_numbers(&final_add.register_operands(), RuntimeOperandUsage::Source);
    let Some(index_register) = relation.address_index_register else {
        return false;
    };
    if source_mnemonic_if_traceable(&final_add.to_string()).as_deref() != Some("add")
        || unique_integer_register(
            &final_add.register_operands(),
            RuntimeOperandUsage::Destination,
        ) != Some(relation.address_register)
        || final_sources.len() != 2
        || !final_sources.contains(&relation.address_register)
        || !final_sources.contains(&index_register)
        || index_register == 0
        || index_register == relation.address_register
        || source_mnemonic_if_traceable(&target.to_string())
            .is_none_or(|mnemonic| !mnemonic.eq_ignore_ascii_case(target_mnemonic))
        || unique_integer_register(&target.register_operands(), RuntimeOperandUsage::MemoryBase)
            != Some(relation.address_register)
        || seal.body_start > final_add_ordinal
        || !matches!(
            roles.get(final_add_ordinal),
            Some(FragmentInstructionRole::RequiredStep)
        )
        || !matches!(
            roles.get(relation.target_ordinal),
            Some(FragmentInstructionRole::RequiredStep)
        )
        || !load_consumer_valid
    {
        return false;
    }

    let index_definition = previous_gpr_definition(final_add_ordinal, index_register);
    let (mask_ordinal, shift_ordinal) = if width == 1 {
        let Some(mask_ordinal) = index_definition else {
            return false;
        };
        (mask_ordinal, None)
    } else {
        let Some(shift_ordinal) = index_definition else {
            return false;
        };
        let Some(mask_ordinal) = previous_gpr_definition(shift_ordinal, index_register) else {
            return false;
        };
        let Some(shift) = decode_site(shift_ordinal) else {
            return false;
        };
        if source_mnemonic_if_traceable(&shift.to_string()).as_deref() != Some("slli")
            || unique_integer_register(&shift.register_operands(), RuntimeOperandUsage::Destination)
                != Some(index_register)
            || integer_register_numbers(&shift.register_operands(), RuntimeOperandUsage::Source)
                != [index_register]
            || instruction_last_immediate(&shift) != Some(i64::from(width.trailing_zeros()))
            || !matches!(
                roles.get(shift_ordinal),
                Some(FragmentInstructionRole::RequiredStep)
            )
        {
            return false;
        }
        (mask_ordinal, Some(shift_ordinal))
    };
    let Some(mask) = decode_site(mask_ordinal) else {
        return false;
    };
    let Some(selector_register) =
        unique_integer_register(&mask.register_operands(), RuntimeOperandUsage::Source)
    else {
        return false;
    };
    let Some(selector_ordinal) = previous_gpr_definition(mask_ordinal, selector_register) else {
        return false;
    };
    let Some(selector) = decode_site(selector_ordinal) else {
        return false;
    };
    let mut reconstructed = vec![selector_ordinal, mask_ordinal];
    reconstructed.extend(shift_ordinal);
    reconstructed.push(final_add_ordinal);
    if relation.producer_ordinals != reconstructed
        || selector_ordinal + 1 != mask_ordinal
        || shift_ordinal.is_some_and(|shift| mask_ordinal + 1 != shift)
        || selector_ordinal < seal.body_start
        || !matches!(
            roles.get(selector_ordinal),
            Some(FragmentInstructionRole::RandomBody)
        )
        || !matches!(
            roles.get(mask_ordinal),
            Some(FragmentInstructionRole::RequiredStep)
        )
        || source_mnemonic_if_traceable(&mask.to_string()).as_deref() != Some("andi")
        || unique_integer_register(&mask.register_operands(), RuntimeOperandUsage::Destination)
            != Some(index_register)
        || integer_register_numbers(&mask.register_operands(), RuntimeOperandUsage::Source)
            != [selector_register]
        || instruction_last_immediate(&mask) != Some((slot_count - 1) as i64)
        || selector_register == 0
        || selector_register == relation.address_register
        || selector_register == index_register
        || !request_gpr_alu_site(&selector, request)
        || unique_integer_register(
            &selector.register_operands(),
            RuntimeOperandUsage::Destination,
        ) != Some(selector_register)
    {
        return false;
    }

    // The last writer of each consumed intermediate register must be the
    // reconstructed site. This rejects stale Scene ordinals and accidental
    // register reuse that would sever the selector's actual data dependency.
    previous_gpr_definition(mask_ordinal, selector_register) == Some(selector_ordinal)
        && previous_gpr_definition(final_add_ordinal, index_register)
            == shift_ordinal.or(Some(mask_ordinal))
}

fn unique_integer_register(
    operands: &[riscv_instruction_types::RuntimeRegisterOperand],
    usage: RuntimeOperandUsage,
) -> Option<u8> {
    let registers = integer_register_numbers(operands, usage);
    (registers.len() == 1).then(|| registers[0])
}

fn integer_register_numbers(
    operands: &[riscv_instruction_types::RuntimeRegisterOperand],
    usage: RuntimeOperandUsage,
) -> Vec<u8> {
    operands
        .iter()
        .filter(|operand| operand.usage == usage && operand.register.bank == RegisterBank::Integer)
        .map(|operand| operand.register.physical_number)
        .collect()
}

fn request_gpr_alu_site(instruction: &RiscvInstruction, request: &FragmentProgramRequest) -> bool {
    let Some(mnemonic) = source_mnemonic_if_traceable(&instruction.to_string()) else {
        return false;
    };
    request.supports_instruction(&mnemonic)
        && request
            .alu_ops
            .iter()
            .any(|candidate| candidate == &mnemonic)
        && (matches!(
            super::spec::integer_alu_shape(&mnemonic, request.xlen),
            Some(
                super::spec::IntegerAluShape::Binary
                    | super::spec::IntegerAluShape::Unary
                    | super::spec::IntegerAluShape::Immediate { .. }
            )
        ) || (request.focus_alu_opcode.as_deref() == Some(mnemonic.as_str())
            && focused_integer_alu_shape(&mnemonic, request.xlen).is_some())
            || randomized_focused_integer_alu_shape(&mnemonic, request.xlen).is_some())
        && instruction.memory_operands().is_empty()
        && instruction
            .register_operands()
            .iter()
            .all(|operand| operand.register.bank == RegisterBank::Integer)
}

/// Validate Scene IR role/link annotations against the actual static source
/// stream before counting them. This keeps stale metadata from inflating
/// coverage while allowing older manifests without the field to remain
/// reportable.
fn validated_dataflow_sites(
    dataflow_sites: &serde_json::Value,
    instruction_manifest: &[Vec<String>],
) -> Option<Vec<PersistedDataflowSite>> {
    use std::collections::BTreeSet;

    let sites =
        serde_json::from_value::<Vec<PersistedDataflowSite>>(dataflow_sites.clone()).ok()?;
    if instruction_manifest.len() != 2 {
        return None;
    }

    let source_mnemonics: Vec<Vec<String>> = instruction_manifest
        .iter()
        .map(|hart| {
            hart.iter()
                .filter_map(|source| source_mnemonic_if_traceable(source))
                .collect()
        })
        .collect();
    let mut site_ids = BTreeSet::<(u32, usize)>::new();
    for site in &sites {
        if site.hart_id >= 2
            || site.mnemonic.is_empty()
            || site.mnemonic.trim() != site.mnemonic
            || site.mnemonic.chars().any(char::is_whitespace)
            || source_mnemonics
                .get(site.hart_id as usize)
                .and_then(|hart| hart.get(site.ordinal))
                .is_none_or(|mnemonic| !mnemonic.eq_ignore_ascii_case(&site.mnemonic))
            || site.stage_id.as_ref().is_some_and(String::is_empty)
            || !site_ids.insert((site.hart_id, site.ordinal))
        {
            return None;
        }

        if site.roles.is_empty() {
            return None;
        }
        let mut role_ids = BTreeSet::new();
        if site.roles.iter().any(|role| {
            !matches!(
                role.as_str(),
                "Producer"
                    | "FocusedTarget"
                    | "RandomizedTarget"
                    | "Consumer"
                    | "IndependentPressure"
            ) || !role_ids.insert(role.as_str())
        }) {
            return None;
        }
    }

    // Materialized dependencies are references to other sites in this same
    // annotation. Reject malformed/out-of-range references rather than
    // accepting a plausible role count detached from its provenance.
    for site in &sites {
        let mut related = BTreeSet::new();
        if site.related_sites.iter().any(|reference| {
            reference.hart_id >= 2
                || reference.hart_id == site.hart_id && reference.ordinal == site.ordinal
                || !site_ids.contains(&(reference.hart_id, reference.ordinal))
                || !related.insert((reference.hart_id, reference.ordinal))
        }) {
            return None;
        }
    }

    Some(sites)
}

fn source_mnemonic_if_traceable(source: &str) -> Option<String> {
    let text = source.trim();
    if text.is_empty()
        || text.starts_with('.')
        || text.ends_with(':')
        || text.starts_with('#')
        || text.starts_with("//")
        || text.starts_with(';')
    {
        return None;
    }
    text.split_whitespace()
        .next()
        .map(|mnemonic| mnemonic.to_ascii_lowercase())
}

fn supported_instruction_domain(
    inventory: InstructionPolicyInventory,
    request: &FragmentProgramRequest,
    enabled_domain: &[(FragmentKind, super::kinds::VariantShape)],
    supported_domain: &[(FragmentKind, super::kinds::VariantShape)],
) -> Vec<FragmentInstructionCoverage> {
    let mut candidate_request = unfocused_request(request);
    for kind in FragmentKind::ALL {
        candidate_request
            .kind_weights
            .insert(kind.as_str().to_string(), 1.0);
    }
    let amo_domain: std::collections::BTreeSet<_> =
        request.supported_amo_opcodes().into_iter().collect();
    let scalar_memory_domain: std::collections::BTreeSet<_> = request
        .supported_scalar_memory_opcodes()
        .into_iter()
        .collect();
    let branch_domain: std::collections::BTreeSet<_> = request
        .supported_conditional_branch_opcodes()
        .into_iter()
        .collect();
    let randomized_body_available =
        request.randomization == FragmentRandomization::On && request.body_length_range.max > 0;
    let slot_families = [
        "IntegerAlu",
        "OrdinaryAmo",
        "ScalarMemory",
        "ConditionalBranch",
        "FpArithmetic",
        "VectorArithmetic",
    ];
    // Existing emitters focus by mnemonic. They can attribute an emitted
    // mnemonic to one catalog form only when the active request exposes a
    // single distinct supported form with that spelling. Collapse only
    // identical normalized form metadata here; semantic aliases and encoding
    // overlaps remain separate unless the form fields themselves agree.
    let mut supported_forms_by_mnemonic =
        BTreeMap::<String, Vec<InstructionPolicyInventoryRow>>::new();
    for row in inventory.rows.iter().filter(|row| row.supported_by_request) {
        let mnemonic = row.mnemonic.to_ascii_lowercase();
        let forms = supported_forms_by_mnemonic
            .entry(mnemonic.clone())
            .or_default();
        if !forms
            .iter()
            .any(|form| same_normalized_catalog_form(form, row, &mnemonic))
        {
            forms.push(row.clone());
        }
    }
    let supported_form_ids_by_mnemonic = supported_forms_by_mnemonic
        .into_iter()
        .map(|(mnemonic, mut forms)| {
            forms.sort_by_key(|form| form.catalog_index);
            let ids = forms
                .into_iter()
                .map(|form| format!("{mnemonic}#catalog-row-{}", form.catalog_index))
                .collect::<Vec<_>>();
            (mnemonic, ids)
        })
        .collect::<BTreeMap<_, _>>();
    let mut instructions: Vec<_> = inventory
        .rows
        .into_iter()
        .map(|row| {
            let canonical_mnemonic = row.mnemonic.to_ascii_lowercase();
            let supported_form_ids = supported_form_ids_by_mnemonic
                .get(&canonical_mnemonic)
                .cloned()
                .unwrap_or_default();
            let can_bind_catalog_form_by_mnemonic = supported_form_ids.len() == 1;
            let ambiguous_form_reason = (row.supported_by_request
                && !can_bind_catalog_form_by_mnemonic)
                .then(|| {
                    format!(
                        "multiple request-supported catalog forms share mnemonic `{canonical_mnemonic}` ({}); the randomized emitter accepts mnemonic focus only and cannot select one form independently",
                        supported_form_ids.join(", ")
                    )
                });
            let eligible_random_alu_slot = randomized_body_available
                && row.supported_by_request
                && can_bind_catalog_form_by_mnemonic
                && request.alu_ops.iter().any(|operation| {
                    operation == &row.mnemonic
                        && alu_slot_can_emit_for_request(request, operation)
                        && enabled_domain.iter().any(|(kind, shape)| {
                            super::kinds::variant_has_alu_slot(
                                request, *kind, shape.name, operation,
                            )
                        })
                });
            let eligible_random_amo_slot = randomized_body_available
                && row.supported_by_request
                && can_bind_catalog_form_by_mnemonic
                && amo_slot_can_emit_for_request(request, &row.mnemonic, &amo_domain)
                && enabled_domain.iter().any(|(kind, shape)| {
                    *kind == FragmentKind::PrivateMem && shape.name == "private-memory-mix"
                });
            let eligible_random_memory_slot = randomized_body_available
                && row.supported_by_request
                && can_bind_catalog_form_by_mnemonic
                && scalar_memory_domain.contains(&row.mnemonic)
                && scalar_memory_slot_can_emit_for_request(request, &row.mnemonic)
                && enabled_domain.iter().any(|(kind, shape)| {
                    *kind == FragmentKind::PrivateMem && shape.name == "private-memory-mix"
                });
            let eligible_random_branch_slot = randomized_body_available
                && row.supported_by_request
                && can_bind_catalog_form_by_mnemonic
                && branch_domain.contains(&row.mnemonic)
                && enabled_domain.iter().any(|(kind, shape)| {
                    *kind == FragmentKind::Reg
                        && matches!(shape.name, "dependent-branch" | "forward-diamond")
                });
            let eligible_random_fp_slot = row.supported_by_request
                && can_bind_catalog_form_by_mnemonic
                && request
                    .supported_fp_opcodes()
                    .iter()
                    .any(|operation| operation == &row.mnemonic)
                && randomized_body_available
                && enabled_domain.iter().any(|(kind, shape)| {
                    *kind == FragmentKind::OrderedShared && shape.name == "fp-rounding"
                });
            let eligible_random_vector_slot = row.supported_by_request
                && can_bind_catalog_form_by_mnemonic
                && request
                    .supported_vector_opcodes()
                    .iter()
                    .any(|operation| operation == &row.mnemonic)
                && randomized_body_available
                && enabled_domain.iter().any(|(kind, shape)| {
                    *kind == FragmentKind::OrderedShared && shape.name == "vector-frozen"
                });
            let random_slot_eligibility = slot_families
                .iter()
                .map(|family| InstructionRandomSlotEligibility {
                    slot_family: (*family).to_string(),
                    eligible: match *family {
                        "IntegerAlu" => eligible_random_alu_slot,
                        "OrdinaryAmo" => eligible_random_amo_slot,
                        "ScalarMemory" => eligible_random_memory_slot,
                        "ConditionalBranch" => eligible_random_branch_slot,
                        "FpArithmetic" => eligible_random_fp_slot,
                        _ => eligible_random_vector_slot,
                    },
                    reason: random_slot_reason(
                        *family,
                        &row.mnemonic,
                        row.supported_by_request,
                        &row.policy_reason,
                        request,
                        &candidate_request,
                        &amo_domain,
                        &scalar_memory_domain,
                        &branch_domain,
                        enabled_domain,
                        supported_domain,
                        ambiguous_form_reason.as_deref(),
                    ),
                })
                .collect();
            FragmentInstructionCoverage {
                mnemonic: row.mnemonic.clone(),
                catalogued: true,
                catalog_index: Some(row.catalog_index),
                primary_extension: Some(row.primary_extension.clone()),
                required_extensions: row.required_extensions.clone(),
                explicitly_focused_target: [
                    request.focus_alu_opcode.as_deref(),
                    request.focus_amo_opcode.as_deref(),
                    request.focus_memory_opcode.as_deref(),
                    request.focus_fp_opcode.as_deref(),
                    request.focus_vector_opcode.as_deref(),
                    request.focus_branch_opcode.as_deref(),
                ]
                .into_iter()
                .flatten()
                .any(|target| target == row.mnemonic),
                supported_by_request: Some(row.supported_by_request),
                eligible_random_alu_slot,
                eligible_random_amo_slot,
                eligible_random_memory_slot,
                eligible_random_branch_slot,
                eligible_random_fp_slot,
                eligible_random_vector_slot,
                random_slot_eligibility,
                policy_status: Some(row.policy_status),
                policy_reason: Some(row.policy_reason),
                csr_access_policy: row.csr_access_policy.clone(),
                encoding_identity_status: Some(row.encoding_identity_status),
                policy_family: Some(row.family),
                emitted_source_count: 0,
                randomized_body_source_count: 0,
                body_source_count: 0,
                outside_body_source_count: 0,
                system_code_source_count: 0,
            }
        })
        .collect();
    instructions.sort_by(|left, right| left.mnemonic.cmp(&right.mnemonic));
    instructions
}

fn random_slot_reason(
    family: &str,
    mnemonic: &str,
    supported: bool,
    policy_reason: &str,
    request: &FragmentProgramRequest,
    candidate_request: &FragmentProgramRequest,
    amo_domain: &std::collections::BTreeSet<String>,
    scalar_memory_domain: &std::collections::BTreeSet<String>,
    branch_domain: &std::collections::BTreeSet<String>,
    enabled_domain: &[(FragmentKind, super::kinds::VariantShape)],
    supported_domain: &[(FragmentKind, super::kinds::VariantShape)],
    ambiguous_form_reason: Option<&str>,
) -> String {
    let randomized_body_available =
        request.randomization == FragmentRandomization::On && request.body_length_range.max > 0;
    let eligible = supported
        && ambiguous_form_reason.is_none()
        && match family {
            "IntegerAlu" => {
                randomized_body_available
                    && request.alu_ops.iter().any(|op| op == mnemonic)
                    && alu_slot_can_emit_for_request(request, mnemonic)
                    && enabled_domain.iter().any(|(kind, shape)| {
                        super::kinds::variant_has_alu_slot(request, *kind, shape.name, mnemonic)
                    })
            }
            "OrdinaryAmo" => {
                randomized_body_available
                    && amo_slot_can_emit_for_request(request, mnemonic, amo_domain)
                    && enabled_domain.iter().any(|(kind, shape)| {
                        *kind == FragmentKind::PrivateMem && shape.name == "private-memory-mix"
                    })
            }
            "ScalarMemory" => {
                randomized_body_available
                    && scalar_memory_domain.contains(mnemonic)
                    && scalar_memory_slot_can_emit_for_request(request, mnemonic)
                    && enabled_domain.iter().any(|(kind, shape)| {
                        *kind == FragmentKind::PrivateMem && shape.name == "private-memory-mix"
                    })
            }
            "ConditionalBranch" => {
                randomized_body_available
                    && branch_domain.contains(mnemonic)
                    && enabled_domain.iter().any(|(kind, shape)| {
                        *kind == FragmentKind::Reg
                            && matches!(shape.name, "dependent-branch" | "forward-diamond")
                    })
            }
            "FpArithmetic" => {
                request
                    .supported_fp_opcodes()
                    .iter()
                    .any(|operation| operation == mnemonic)
                    && randomized_body_available
                    && enabled_domain.iter().any(|(kind, shape)| {
                        *kind == FragmentKind::OrderedShared && shape.name == "fp-rounding"
                    })
            }
            "VectorArithmetic" => {
                request
                    .supported_vector_opcodes()
                    .iter()
                    .any(|operation| operation == mnemonic)
                    && randomized_body_available
                    && enabled_domain.iter().any(|(kind, shape)| {
                        *kind == FragmentKind::OrderedShared && shape.name == "vector-frozen"
                    })
            }
            _ => false,
        };
    if eligible {
        return "eligible in at least one currently enabled randomized slot; this does not mean it was selected or executed".into();
    }
    if !supported {
        return format!("not supported by the active XLEN/extension request: {policy_reason}");
    }
    if request.randomization == FragmentRandomization::Off || request.body_length_range.max == 0 {
        return "the request disables randomized slot operations (randomization is off or the body budget is zero)".into();
    }
    if let Some(reason) = ambiguous_form_reason {
        return format!("not eligible for exact-form attribution: {reason}");
    }
    if family == "FpArithmetic"
        && request
            .supported_fp_opcodes()
            .iter()
            .all(|op| op != mnemonic)
    {
        return "the current fp-rounding arithmetic point does not expose this precision/extension form".into();
    }
    if family == "VectorArithmetic"
        && request
            .supported_vector_opcodes()
            .iter()
            .all(|op| op != mnemonic)
    {
        return "the current vector-frozen arithmetic point does not expose this integer arithmetic form".into();
    }
    if family == "IntegerAlu"
        && matches!(
            super::spec::integer_alu_shape(mnemonic, request.xlen),
            Some(super::spec::IntegerAluShape::ImmediateOnly { .. })
        )
        && request.focus_alu_opcode.as_deref() != Some(mnemonic)
    {
        return "this source-free ALU form requires exact focus; its result is consumed by the following value-carrying ALU slot".into();
    }
    if family == "ScalarMemory" && !scalar_memory_slot_can_emit_for_request(request, mnemonic) {
        return "this access form needs an exact focus or more body accesses than the current budget permits".into();
    }
    if family == "ConditionalBranch" && !branch_domain.contains(mnemonic) {
        return "the active request's XLEN/extension domain does not expose this conditional branch form".into();
    }
    let compatible_candidates = supported_domain
        .iter()
        .filter(|(kind, shape)| match family {
            "IntegerAlu" => {
                super::kinds::variant_has_alu_slot(candidate_request, *kind, shape.name, mnemonic)
            }
            "OrdinaryAmo" | "ScalarMemory" => {
                *kind == FragmentKind::PrivateMem && shape.name == "private-memory-mix"
            }
            "ConditionalBranch" => {
                *kind == FragmentKind::Reg
                    && matches!(shape.name, "dependent-branch" | "forward-diamond")
            }
            "FpArithmetic" => *kind == FragmentKind::OrderedShared && shape.name == "fp-rounding",
            _ => *kind == FragmentKind::OrderedShared && shape.name == "vector-frozen",
        })
        .map(|(kind, shape)| (*kind, shape.name))
        .collect::<Vec<_>>();
    if !compatible_candidates.is_empty() {
        let weighted_candidate = compatible_candidates.iter().any(|(kind, _)| {
            request
                .kind_weights
                .get(kind.as_str())
                .is_some_and(|weight| *weight > 0.0)
        });
        return if weighted_candidate {
            "a compatible slot exists in the companion sampling domain; a focused shape, if present, is prioritized first".into()
        } else {
            "a compatible slot exists, but all compatible fragment kinds have zero sampling weight"
                .into()
        };
    }
    match family {
        "IntegerAlu" if !request.alu_ops.iter().any(|op| op == mnemonic) => {
            "the active request's integer ALU opcode domain does not include this supported form".into()
        }
        "OrdinaryAmo" if !amo_domain.contains(mnemonic) => {
            "the active request's AMO width/PMA domain does not expose this form".into()
        }
        "ScalarMemory" if !scalar_memory_domain.contains(mnemonic) => {
            "the active request's scalar memory width/layout domain does not expose this form".into()
        }
        "IntegerAlu" => "no currently enabled paired-fragment slot can emit this ALU form under its dataflow contract".into(),
        "OrdinaryAmo" => "no currently enabled private-memory-mix slot can emit ordinary AMOs".into(),
        "ScalarMemory" => "no currently enabled private-memory-mix slot can emit this scalar memory form".into(),
        "ConditionalBranch" => "no currently enabled closed REG branch slot can emit this conditional branch form".into(),
        "FpArithmetic" => "no currently enabled fp-rounding slot can emit this arithmetic form".into(),
        _ => "no currently enabled vector-frozen slot can emit this arithmetic form".into(),
    }
}

/// A source-free integer form cannot consume a producer value. The scene
/// planner emits it only as an exact focused target, then chains one or more
/// value-carrying ALU consumers from its result.
fn alu_slot_can_emit_for_request(request: &FragmentProgramRequest, mnemonic: &str) -> bool {
    match super::spec::integer_alu_shape(mnemonic, request.xlen) {
        Some(super::spec::IntegerAluShape::ImmediateOnly { .. }) => {
            request
                .focus_alu_opcode
                .as_deref()
                .is_none_or(|focused| focused == mnemonic)
                && request.alu_ops.iter().any(|candidate| {
                    request.supports_instruction(candidate)
                        && matches!(
                            super::spec::integer_alu_shape(candidate, request.xlen),
                            Some(
                                super::spec::IntegerAluShape::Unary
                                    | super::spec::IntegerAluShape::Binary
                                    | super::spec::IntegerAluShape::Immediate { .. }
                            )
                        )
                        || (request.supports_instruction(candidate)
                            && randomized_focused_integer_alu_shape(candidate, request.xlen)
                                .is_some())
                })
        }
        Some(_) => true,
        None if randomized_focused_integer_alu_shape(mnemonic, request.xlen).is_some() => true,
        None if request.focus_alu_opcode.as_deref() == Some(mnemonic) => {
            let Some(focused) = focused_integer_alu_shape(mnemonic, request.xlen) else {
                return false;
            };
            if matches!(
                focused.dataflow,
                super::spec::IntegerAluShape::ImmediateOnly { .. }
            ) {
                request.alu_ops.iter().any(|candidate| {
                    request.supports_instruction(candidate)
                        && (matches!(
                            super::spec::integer_alu_shape(candidate, request.xlen),
                            Some(
                                super::spec::IntegerAluShape::Unary
                                    | super::spec::IntegerAluShape::Binary
                                    | super::spec::IntegerAluShape::Immediate { .. }
                            )
                        ) || randomized_focused_integer_alu_shape(candidate, request.xlen)
                            .is_some())
                })
            } else {
                true
            }
        }
        None => false,
    }
}

/// Return whether the current private-memory emitter can produce this exact
/// AMO catalog spelling. Functional AMO selection is canonicalized by width;
/// aq/rl spellings are selected independently only if that exact form is
/// present in the request's extension profile.
fn amo_slot_can_emit_for_request(
    request: &FragmentProgramRequest,
    mnemonic: &str,
    canonical_domain: &std::collections::BTreeSet<String>,
) -> bool {
    if canonical_domain.contains(mnemonic) {
        return true;
    }
    let Some(rest) = mnemonic.strip_prefix("amo") else {
        return false;
    };
    let Some((operation, form)) = rest.split_once('.') else {
        return false;
    };
    ["b", "h", "w", "d"].into_iter().any(|width| {
        let Some(ordering) = form.strip_prefix(width) else {
            return false;
        };
        if !matches!(ordering, "" | ".aq" | ".rl" | ".aqrl") {
            return false;
        }
        let canonical = format!("amo{operation}.{width}");
        canonical_domain.contains(&canonical) && request.supports_instruction(mnemonic)
    })
}

/// The generic memory mix emits unsigned loads and, with at least two body
/// accesses, a store/readback pair. Signed loads remain available as exact
/// focused targets, where the emitter preserves their sign-extension form.
fn scalar_memory_slot_can_emit_for_request(
    request: &FragmentProgramRequest,
    mnemonic: &str,
) -> bool {
    let Some((_, is_store, _)) = request.scalar_memory_operation(mnemonic) else {
        return false;
    };
    if request.focus_memory_opcode.as_deref() == Some(mnemonic) {
        return true;
    }
    if request.body_length_range.max >= 2 {
        return true;
    }
    request.focus_memory_opcode.is_none() && !is_store
}
