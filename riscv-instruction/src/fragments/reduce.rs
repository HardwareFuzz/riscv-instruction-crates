//! Whole-instance deletion for a composed paired-fragment program.
//!
//! Reduction removes complete instances rather than instruction spans: a
//! sealed instance owns one INIT/READY/BODY/DONE block on both harts and a
//! sparse set of one-shot control words, so both harts' raw block instructions
//! must disappear together. Retained instances keep their identity, seeds and
//! control-word ownership; only the joint permutation order and the derived
//! ordinal bookkeeping are rebuilt.

use std::collections::{BTreeMap, BTreeSet};

use riscv_instruction_types::{
    AsmDecodeWithContext, FragmentAccessRecord, FragmentDynamicAccessRecord,
    FragmentHartSealRecord, FragmentInstructionRole, FragmentInstanceRecord, FragmentInterleaving,
    FragmentKind, FragmentPlanRecord, FragmentPollRecord, FragmentSharedAccess,
    IsaDecodeContext, MultihartSequenceEffectPhase, RegisterBank, RuntimeOperandAccess,
    RuntimeOperandUsage,
};
use serde::Deserialize;

use crate::RiscvInstruction;

use super::composer::{
    ComposedFragmentProgram, HartStream, append_system_code_artifacts, compose_fragment_program,
    hart_program_record,
};
use super::spec::{
    B1AddressLateReductionOverride, B1PrivateMemoryMixReductionOverride, DataflowRelationGoal, FragmentProgramRequest,
    FragmentRandomization, FragmentSpec, InclusiveRange, OwnerRandomBodyReductionOverride,
    OwnerRandomBodyReductionShape, S06FalseSharingReductionOverride,
    S05AccessReductionOverride, S05AccessReductionVariant, S07KnownImageReductionOverride,
    S02StoreMergeReductionOverride,
    S21FpRoundingReductionOverride, B3RuntimeInitInvariantReductionOverride,
    S22VectorFrozenConsumerReductionOverride, S15LrscRetryReductionOverride,
    S20CmoRelationReductionOverride,
    S04StaticAliasReductionOverride,
    SharedTableReadReductionOverride,
};
use super::validate::{FragmentValidationError, validate_composed_program};

/// Result of a bounded, failure-preserving whole-instance reduction.
#[derive(Clone, Debug)]
pub struct FragmentReductionResult {
    /// The reduced program found within the configured predicate budget.
    pub program: ComposedFragmentProgram,
    /// Number of candidate programs evaluated, excluding the original program.
    pub candidate_attempts: usize,
    /// Instance IDs removed from the original program.
    pub removed_instance_ids: Vec<u64>,
}

/// Result of reducing the randomized per-fragment BODY budget.
///
/// This reducer operates at request scope: each candidate is recomposed from
/// the original generator request with a lower BODY budget, so all selected
/// fragment instances are rebuilt together. It can therefore change which
/// randomized producer/consumer operations are emitted, but it does not delete
/// an individual instruction or minimize one producer/consumer chain in
/// isolation. Consumers that need instruction-level minimization must not
/// infer it from a reduced budget.
#[derive(Clone, Debug)]
pub struct FragmentBodyBudgetReductionResult {
    /// The lowest-budget composed program that preserved the failure predicate
    /// among the candidates evaluated, or the original program if none did.
    pub program: ComposedFragmentProgram,
    /// Inclusive body-length range recorded in the returned generator request.
    /// For a request with randomization disabled, this is the original range;
    /// `reduced_budget` reports the effective (zero) randomized budget.
    pub body_length_range: InclusiveRange,
    /// Effective upper randomized operation budget in the returned program.
    /// This is zero when randomization is disabled or the request was already
    /// at a zero budget.
    pub reduced_budget: u64,
    /// Number of lower-budget compositions attempted, including candidates
    /// rejected by composition before the failure predicate could run.
    pub candidate_attempts: usize,
    /// Number of candidate budgets that could not be recomposed under the
    /// original request's fixed ISA, resources, focus and packing constraints.
    pub composition_rejections: usize,
}

/// Result of shortening an ordinary B0 or relation-certified B4/S08/S11
/// RandomBody stream in exactly one paired fragment while keeping the
/// request-wide budget and peer instance source streams fixed.
#[derive(Clone, Debug)]
pub struct FragmentOwnerRandomBodyReductionResult {
    pub program: ComposedFragmentProgram,
    pub owner_instance_id: u64,
    pub shape: OwnerRandomBodyReductionShape,
    pub original_body_length: usize,
    pub reduced_body_length: usize,
    pub original_random_body_site_count: usize,
    pub reduced_random_body_site_count: usize,
    pub candidate_attempts: usize,
    pub composition_rejections: usize,
    pub relation_rejections: usize,
}

/// Result of reducing one B2 shared-table reader by complete paired
/// read/consumer iterations. The request-wide budget and the initialized
/// shared table remain unchanged.
#[derive(Clone, Debug)]
pub struct FragmentSharedTableReadReductionResult {
    pub program: ComposedFragmentProgram,
    pub owner_instance_id: u64,
    pub original_body_length: usize,
    pub reduced_body_length: usize,
    pub original_iteration_span_count: usize,
    pub reduced_iteration_span_count: usize,
    pub candidate_attempts: usize,
    pub composition_rejections: usize,
    pub relation_rejections: usize,
}

/// Result of shortening one ordinary B1 private-memory-mix owner by complete
/// mixed-memory iterations while preserving its original INIT access plan.
#[derive(Clone, Debug)]
pub struct FragmentB1PrivateMemoryMixReductionResult {
    pub program: ComposedFragmentProgram,
    pub owner_instance_id: u64,
    pub original_body_length: usize,
    pub reduced_body_length: usize,
    pub original_random_body_site_count: usize,
    pub reduced_random_body_site_count: usize,
    pub candidate_attempts: usize,
    pub composition_rejections: usize,
    pub relation_rejections: usize,
}

/// Result of minimizing a request-focused integer ALU producer/consumer path.
///
/// Candidates are rebuilt from the original request at smaller operation
/// budgets. The exact focused opcode and its connected dataflow component are
/// retained; optional operations outside that component may be removed by the
/// composer. This is deliberately not raw instruction deletion: every
/// candidate still passes the normal fragment builder and sealed-program
/// validator.
#[derive(Clone, Debug)]
pub struct FragmentAluChainReductionResult {
    /// The reduced composed program, or the original when no strictly smaller
    /// focused ALU component preserved the failure predicate.
    pub program: ComposedFragmentProgram,
    /// Exact request-focused ALU opcode retained in the candidate.
    pub focused_opcode: String,
    /// Number of connected producer/target/consumer sites across focused
    /// hart-local ALU components before reduction.
    pub original_chain_site_count: usize,
    /// Number of connected sites in the returned program.
    pub reduced_chain_site_count: usize,
    /// Request-wide randomized operation budget recorded by the returned
    /// program. The ALU shape may expand this to its legal producer/target/
    /// consumer minimum.
    pub reduced_budget: u64,
    /// Number of lower-budget candidates evaluated, excluding the original.
    pub candidate_attempts: usize,
    /// Number of budgets rejected by the composer before predicate evaluation.
    pub composition_rejections: usize,
}

/// Result of reducing a sealed S13/PPO12 cross-hart publication, poll,
/// dependent-store, read-back, and consumer relation.
#[derive(Clone, Debug)]
pub struct FragmentS13Ppo12ReductionResult {
    /// The reduced composed program, or the original if no smaller certified
    /// S13 relation preserved the caller's failure predicate.
    pub program: ComposedFragmentProgram,
    /// Number of S13/PPO12 instances whose full sealed relation was retained.
    pub relation_count: usize,
    /// Producer and consumer dataflow sites across the original relations.
    pub original_linked_site_count: usize,
    /// Producer and consumer dataflow sites in the returned program.
    pub reduced_linked_site_count: usize,
    /// Effective randomized operation budget in the returned request.
    pub reduced_budget: u64,
    /// Lower-budget candidates evaluated, excluding the original program.
    pub candidate_attempts: usize,
    /// Candidates rejected while composing or validating the sealed program.
    pub composition_rejections: usize,
    /// Composed candidates rejected before the failure predicate because the
    /// typed S13 relation was absent, malformed, or not strictly smaller.
    pub relation_rejections: usize,
}

/// Result of reducing a materialized S16 guaranteed-CAS payload, return-value,
/// memory-readback and consumer relation.
#[derive(Clone, Debug)]
pub struct FragmentS16CasRelationReductionResult {
    /// The reduced program, or the original if no smaller certified S16
    /// relation preserved the caller's failure predicate.
    pub program: ComposedFragmentProgram,
    /// Number of S16 instances whose full typed relation was retained.
    pub relation_count: usize,
    /// Producer, CAS, readback and consumer sites across the original
    /// relations. Readback count is covered by each validated CAS iteration.
    pub original_linked_site_count: usize,
    /// Producer, CAS, readback and consumer sites in the returned program.
    pub reduced_linked_site_count: usize,
    /// Effective randomized operation budget in the returned request.
    pub reduced_budget: u64,
    /// Lower-budget candidates evaluated, excluding the original program.
    pub candidate_attempts: usize,
    /// Candidates rejected while composing or validating the sealed program.
    pub composition_rejections: usize,
    /// Candidates rejected because the typed S16 relation was missing,
    /// malformed, changed identity/K/width, or did not strictly shrink.
    pub relation_rejections: usize,
}

/// Result of reducing only the V28 S15 work outside its protected LR/SC
/// retry/readback units.
#[derive(Clone, Debug)]
pub struct FragmentS15LrscAuxiliaryReductionResult {
    /// The reduced composed program, or the original if no smaller certified
    /// auxiliary chain preserved the caller's failure predicate.
    pub program: ComposedFragmentProgram,
    /// Instance whose retained failure predicate selected the reduction.
    pub owner_instance_id: u64,
    /// Original independent prelude/consumer operation budget.
    pub original_auxiliary_budget: usize,
    /// Returned independent prelude/consumer operation budget.
    pub reduced_auxiliary_budget: usize,
    /// Protected retry/readback unit count, unchanged in every accepted scene.
    pub protected_retry_unit_count: usize,
    /// RandomBody sites in the owner's two auxiliary spans before reduction.
    pub original_linked_site_count: usize,
    /// RandomBody sites in the owner's two auxiliary spans after reduction.
    pub reduced_linked_site_count: usize,
    /// Lower auxiliary budgets composed, excluding the original program.
    pub candidate_attempts: usize,
    /// Candidates rejected by composition or sealed-program validation.
    pub composition_rejections: usize,
    /// Candidates rejected because S15's typed auxiliary relation changed or
    /// failed to shrink.
    pub relation_rejections: usize,
}

/// Result of reducing only one S15 instance's complete LR/SC/readback units.
#[derive(Clone, Debug)]
pub struct FragmentS15LrscRetryReductionResult {
    /// Reduced composed program, or the original if no smaller unit prefix
    /// preserved the caller's failure predicate.
    pub program: ComposedFragmentProgram,
    pub owner_instance_id: u64,
    pub original_retry_unit_count: usize,
    pub reduced_retry_unit_count: usize,
    pub candidate_attempts: usize,
    pub composition_rejections: usize,
    pub relation_rejections: usize,
}

/// Result of reducing S18's request-sized, request-supported ALU work while
/// retaining its typed leaf-PTE mapping/publication/translation/restore
/// lifecycle.
#[derive(Clone, Debug)]
pub struct FragmentS18LeafPteReductionResult {
    /// Reduced composed program, or the original if no smaller relation-safe
    /// request BODY budget preserved the failure predicate.
    pub program: ComposedFragmentProgram,
    /// S18 instance whose retained failure predicate selected this reduction.
    pub owner_instance_id: u64,
    /// Inclusive BODY operation range recorded in the returned request.
    pub body_length_range: InclusiveRange,
    /// Effective upper randomized operation budget in the returned request.
    pub reduced_budget: u64,
    /// Owner's S18 RandomBody producer/consumer sites before reduction.
    pub original_linked_site_count: usize,
    /// Owner's S18 RandomBody producer/consumer sites after reduction.
    pub reduced_linked_site_count: usize,
    /// Lower-budget candidate compositions evaluated, excluding the original.
    pub candidate_attempts: usize,
    /// Candidates rejected by the composer or sealed-program validator.
    pub composition_rejections: usize,
    /// Candidates rejected because typed S18 lifecycle evidence changed or
    /// the owner's optional RandomBody work did not strictly shrink.
    pub relation_rejections: usize,
}

/// Result of reducing S19's optional post-recovery RandomBody work while
/// preserving the expected-fault and parent-PTE restoration lifecycle.
#[derive(Clone, Debug)]
pub struct FragmentS19ExpectedFaultReductionResult {
    /// Reduced program, or the original if no lifecycle-safe candidate kept
    /// the caller's failure predicate.
    pub program: ComposedFragmentProgram,
    /// S19 instance that owns the retained failure predicate.
    pub owner_instance_id: u64,
    /// Inclusive BODY range recorded in the returned request.
    pub body_length_range: InclusiveRange,
    /// Effective upper randomized BODY budget in the returned request.
    pub reduced_budget: u64,
    /// S19 RandomBody sites in the original owner fragment.
    pub original_linked_site_count: usize,
    /// S19 RandomBody sites in the returned owner fragment.
    pub reduced_linked_site_count: usize,
    /// Lower-budget compositions evaluated, excluding the original.
    pub candidate_attempts: usize,
    /// Candidates rejected during compose or sealed-program validation.
    pub composition_rejections: usize,
    /// Candidates rejected because typed recovery lifecycle evidence changed
    /// or the owner's optional work did not strictly shrink.
    pub relation_rejections: usize,
}

/// Result of reducing S01's request-supported byte-lane producer, store,
/// readback and consumer work while preserving every lane and the joined-word
/// publication/readback contract.
#[derive(Clone, Debug)]
pub struct FragmentS01ByteLaneReductionResult {
    /// Reduced composed program, or the original when no smaller lane-safe
    /// byte-lane body preserved the failure predicate.
    pub program: ComposedFragmentProgram,
    /// S01 instance whose retained failure predicate selected the reduction.
    pub owner_instance_id: u64,
    /// Inclusive BODY range persisted in the returned request.
    pub body_length_range: InclusiveRange,
    /// Effective maximum BODY budget persisted in the returned request.
    pub reduced_budget: u64,
    /// Request-supported S01 producer, consumer and post-JOIN ALU sites in
    /// the original owner fragment.
    pub original_linked_site_count: usize,
    /// Corresponding request-supported S01 sites in the returned fragment.
    pub reduced_linked_site_count: usize,
    /// Byte-lane store/load iteration count per hart before reduction.
    pub original_lane_iteration_count: usize,
    /// Byte-lane store/load iteration count per hart after reduction.
    pub reduced_lane_iteration_count: usize,
    /// Lower-budget candidates evaluated, excluding the original.
    pub candidate_attempts: usize,
    /// Candidates rejected by composition or sealed-program validation.
    pub composition_rejections: usize,
    /// Candidates rejected because the typed lane/JOIN/consumer relation was
    /// missing, changed or did not strictly shrink.
    pub relation_rejections: usize,
}

/// Result of reducing complete optional S02 store-merge iterations while
/// retaining the per-byte youngest-store map and merged-load consumer chain.
#[derive(Clone, Debug)]
pub struct FragmentS02StoreMergeReductionResult {
    /// Reduced program, or the original when no complete suffix iteration
    /// preserved the failure predicate.
    pub program: ComposedFragmentProgram,
    /// S02 instance whose retained failure predicate selected the reduction.
    pub owner_instance_id: u64,
    /// Inclusive BODY range persisted in the returned request.
    pub body_length_range: InclusiveRange,
    /// Retained owner-local iteration count; the request-wide BODY ceiling
    /// remains unchanged for this S02 reduction.
    pub reduced_budget: u64,
    /// Request-supported RandomBody sites in the original owner instance.
    pub original_random_body_site_count: usize,
    /// Request-supported RandomBody sites in the returned owner instance.
    pub reduced_random_body_site_count: usize,
    /// Complete merge iterations per hart before reduction.
    pub original_iteration_count: usize,
    /// Complete merge iterations per hart after reduction.
    pub reduced_iteration_count: usize,
    /// Owner-local iteration-prefix candidate compositions evaluated,
    /// excluding the original.
    pub candidate_attempts: usize,
    /// Candidates rejected during composition or sealed-program validation.
    pub composition_rejections: usize,
    /// Candidates rejected because the exact S02 relation was changed or did
    /// not strictly shrink.
    pub relation_rejections: usize,
}

/// Result of removing only complete paired tail pressure iterations from one
/// randomized S06 false-sharing instance.
#[derive(Clone, Debug)]
pub struct FragmentS06FalseSharingReductionResult {
    pub program: ComposedFragmentProgram,
    pub owner_instance_id: u64,
    pub original_iteration_count: usize,
    pub reduced_iteration_count: usize,
    pub original_random_body_site_count: usize,
    pub reduced_random_body_site_count: usize,
    pub candidate_attempts: usize,
    pub composition_rejections: usize,
    pub relation_rejections: usize,
}

/// Result of removing only complete optional RandomBody tail access units
/// from one focused B1 AddressLate private-memory instance.
#[derive(Clone, Debug)]
pub struct FragmentB1AddressLateReductionResult {
    pub program: ComposedFragmentProgram,
    pub owner_instance_id: u64,
    pub original_access_unit_count: usize,
    pub reduced_access_unit_count: usize,
    pub original_random_body_site_count: usize,
    pub reduced_random_body_site_count: usize,
    pub candidate_attempts: usize,
    pub composition_rejections: usize,
    pub relation_rejections: usize,
}

/// Result of removing complete paired tail iterations from one S07
/// known-image mirror instance.
#[derive(Clone, Debug)]
pub struct FragmentS07KnownImageReductionResult {
    pub program: ComposedFragmentProgram,
    pub owner_instance_id: u64,
    pub original_iteration_count: usize,
    pub reduced_iteration_count: usize,
    pub original_random_body_site_count: usize,
    pub reduced_random_body_site_count: usize,
    pub candidate_attempts: usize,
    pub composition_rejections: usize,
    pub relation_rejections: usize,
}

/// Result of reducing only the S21 FP arithmetic target prefix while keeping
/// a terminal target -> conversion -> ordinary GPR consumer on both harts.
#[derive(Clone, Debug)]
pub struct FragmentS21FpRoundingReductionResult {
    /// Reduced composed program, or the original if no smaller certified
    /// target prefix preserved the failure predicate.
    pub program: ComposedFragmentProgram,
    /// S21 instance whose owner-local target budget was reduced.
    pub owner_instance_id: u64,
    /// Original and retained number of FP target operations.
    pub original_target_count: usize,
    pub reduced_target_count: usize,
    /// V29 target/conversion/consumer sites retained across both harts.
    pub original_terminal_relation_sites: usize,
    pub reduced_terminal_relation_sites: usize,
    /// Lower per-instance target counts evaluated, excluding the original.
    pub candidate_attempts: usize,
    /// Candidates rejected by composition or sealed-program validation.
    pub composition_rejections: usize,
    /// Candidates rejected because typed S21 evidence or fixed state changed.
    pub relation_rejections: usize,
}

/// Result of reducing only B3's recursive ordinary-GPR consumer tail while
/// retaining its INIT-established shared image and complete stable-update
/// event sequence. The legacy type name is retained for API compatibility.
#[derive(Clone, Debug)]
pub struct FragmentB3RuntimeInitInvariantReductionResult {
    /// Reduced program, or the original if no shorter certified consumer
    /// prefix preserved the caller's failure predicate.
    pub program: ComposedFragmentProgram,
    /// B3 instance whose consumer chain was considered.
    pub owner_instance_id: u64,
    /// Original and returned recursive consumer lengths.
    pub original_consumer_budget: usize,
    pub reduced_consumer_budget: usize,
    /// All target/consumer dataflow sites across both harts before and after.
    pub original_linked_site_count: usize,
    pub reduced_linked_site_count: usize,
    /// Lower consumer budgets composed, excluding the original program.
    pub candidate_attempts: usize,
    /// Candidates rejected during composition or sealed-program validation.
    pub composition_rejections: usize,
    /// Candidates rejected because B3 evidence or a protected effect changed.
    pub relation_rejections: usize,
}

/// General name for the same owner-local B3 result-consumer reducer. The
/// runtime-init name remains available for persisted callers and older APIs.
pub type FragmentB3StableUpdateConsumerReductionResult =
    FragmentB3RuntimeInitInvariantReductionResult;

/// Result of reducing only S22's post-restore ordinary-GPR consumer tail.
#[derive(Clone, Debug)]
pub struct FragmentS22VectorFrozenConsumerReductionResult {
    /// Reduced program, or the original if no smaller certified tail retained
    /// the caller's failure predicate.
    pub program: ComposedFragmentProgram,
    /// S22 vector-frozen instance whose local tail was shortened.
    pub owner_instance_id: u64,
    /// Original and returned per-hart GPR consumer counts.
    pub original_consumer_budget: usize,
    pub reduced_consumer_budget: usize,
    /// Dataflow sites in the paired tails before and after reduction.
    pub original_linked_site_count: usize,
    pub reduced_linked_site_count: usize,
    /// Lower tail budgets composed, excluding the original program.
    pub candidate_attempts: usize,
    /// Candidates rejected during composition or sealed-program validation.
    pub composition_rejections: usize,
    /// Candidates rejected because protected S22 evidence changed.
    pub relation_rejections: usize,
}

/// Result of removing only complete paired suffix iterations from one S05
/// split-access or cross-page-access owner.
#[derive(Clone, Debug)]
pub struct FragmentS05AccessReductionResult {
    pub program: ComposedFragmentProgram,
    pub owner_instance_id: u64,
    pub variant: S05AccessReductionVariant,
    pub original_iteration_count: usize,
    pub reduced_iteration_count: usize,
    pub original_random_body_site_count: usize,
    pub reduced_random_body_site_count: usize,
    pub candidate_attempts: usize,
    pub composition_rejections: usize,
    pub relation_rejections: usize,
}

/// Result of removing only complete paired S04 static-alias tail iterations.
#[derive(Clone, Debug)]
pub struct FragmentS04StaticAliasReductionResult {
    pub program: ComposedFragmentProgram,
    pub owner_instance_id: u64,
    pub original_iteration_count: usize,
    pub reduced_iteration_count: usize,
    pub original_random_body_site_count: usize,
    pub reduced_random_body_site_count: usize,
    pub candidate_attempts: usize,
    pub composition_rejections: usize,
    pub relation_rejections: usize,
}

/// Result of reducing S03's randomized forwarding-guard BODY while retaining
/// the fixed guard-read dependency and every same-address write-area
/// store/readback/consumer relation.
#[derive(Clone, Debug)]
pub struct FragmentS03ForwardingGuardReductionResult {
    /// Reduced composed program, or the original if no exact-prefix candidate
    /// preserved the failure predicate.
    pub program: ComposedFragmentProgram,
    /// S03 instance whose retained failure predicate selected the reduction.
    pub owner_instance_id: u64,
    /// Inclusive BODY range persisted in the returned request.
    pub body_length_range: InclusiveRange,
    /// Effective upper BODY budget persisted in the returned request.
    pub reduced_budget: u64,
    /// Request-supported RandomBody sites in the original owner instance.
    pub original_linked_site_count: usize,
    /// Request-supported RandomBody sites in the returned owner instance.
    pub reduced_linked_site_count: usize,
    /// Original forwarding-guard iterations per hart.
    pub original_iteration_count: usize,
    /// Returned forwarding-guard iterations per hart.
    pub reduced_iteration_count: usize,
    /// Lower-budget candidates evaluated, excluding the original.
    pub candidate_attempts: usize,
    /// Candidates rejected during composition or sealed-program validation.
    pub composition_rejections: usize,
    /// Candidates rejected for missing evidence, broken guard/writeback
    /// chains, changed prefixes, or a non-shrinking owner.
    pub relation_rejections: usize,
}

/// Result of reducing S20's randomized cache-block update/readback work while
/// preserving the complete initialized and post-CMO byte-image relation.
#[derive(Clone, Debug)]
pub struct FragmentS20CmoRelationReductionResult {
    /// Reduced program, or the original if no lifecycle-safe candidate kept
    /// the caller's failure predicate.
    pub program: ComposedFragmentProgram,
    /// S20 instance that owns the retained failure predicate.
    pub owner_instance_id: u64,
    /// Inclusive BODY range recorded in the returned request.
    pub body_length_range: InclusiveRange,
    /// Effective upper randomized BODY budget in the returned request.
    pub reduced_budget: u64,
    /// Original and retained BODY iteration counts for the owner instance.
    pub original_owner_body_length: usize,
    pub reduced_owner_body_length: usize,
    /// Owner's update/payload/readback/consumer chains before reduction.
    pub original_linked_site_count: usize,
    /// Owner's linked update chains in the returned program.
    pub reduced_linked_site_count: usize,
    /// Lower-budget compositions evaluated, excluding the original.
    pub candidate_attempts: usize,
    /// Candidates rejected during compose or sealed-program validation.
    pub composition_rejections: usize,
    /// Candidates rejected because typed S20 image/CMO relations changed or
    /// the owner's randomized update/readback work did not strictly shrink.
    pub relation_rejections: usize,
}

/// Result of reducing the randomized bidirectional B4 request/response
/// producer, publication, peer-consumer and round-trip chain.
#[derive(Clone, Debug)]
pub struct FragmentB4RoundtripRelationReductionResult {
    /// The reduced program, or the original when no smaller certified B4
    /// relation preserved the caller's failure predicate.
    pub program: ComposedFragmentProgram,
    /// Number of B4 bidirectional-snapshot instances whose relation survived.
    pub relation_count: usize,
    /// Producer/consumer chain instructions across the original relations.
    pub original_linked_site_count: usize,
    /// Producer/consumer chain instructions in the returned program.
    pub reduced_linked_site_count: usize,
    /// Effective randomized BODY operation budget in the returned program.
    pub reduced_budget: u64,
    /// Lower-budget candidate compositions evaluated, excluding the original.
    pub candidate_attempts: usize,
    /// Candidate budgets rejected while composing or validating sealed scenes.
    pub composition_rejections: usize,
    /// Candidates rejected because the paired B4 relation changed or did not
    /// strictly shrink its linked producer/consumer instruction count.
    pub relation_rejections: usize,
}

impl FragmentS13Ppo12ReductionResult {
    /// Stable identifier for this typed multi-hart reduction scope.
    pub const REDUCTION_SCOPE: &'static str = "sealed-s13-ppo12-relation-budget-recomposition";

    /// The reducer rebuilds the sealed request and never deletes raw sites.
    pub const INSTRUCTION_GRANULAR: bool = false;
}

impl FragmentS01ByteLaneReductionResult {
    /// Stable identifier for this relation-preserving request-budget scope.
    pub const REDUCTION_SCOPE: &'static str = "sealed-s01-byte-lane-relation-budget-recomposition";

    /// This reducer recomposes the request and never deletes raw sites.
    pub const INSTRUCTION_GRANULAR: bool = false;
}

impl FragmentS03ForwardingGuardReductionResult {
    /// Stable identifier for the S03 guard and writeback relation scope.
    pub const REDUCTION_SCOPE: &'static str = "sealed-s03-forwarding-guard-relation-budget-recomposition";

    /// This reducer recomposes complete BODY budgets and never deletes raw sites.
    pub const INSTRUCTION_GRANULAR: bool = false;
}

#[derive(Clone, Debug, Deserialize)]
struct S01SceneEvidence {
    scene_ir_schema_version: u32,
    #[serde(default)]
    emitter_spans: Vec<S01EmitterSpanEvidence>,
    #[serde(default)]
    dataflow_sites: Vec<S01DataflowSiteEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct S01EmitterSpanEvidence {
    slot_id: String,
    hart_id: u32,
    first_ordinal: usize,
    end_ordinal: usize,
    random_body_instruction_count: usize,
}

#[derive(Clone, Debug, Deserialize)]
struct S01InstructionRefEvidence {
    hart_id: u32,
    ordinal: usize,
}

#[derive(Clone, Debug, Deserialize)]
struct S01DataflowSiteEvidence {
    hart_id: u32,
    ordinal: usize,
    mnemonic: String,
    roles: Vec<String>,
    #[serde(default)]
    related_sites: Vec<S01InstructionRefEvidence>,
    #[serde(default)]
    stage_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct S02SceneEvidence {
    scene_ir_schema_version: u32,
    #[serde(default)]
    emitter_spans: Vec<S02EmitterSpanEvidence>,
    #[serde(default)]
    dataflow_sites: Vec<S01DataflowSiteEvidence>,
    #[serde(default)]
    executable_slot_plans: Vec<serde_json::Value>,
}

#[derive(Clone, Debug, Deserialize)]
struct S02EmitterSpanEvidence {
    slot_id: String,
    hart_id: u32,
    first_ordinal: usize,
    end_ordinal: usize,
    random_body_instruction_count: usize,
}

#[derive(Clone, Debug, Deserialize)]
struct S06SceneEvidence {
    scene_ir_schema_version: u32,
    #[serde(default)]
    emitter_spans: Vec<S01EmitterSpanEvidence>,
    #[serde(default)]
    dataflow_sites: Vec<S01DataflowSiteEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct B1AddressLateSceneEvidence {
    scene_ir_schema_version: u32,
    #[serde(default)]
    emitter_spans: Vec<B1AddressLateSpanEvidence>,
    #[serde(default)]
    memory_dataflow_relation: Option<B1AddressLateRelationEvidence>,
    #[serde(default)]
    dataflow_sites: Vec<S01DataflowSiteEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct B1AddressLateSpanEvidence {
    slot_id: String,
    hart_id: u32,
    first_ordinal: usize,
    end_ordinal: usize,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct B1AddressLateRelationEvidence {
    goal: DataflowRelationGoal,
    target_mnemonic: String,
    hart_relations: Vec<B1AddressLateHartRelationEvidence>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct B1AddressLateHartRelationEvidence {
    hart_id: u32,
    target_ordinal: usize,
    producer_ordinals: Vec<usize>,
    address_register: u8,
    address_index_register: Option<u8>,
    target_byte_offset: u64,
    target_width_bytes: u8,
    store_data_register: Option<u8>,
    readback_ordinal: Option<usize>,
    readback_destination_register: Option<u8>,
    consumer_ordinal: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
struct S07KnownImageSceneEvidence {
    scene_ir_schema_version: u32,
    #[serde(default)]
    emitter_spans: Vec<S07KnownImageSpanEvidence>,
    #[serde(default)]
    dataflow_sites: Vec<S01DataflowSiteEvidence>,
}

#[derive(Debug, Clone, Deserialize)]
struct S07KnownImageSpanEvidence {
    slot_id: String,
    hart_id: u32,
    first_ordinal: usize,
    end_ordinal: usize,
}

#[derive(Clone, Debug, Deserialize)]
struct S05AccessSceneEvidence {
    scene_ir_schema_version: u32,
    #[serde(default)]
    emitter_spans: Vec<S01EmitterSpanEvidence>,
    #[serde(default)]
    executable_slot_plans: Vec<serde_json::Value>,
    #[serde(default)]
    dataflow_sites: Vec<S01DataflowSiteEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct S05PrivateMemoryPlanEvidence {
    #[serde(default)]
    split_access_iterations: Vec<S05SplitAccessIterationEvidence>,
    #[serde(default)]
    cross_page_access_iterations: Vec<S05CrossPageAccessIterationEvidence>,
}

const S04_STATIC_ALIAS_ITERATION_SPAN_PREFIX: &str = "scene.static-va-alias.iteration";

#[derive(Clone, Debug, Deserialize)]
struct S04SceneEvidence {
    scene_ir_schema_version: u32,
    #[serde(default)]
    emitter_spans: Vec<S04EmitterSpanEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct S04EmitterSpanEvidence {
    slot_id: String,
    hart_id: u32,
    first_ordinal: usize,
    end_ordinal: usize,
}

#[derive(Clone, Debug)]
struct S04HartStreamEvidence {
    instructions: Vec<String>,
    roles: Vec<FragmentInstructionRole>,
    seal: FragmentHartSealRecord,
    random_body_ordinals: Vec<usize>,
    iteration_spans: Vec<(usize, usize)>,
}

#[derive(Clone, Debug)]
struct S04StaticAliasEvidence {
    body_length: usize,
    streams: [S04HartStreamEvidence; 2],
    random_body_site_count: usize,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S05SplitAccessIterationEvidence {
    hart_id: u32,
    iteration: usize,
    first_ordinal: usize,
    end_ordinal: usize,
    wide_store_ordinal: usize,
    wide_store_version_id: String,
    store_data_register: u8,
    store_data_producer_ordinal: usize,
    misaligned_load_ordinal: usize,
    misaligned_load_byte_offset: u64,
    misaligned_load_width_bytes: u8,
    misaligned_load_destination_register: u8,
    load_consumer_ordinal: usize,
    load_consumer_mnemonic: String,
    consumer_destination_register: u8,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S05CrossPageAccessIterationEvidence {
    hart_id: u32,
    iteration: usize,
    first_ordinal: usize,
    end_ordinal: usize,
    payload_producer_ordinal: usize,
    payload_writer_ordinal: usize,
    payload_register: u8,
    wide_store_ordinal: usize,
    wide_store_version_id: String,
    wide_readback_ordinal: usize,
    readback_store_version: u64,
    readback_source_byte_count: u8,
    readback_destination_register: u8,
    consumer_ordinal: usize,
    consumer_mnemonic: String,
    consumer_destination_register: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum S05AccessIterationEvidence {
    Split(S05SplitAccessIterationEvidence),
    CrossPage(S05CrossPageAccessIterationEvidence),
}

#[derive(Clone, Debug)]
struct S05AccessLifecycleEvidence {
    body_length: usize,
    variant: S05AccessReductionVariant,
    units_by_hart: Vec<Vec<(usize, usize)>>,
    iterations_by_hart: Vec<Vec<S05AccessIterationEvidence>>,
    instruction_manifest: Vec<Vec<String>>,
    instruction_roles: Vec<Vec<FragmentInstructionRole>>,
    seals: Vec<FragmentHartSealRecord>,
    accesses: Vec<FragmentAccessRecord>,
    polls: Vec<FragmentPollRecord>,
    dataflow_sites: Vec<S01DataflowSiteEvidence>,
}

#[derive(Debug, Clone)]
struct S07KnownImageLifecycleEvidence {
    body_length: usize,
    units_by_hart: Vec<Vec<(usize, usize)>>,
    random_flow_by_hart: Vec<(usize, usize)>,
    instruction_manifest: Vec<Vec<String>>,
    instruction_roles: Vec<Vec<FragmentInstructionRole>>,
    seals: Vec<FragmentHartSealRecord>,
    accesses: Vec<FragmentAccessRecord>,
    polls: Vec<FragmentPollRecord>,
    dataflow_sites: Vec<S01DataflowSiteEvidence>,
}

#[derive(Clone, Debug)]
struct B1AddressLateUnitEvidence {
    span: (usize, usize),
}

#[derive(Clone, Debug)]
struct B1AddressLateLifecycleEvidence {
    body_length: usize,
    units_by_hart: Vec<Vec<B1AddressLateUnitEvidence>>,
    instruction_manifest: Vec<Vec<String>>,
    instruction_roles: Vec<Vec<FragmentInstructionRole>>,
    seals: Vec<FragmentHartSealRecord>,
    relation: B1AddressLateRelationEvidence,
    dataflow_sites: Vec<S01DataflowSiteEvidence>,
    accesses: Vec<FragmentAccessRecord>,
    dynamic_accesses: Vec<FragmentDynamicAccessRecord>,
    polls: Vec<FragmentPollRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct S06AccessShape {
    relative_ordinal: usize,
    local_order: u32,
    byte_offset: u64,
    width_bytes: u8,
    write: bool,
    poll: bool,
    invariant: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct S06PressureIteration {
    span: (usize, usize),
    instruction_text: Vec<String>,
    roles: Vec<FragmentInstructionRole>,
    accesses: Vec<S06AccessShape>,
}

#[derive(Clone, Debug)]
struct S06LifecycleEvidence {
    body_length: usize,
    owner_iterations: [Vec<S06PressureIteration>; 2],
    consumer_spans: [Vec<(usize, usize)>; 2],
    instruction_manifest: [Vec<String>; 2],
    instruction_roles: [Vec<FragmentInstructionRole>; 2],
    seals: [riscv_instruction_types::FragmentHartSealRecord; 2],
    dataflow_sites: [Vec<S01DataflowSiteEvidence>; 2],
    accesses: [Vec<riscv_instruction_types::FragmentAccessRecord>; 2],
    polls: [Vec<riscv_instruction_types::FragmentPollRecord>; 2],
    owner_words: [(u64, u8); 2],
    peer_load_ordinals: [usize; 2],
    random_body_instruction_count: usize,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S02StoreMergeIterationEvidence {
    hart_id: u32,
    iteration: usize,
    dynamic_address_register: Option<u8>,
    #[serde(default)]
    dynamic_address_mask_ordinal: Option<usize>,
    #[serde(default)]
    dynamic_address_shift_ordinal: Option<usize>,
    #[serde(default)]
    dynamic_address_writer_ordinal: Option<usize>,
    #[serde(default)]
    dynamic_address_index_producer_ordinal: Option<usize>,
    store_ordinals: Vec<usize>,
    store_version_ids: Vec<String>,
    store_data_registers: Vec<u8>,
    store_data_producer_ordinals: Vec<Vec<usize>>,
    load_ordinal: usize,
    load_width_bytes: u8,
    load_destination_register: u8,
    read_byte_sources: Vec<S02ByteSourceEvidence>,
    load_consumer_ordinal: usize,
    load_consumer_mnemonic: String,
    load_consumer_destination_register: u8,
    accumulator_writer_ordinal: usize,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S02ByteSourceEvidence {
    load_byte_index: u8,
    store_ordinal: usize,
    store_version_id: String,
    store_byte_index: u8,
}

#[derive(Clone, Debug)]
struct S02LifecycleEvidence {
    iterations_by_hart: [Vec<S02StoreMergeIterationEvidence>; 2],
    random_body_instruction_count: usize,
    instruction_manifest: [Vec<String>; 2],
    instruction_roles: [Vec<FragmentInstructionRole>; 2],
    seals: [riscv_instruction_types::FragmentHartSealRecord; 2],
    accesses: [Vec<S02AccessFootprintEvidence>; 2],
    init_accesses: [Vec<S02AccessFootprintEvidence>; 2],
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum S02AccessFootprintEvidence {
    Static {
        ordinal: usize,
        local_order: u32,
        object_id: String,
        byte_offset: u64,
        width_bytes: u8,
        write: bool,
        poll: bool,
        invariant: bool,
    },
    Dynamic {
        ordinal: usize,
        local_order: u32,
        object_id: String,
        base_register: u8,
        displacement: i64,
        width_bytes: u8,
        write: bool,
        poll: bool,
        invariant: bool,
        address_minimum_offset: u64,
        address_maximum_offset: u64,
        address_step_bytes: u64,
        ownership_start: u64,
        ownership_end: u64,
    },
}

#[derive(Clone, Debug)]
struct S01LifecycleEvidence {
    lane_iteration_count: usize,
    lanes_per_hart: usize,
    random_body_site_count: usize,
}

#[derive(Clone, Debug, Deserialize)]
struct S03SceneEvidence {
    scene_ir_schema_version: u32,
    #[serde(default)]
    executable_slot_plans: Vec<serde_json::Value>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S03IterationEvidence {
    hart_id: u32,
    iteration: usize,
    write_store_ordinal: usize,
    write_store_version_id: String,
    write_store_data_register: u8,
    write_store_data_producer_ordinal: usize,
    writeback_load_ordinal: Option<usize>,
    writeback_load_source_store_version_id: Option<String>,
    writeback_load_source_byte_count: Option<u8>,
    writeback_load_destination_register: Option<u8>,
    writeback_load_consumer_ordinal: Option<usize>,
    writeback_load_consumer_mnemonic: Option<String>,
    writeback_load_accumulator_writer_ordinal: Option<usize>,
    guard_load_ordinal: usize,
    guard_load_byte_offset: u64,
    guard_load_width_bytes: u8,
    guard_load_destination_register: u8,
    accumulator_register: u8,
    accumulator_input_writer_ordinal: Option<usize>,
    guard_load_consumer_ordinal: usize,
    guard_load_consumer_mnemonic: String,
    consumer_requires_both_inputs: bool,
}

#[derive(Clone, Debug)]
struct S03LifecycleEvidence {
    iteration_count: usize,
    random_body_instructions: Vec<Vec<String>>,
    init_instructions: Vec<Vec<String>>,
    iterations_by_hart: Vec<Vec<S03IterationEvidence>>,
}

impl FragmentS16CasRelationReductionResult {
    /// Stable identifier for this typed guaranteed-CAS relation reduction.
    pub const REDUCTION_SCOPE: &'static str = "sealed-s16-guaranteed-cas-relation-budget-recomposition";

    /// The reducer recomposes the sealed request and never deletes raw sites.
    pub const INSTRUCTION_GRANULAR: bool = false;
}

impl FragmentS15LrscAuxiliaryReductionResult {
    /// Stable identifier for this V28 S15-only reduction scope.
    pub const REDUCTION_SCOPE: &'static str =
        "sealed-s15-lrsc-auxiliary-body-budget-recomposition";

    /// The reducer recomposes the sealed request and never deletes raw sites.
    pub const INSTRUCTION_GRANULAR: bool = false;
}

impl FragmentS18LeafPteReductionResult {
    /// Stable identifier for this typed S18 lifecycle reduction scope.
    pub const REDUCTION_SCOPE: &'static str =
        "sealed-s18-leaf-pte-translation-lifecycle-budget-recomposition";

    /// The reducer recomposes the sealed request and never deletes raw sites.
    pub const INSTRUCTION_GRANULAR: bool = false;
}

impl FragmentB4RoundtripRelationReductionResult {
    /// Stable identifier for this typed bidirectional B4 reduction scope.
    pub const REDUCTION_SCOPE: &'static str =
        "sealed-b4-bidirectional-roundtrip-relation-budget-recomposition";

    /// The reducer recomposes the sealed request and never deletes raw sites.
    pub const INSTRUCTION_GRANULAR: bool = false;
}

impl FragmentAluChainReductionResult {
    /// Stable identifier for this request-wide, relation-preserving reducer.
    pub const REDUCTION_SCOPE: &'static str = "focused-alu-chain-budget-recomposition";

    /// Whether this reducer deletes individual emitted instructions.
    pub const INSTRUCTION_GRANULAR: bool = false;
}

impl FragmentBodyBudgetReductionResult {
    /// Stable identifier for the granularity this reducer actually provides.
    ///
    /// This is request-wide budget recomposition, not instruction-level or
    /// per-instance producer/consumer deletion. Exposing the scope on the
    /// result lets callers preserve the limitation in reduction reports.
    pub const REDUCTION_SCOPE: &'static str = "request-wide-body-budget-recomposition";

    /// Whether this reducer removes individual emitted instructions.
    pub const INSTRUCTION_GRANULAR: bool = false;
}

/// Errors produced while validating candidates or evaluating the caller's
/// failure predicate.
#[derive(Debug)]
pub enum FragmentReductionError<E> {
    /// The input or one of the reduced candidates failed sealed-program validation.
    Validation(FragmentValidationError),
    /// Evaluating the predicate failed. The original error is preserved.
    Predicate(E),
    /// The predicate did not identify the original program as a failure.
    OriginalDoesNotMatch,
}

/// Recompose the same request at progressively larger candidate budgets,
/// starting with the smallest legal budget, and retain the first candidate
/// that continues to match a caller-defined failure predicate.
///
/// Only `body_length_range` is changed. The request seed, ISA, shape weights,
/// target focus, layout/resources, profile, and requested fragment count are
/// preserved verbatim. Each candidate is rebuilt through
/// [`compose_fragment_program`], which validates its sealed instances before
/// the predicate sees it. This is request-wide budget reduction: all selected
/// instances are recomposed, which can change randomized producer/consumer
/// contents, but it does not remove one chosen producer, consumer, or other
/// emitted instruction while keeping the rest of that instance fixed. It also
/// does not shrink fixed scenario protocol instructions or remove complete
/// fragment instances. The result reports this scope through
/// [`FragmentBodyBudgetReductionResult::REDUCTION_SCOPE`] and explicitly sets
/// [`FragmentBodyBudgetReductionResult::INSTRUCTION_GRANULAR`] to `false`.
///
/// Randomization-off and already-zero requests have an effective budget of
/// zero, so they are validated and evaluated once but are not recomposed.
/// Exact opcode focuses require a positive slot budget; those candidates start
/// at one rather than zero, preserving the focused target contract.
pub fn reduce_fragment_body_budget_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentBodyBudgetReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2 {
        return Err(FragmentReductionError::Validation(failure(
            "a sealed fragment program must carry two hart streams",
        )));
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let original_range = request.body_length_range;
    let randomization_active =
        request.randomization == FragmentRandomization::On && original_range.max > 0;
    let effective_original_budget = if randomization_active {
        original_range.max
    } else {
        0
    };
    if !randomization_active || max_candidate_attempts == 0 {
        return Ok(FragmentBodyBudgetReductionResult {
            program: program.clone(),
            body_length_range: original_range,
            reduced_budget: effective_original_budget,
            candidate_attempts: 0,
            composition_rejections: 0,
        });
    }

    let focused_opcode = request.focus_alu_opcode.is_some()
        || request.focus_amo_opcode.is_some()
        || request.focus_memory_opcode.is_some()
        || request.focus_fp_opcode.is_some()
        || request.focus_vector_opcode.is_some();
    let minimum_budget = if focused_opcode { 1 } else { 0 };
    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;

    // The composer is deterministic for a fixed request seed. Trying budgets
    // from the floor upward avoids assuming that failure preservation is
    // monotonic in budget and returns the smallest candidate actually found.
    for budget in minimum_budget..original_range.max {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.body_length_range =
            InclusiveRange::new(original_range.min.min(budget), budget);
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                // A lower budget can change whether a focused/full shape fits
                // the original instruction and resource envelope. Treat that
                // budget as unavailable and continue to the next one.
                composition_rejections += 1;
                continue;
            }
        };
        if failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            return Ok(FragmentBodyBudgetReductionResult {
                program: candidate,
                body_length_range: candidate_request.body_length_range,
                reduced_budget: budget,
                candidate_attempts,
                composition_rejections,
            });
        }
    }

    Ok(FragmentBodyBudgetReductionResult {
        program: program.clone(),
        body_length_range: original_range,
        reduced_budget: effective_original_budget,
        candidate_attempts,
        composition_rejections,
    })
}

/// Recompose one ordinary B0, bidirectional B4, warm-handoff S08, or S11
/// control-dependency fragment with a shorter owner-local RandomBody budget.
/// The request-wide BODY range,
/// every peer instance, and the owner's non-RandomBody stream stay fixed.
/// Candidates are rebuilt and validated through the normal composer; this
/// does not edit sealed assembly text in place.
pub fn reduce_owner_random_body_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    shape: OwnerRandomBodyReductionShape,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentOwnerRandomBodyReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    let rng_supported = match shape {
        OwnerRandomBodyReductionShape::RegisterChain => {
            request.rng_scheme.uses_isolated_v3_behavior()
        }
        OwnerRandomBodyReductionShape::B4Roundtrip
        | OwnerRandomBodyReductionShape::S08WarmHandoff => {
            request.rng_scheme.uses_isolated_v35_behavior()
        }
        OwnerRandomBodyReductionShape::S11ControlDependency => {
            request.rng_scheme.uses_isolated_v21_or_later_behavior()
        }
        OwnerRandomBodyReductionShape::S12Ppo13 => {
            request.rng_scheme.uses_isolated_v34_behavior()
        }
        OwnerRandomBodyReductionShape::S14ControlAmo => {
            request.rng_scheme.uses_isolated_v25_behavior()
        }
        OwnerRandomBodyReductionShape::S17CodePublish => {
            request.rng_scheme.uses_isolated_v22_or_later_behavior()
                && request.capabilities.code_patch
        }
        OwnerRandomBodyReductionShape::S18LeafPte => {
            request.rng_scheme.uses_isolated_v20_or_later_behavior()
                && request.capabilities.translation
        }
    };
    if program.harts.len() != 2
        || request.randomization != FragmentRandomization::On
        || !rng_supported
        || request.body_length_range.max == 0
        || request.owner_random_body_reduction.is_some()
        || request.s06_false_sharing_reduction.is_some()
        || request.b1_address_late_reduction.is_some()
        || request.s07_known_image_reduction.is_some()
        || request.s02_store_merge_reduction.is_some()
        || request.s05_access_reduction.is_some()
        || request.s04_static_alias_reduction.is_some()
        || request.s21_fp_rounding_reduction.is_some()
        || request.b3_runtime_init_invariant_reduction.is_some()
        || request.s22_vector_frozen_consumer_reduction.is_some()
        || request.s15_lrsc_retry_reduction.is_some()
        || request.focus_alu_opcode.is_some()
        || request.focus_amo_opcode.is_some()
        || request.focus_memory_opcode.is_some()
        || request.focus_fp_opcode.is_some()
        || request.focus_vector_opcode.is_some()
        || request.focus_branch_opcode.is_some()
        || request.focus_variant.is_some()
        || request.focus_dataflow_relation.is_some()
    {
        return Err(FragmentReductionError::Validation(failure(
            "owner-local BODY reduction requires an unfocused, unreduced two-hart request admitted by the selected shape's isolated RNG gate",
        )));
    }
    let (expected_kind, expected_variant) = shape.binding();
    let Some(owner) = program
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
    else {
        return Err(FragmentReductionError::Validation(failure(
            "owner-local BODY reducer cannot find the designated instance",
        )));
    };
    let original_body_length = owner.body_length;
    if owner.kind != expected_kind
        || owner.variant != expected_variant
        || original_body_length <= 1
        || original_body_length as u64 > request.body_length_range.max
    {
        return Err(FragmentReductionError::Validation(failure(
            "owner-local BODY reducer requires the designated supported shape with at least two randomized operations",
        )));
    }
    let original_random_body_site_count = owner
        .instruction_roles
        .iter()
        .map(|roles| {
            roles
                .iter()
                .filter(|role| **role == FragmentInstructionRole::RandomBody)
                .count()
        })
        .sum();
    if original_random_body_site_count == 0 {
        return Err(FragmentReductionError::Validation(failure(
            "designated owner has no sealed RandomBody sites",
        )));
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    if max_candidate_attempts == 0 {
        return Ok(FragmentOwnerRandomBodyReductionResult {
            program: program.clone(),
            owner_instance_id,
            shape,
            original_body_length,
            reduced_body_length: original_body_length,
            original_random_body_site_count,
            reduced_random_body_site_count: original_random_body_site_count,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }

    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    // S18's randomized page-data producer is a four-operation prefix. The
    // lower budgets cannot retain its full producer chain, so do not spend
    // the bounded candidate-attempt allowance on budgets the relation checker
    // is guaranteed to reject.
    let minimum_body_length = match shape {
        OwnerRandomBodyReductionShape::S18LeafPte => 4,
        _ => 1,
    };
    for body_length in minimum_body_length..original_body_length {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.owner_random_body_reduction = Some(OwnerRandomBodyReductionOverride {
            owner_instance_id,
            shape,
            original_body_length,
            body_length,
        });
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let candidate_request_record: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(request) => request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if candidate_request_record != candidate_request
            || !owner_random_body_candidate_preserves(program, &candidate, owner_instance_id)
                .unwrap_or(false)
        {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        let reduced_owner = candidate
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == owner_instance_id)
            .expect("the owner-local preservation gate retained its owner");
        let reduced_random_body_site_count = reduced_owner
            .instruction_roles
            .iter()
            .map(|roles| {
                roles
                    .iter()
                    .filter(|role| **role == FragmentInstructionRole::RandomBody)
                    .count()
            })
            .sum();
        return Ok(FragmentOwnerRandomBodyReductionResult {
            program: candidate,
            owner_instance_id,
            shape,
            original_body_length,
            reduced_body_length: body_length,
            original_random_body_site_count,
            reduced_random_body_site_count,
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }

    Ok(FragmentOwnerRandomBodyReductionResult {
        program: program.clone(),
        owner_instance_id,
        shape,
        original_body_length,
        reduced_body_length: original_body_length,
        original_random_body_site_count,
        reduced_random_body_site_count: original_random_body_site_count,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

/// Recompose one B2 shared-table-read candidate with a shorter owner-local
/// complete read/consumer prefix. The request-wide range is untouched: only
/// the selected descriptor's body budget changes, and ordinary composition
/// plus sealed validation rebuilds every candidate.
pub fn reduce_shared_table_read_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentSharedTableReadReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    let Some(owner) = program
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
    else {
        return Err(FragmentReductionError::Validation(failure(
            "B2 shared-table-read reducer cannot find the designated instance",
        )));
    };
    let original_body_length = owner.body_length;
    if program.harts.len() != 2
        || owner.kind != FragmentKind::SharedRead
        || owner.variant != "shared-table-read"
        || original_body_length <= 1
        || original_body_length as u64 > request.body_length_range.max
        || request.randomization != FragmentRandomization::On
        || !request.rng_scheme.uses_isolated_v3_behavior()
        || request.shared_table_read_reduction.is_some()
        || request.owner_random_body_reduction.is_some()
        || request.b1_address_late_reduction.is_some()
        || request.b1_private_memory_mix_reduction.is_some()
        || request.s06_false_sharing_reduction.is_some()
        || request.s07_known_image_reduction.is_some()
        || request.s02_store_merge_reduction.is_some()
        || request.s05_access_reduction.is_some()
        || request.s04_static_alias_reduction.is_some()
        || request.s21_fp_rounding_reduction.is_some()
        || request.b3_runtime_init_invariant_reduction.is_some()
        || request.s22_vector_frozen_consumer_reduction.is_some()
        || request.s15_lrsc_retry_reduction.is_some()
        || request.focus_alu_opcode.is_some()
        || request.focus_amo_opcode.is_some()
        || request.focus_memory_opcode.is_some()
        || request.focus_fp_opcode.is_some()
        || request.focus_vector_opcode.is_some()
        || request.focus_branch_opcode.is_some()
        || request.focus_variant.is_some()
        || request.focus_dataflow_relation.is_some()
    {
        return Err(FragmentReductionError::Validation(failure(
            "B2 shared-table-read reduction requires one unfocused, unreduced, positive V3+ two-hart owner",
        )));
    }
    let original_spans = shared_table_read_iteration_spans(owner, original_body_length)
        .map_err(FragmentReductionError::Validation)?;
    verify_shared_table_read_owner_contract(program, owner, &request)
        .map_err(FragmentReductionError::Validation)?;
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let mut result = FragmentSharedTableReadReductionResult {
        program: program.clone(),
        owner_instance_id,
        original_body_length,
        reduced_body_length: original_body_length,
        original_iteration_span_count: original_spans[0].len(),
        reduced_iteration_span_count: original_spans[0].len(),
        candidate_attempts: 0,
        composition_rejections: 0,
        relation_rejections: 0,
    };
    for body_length in 1..original_body_length {
        if result.candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.shared_table_read_reduction =
            Some(SharedTableReadReductionOverride {
                owner_instance_id,
                original_body_length,
                body_length,
            });
        result.candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                result.composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            result.composition_rejections += 1;
            continue;
        }
        let candidate_request_record: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(request) => request,
                Err(_) => {
                    result.relation_rejections += 1;
                    continue;
                }
            };
        if candidate_request_record != candidate_request
            || !shared_table_read_candidate_preserves(program, &candidate, owner_instance_id)
                .unwrap_or(false)
        {
            result.relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        let Some(reduced_owner) = candidate
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == owner_instance_id)
        else {
            result.relation_rejections += 1;
            continue;
        };
        let reduced_spans = match shared_table_read_iteration_spans(reduced_owner, body_length) {
            Ok(spans) => spans,
            Err(_) => {
                result.relation_rejections += 1;
                continue;
            }
        };
        result.program = candidate;
        result.reduced_body_length = body_length;
        result.reduced_iteration_span_count = reduced_spans[0].len();
        return Ok(result);
    }
    Ok(result)
}

/// Independently gate one B2 owner-local candidate before replay. The gate
/// binds each retained full read/consumer/writeback unit to stable Scene span
/// evidence and exact access records; it also preserves the fixed INIT/table
/// image and READY/DONE shell on both harts.
pub fn shared_table_read_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest = serde_json::from_str(
        &original.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let Some(reduction) = candidate_request.shared_table_read_reduction else {
        return Ok(false);
    };
    let mut expected_request = original_request.clone();
    expected_request.shared_table_read_reduction = Some(reduction);
    if original_request.shared_table_read_reduction.is_some()
        || expected_request != candidate_request
        || reduction.owner_instance_id != owner_instance_id
        || reduction.body_length == 0
        || reduction.body_length >= reduction.original_body_length
        || original_request.randomization != FragmentRandomization::On
        || !original_request.rng_scheme.uses_isolated_v3_behavior()
        || original.harts.len() != 2
        || candidate.harts.len() != 2
        || !owner_random_body_fragment_identities_match(original, candidate)
    {
        return Ok(false);
    }
    let Some(before_index) = original
        .record
        .fragments
        .iter()
        .position(|fragment| fragment.instance_id == owner_instance_id)
    else {
        return Ok(false);
    };
    let Some(before) = original.record.fragments.get(before_index) else {
        return Ok(false);
    };
    let Some(after) = candidate
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
    else {
        return Ok(false);
    };
    if before.kind != FragmentKind::SharedRead
        || before.variant != "shared-table-read"
        || after.kind != before.kind
        || after.variant != before.variant
        || before.body_length != reduction.original_body_length
        || after.body_length != reduction.body_length
        || after.body_length >= before.body_length
        || before.shared_access != after.shared_access
        || before.interleaving != after.interleaving
        || before.internal_join != after.internal_join
        || before.shared_rw_base != after.shared_rw_base
        || before.shared_rw_size != after.shared_rw_size
        || before.control_words != after.control_words
        || before.ready_words != after.ready_words
        || before.done_words != after.done_words
        || before.private_bases != after.private_bases
        || before.seed != after.seed
        || before.random_streams != after.random_streams
    {
        return Ok(false);
    }
    let before_descriptor: FragmentSpec = serde_json::from_str(&before.descriptor_json)
        .map_err(|error| failure(format!("original B2 descriptor is invalid: {error}")))?;
    let mut after_descriptor: FragmentSpec = serde_json::from_str(&after.descriptor_json)
        .map_err(|error| failure(format!("candidate B2 descriptor is invalid: {error}")))?;
    if before_descriptor.body_length != before.body_length
        || after_descriptor.body_length != after.body_length
        || after_descriptor.instance_id != owner_instance_id
    {
        return Ok(false);
    }
    after_descriptor.body_length = before_descriptor.body_length;
    if before_descriptor != after_descriptor {
        return Ok(false);
    }

    verify_shared_table_read_owner_contract(original, before, &original_request)?;
    verify_shared_table_read_owner_contract(candidate, after, &candidate_request)?;
    let before_spans = shared_table_read_iteration_spans(before, before.body_length)?;
    let after_spans = shared_table_read_iteration_spans(after, after.body_length)?;
    if before.body_length != reduction.original_body_length
        || after.body_length != reduction.body_length
        || before_spans.iter().any(|spans| spans.len() != before.body_length)
        || after_spans.iter().any(|spans| spans.len() != after.body_length)
    {
        return Ok(false);
    }

    for hart in 0..2usize {
        let (Some(old_text), Some(new_text), Some(old_roles), Some(new_roles)) = (
            before.instruction_manifest.get(hart),
            after.instruction_manifest.get(hart),
            before.instruction_roles.get(hart),
            after.instruction_roles.get(hart),
        ) else {
            return Ok(false);
        };
        let old_body = shared_table_read_outer_span(before, hart)?;
        let new_body = shared_table_read_outer_span(after, hart)?;
        if old_text.len() != old_roles.len()
            || new_text.len() != new_roles.len()
            || old_body.0 != before_spans[hart][0].first
            || old_body.1 != before_spans[hart].last().map(|span| span.end).unwrap_or(old_body.1)
            || new_body.0 != after_spans[hart][0].first
            || new_body.1 != after_spans[hart].last().map(|span| span.end).unwrap_or(new_body.1)
            || before.seals.get(hart).is_none_or(|seal| {
                old_body.0 < seal.body_start || old_body.1 > seal.body_end
            })
            || after.seals.get(hart).is_none_or(|seal| {
                new_body.0 < seal.body_start || new_body.1 > seal.body_end
            })
        {
            return Ok(false);
        }
        let old_prefix = old_text.get(..old_body.0);
        let new_prefix = new_text.get(..new_body.0);
        let old_prefix_roles = old_roles.get(..old_body.0);
        let new_prefix_roles = new_roles.get(..new_body.0);
        let old_suffix = old_text.get(old_body.1..);
        let new_suffix = new_text.get(new_body.1..);
        let old_suffix_roles = old_roles.get(old_body.1..);
        let new_suffix_roles = new_roles.get(new_body.1..);
        if old_prefix != new_prefix
            || old_prefix_roles != new_prefix_roles
            || old_suffix != new_suffix
            || old_suffix_roles != new_suffix_roles
        {
            return Ok(false);
        }
        for iteration in 0..after.body_length {
            let old_span = before_spans[hart][iteration];
            let new_span = after_spans[hart][iteration];
            if old_span.first != new_span.first
                || old_span.end != new_span.end
                || old_text.get(old_span.first..old_span.end)
                    != new_text.get(new_span.first..new_span.end)
                || old_roles.get(old_span.first..old_span.end)
                    != new_roles.get(new_span.first..new_span.end)
                || !shared_table_read_iteration_has_consumer(before, before_index, hart, old_span, original_request.xlen)
                || !shared_table_read_iteration_has_consumer(after, before_index, hart, new_span, candidate_request.xlen)
            {
                return Ok(false);
            }
        }
    }

    if !shared_table_read_owner_accesses_preserved(
        before,
        after,
        before_index,
        reduction.body_length,
        &before_spans,
        &after_spans,
    )? || !shared_table_read_polls_preserved(before, after, &before_spans, &after_spans)?
    {
        return Ok(false);
    }
    for old in original
        .record
        .fragments
        .iter()
        .filter(|fragment| fragment.instance_id != owner_instance_id)
    {
        let Some(new) = candidate
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == old.instance_id)
        else {
            return Ok(false);
        };
        let mut old_normalized = old.clone();
        let mut new_normalized = new.clone();
        new_normalized.start_ordinals = old_normalized.start_ordinals.clone();
        if old_normalized != new_normalized {
            return Ok(false);
        }
    }
    Ok(true)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SharedTableReadIterationSpan {
    first: usize,
    end: usize,
}

fn shared_table_read_outer_span(
    fragment: &FragmentInstanceRecord,
    hart: usize,
) -> Result<(usize, usize), FragmentValidationError> {
    let fail = |reason: &str| {
        failure(format!(
            "B2 shared-table-read instance {} {reason}",
            fragment.instance_id
        ))
    };
    let scene_json = fragment
        .scene_ir_json
        .as_deref()
        .ok_or_else(|| fail("has no sealed Scene/Slot record"))?;
    let scene: serde_json::Value = serde_json::from_str(scene_json)
        .map_err(|error| fail(&format!("has malformed Scene/Slot JSON: {error}")))?;
    let spans = scene
        .get("emitter_spans")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has no typed emitter-span table"))?;
    let mut matching = spans.iter().filter(|span| {
        span.get("slot_id").and_then(serde_json::Value::as_str)
            == Some(super::emitter::SHARED_TABLE_READ_BODY_SPAN_ID)
            && span.get("hart_id").and_then(serde_json::Value::as_u64) == Some(hart as u64)
    });
    let span = matching
        .next()
        .ok_or_else(|| fail("has no B2 RandomBody outer span"))?;
    if matching.next().is_some() {
        return Err(fail("has duplicate B2 RandomBody outer spans"));
    }
    let first = span
        .get("first_ordinal")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| fail("outer span has no valid first ordinal"))?;
    let end = span
        .get("end_ordinal")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| fail("outer span has no valid end ordinal"))?;
    if first >= end
        || span
            .get("traceable_instruction_count")
            .and_then(serde_json::Value::as_u64)
            != Some((end - first) as u64)
    {
        return Err(fail("outer span has an empty or inconsistent ordinal range"));
    }
    Ok((first, end))
}

fn shared_table_read_iteration_spans(
    fragment: &FragmentInstanceRecord,
    expected_iterations: usize,
) -> Result<[Vec<SharedTableReadIterationSpan>; 2], FragmentValidationError> {
    let fail = |reason: &str| {
        failure(format!(
            "B2 shared-table-read instance {} {reason}",
            fragment.instance_id
        ))
    };
    let scene_json = fragment
        .scene_ir_json
        .as_deref()
        .ok_or_else(|| fail("has no sealed Scene/Slot record"))?;
    let scene: serde_json::Value = serde_json::from_str(scene_json)
        .map_err(|error| fail(&format!("has malformed Scene/Slot JSON: {error}")))?;
    if scene
        .get("scene_ir_schema_version")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or_default()
        < 40
    {
        return Err(fail("does not carry schema-40 complete iteration spans"));
    }
    let spans = scene
        .get("emitter_spans")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has no typed emitter-span table"))?;
    let parse_range = |span: &serde_json::Value| -> Option<SharedTableReadIterationSpan> {
        let first = span
            .get("first_ordinal")?
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())?;
        let end = span
            .get("end_ordinal")?
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())?;
        (first < end
            && span
                .get("traceable_instruction_count")
                .and_then(serde_json::Value::as_u64)
                == Some((end - first) as u64))
        .then_some(SharedTableReadIterationSpan { first, end })
    };
    let mut result: [Vec<SharedTableReadIterationSpan>; 2] = [Vec::new(), Vec::new()];
    for hart in 0..2usize {
        let outer = shared_table_read_outer_span(fragment, hart)?;
        let mut iteration_spans = Vec::with_capacity(expected_iterations);
        for iteration in 0..expected_iterations {
            let expected_id = format!(
                "{}h{hart}-i{iteration}",
                super::emitter::SHARED_TABLE_READ_ITERATION_SPAN_PREFIX
            );
            let mut matching = spans.iter().filter(|span| {
                span.get("slot_id").and_then(serde_json::Value::as_str)
                    == Some(expected_id.as_str())
                    && span.get("hart_id").and_then(serde_json::Value::as_u64)
                        == Some(hart as u64)
            });
            let span = matching
                .next()
                .ok_or_else(|| fail("is missing a paired complete read/consumer iteration span"))?;
            if matching.next().is_some() {
                return Err(fail("has duplicate complete iteration spans"));
            }
            iteration_spans.push(
                parse_range(span).ok_or_else(|| fail("has a malformed complete iteration span"))?,
            );
        }
        let owned_ids = spans
            .iter()
            .filter(|span| {
                span.get("hart_id").and_then(serde_json::Value::as_u64)
                    == Some(hart as u64)
                    && span
                        .get("slot_id")
                        .and_then(serde_json::Value::as_str)
                        .is_some_and(|slot| {
                            slot.starts_with(super::emitter::SHARED_TABLE_READ_ITERATION_SPAN_PREFIX)
                        })
            })
            .count();
        if owned_ids != expected_iterations
            || iteration_spans.first().map(|span| span.first) != Some(outer.0)
            || iteration_spans.last().map(|span| span.end) != Some(outer.1)
            || iteration_spans
                .windows(2)
                .any(|pair| pair[0].end != pair[1].first)
        {
            return Err(fail("iteration spans do not exactly partition its RandomBody span"));
        }
        result[hart] = iteration_spans;
    }
    Ok(result)
}

fn verify_shared_table_read_owner_contract(
    program: &ComposedFragmentProgram,
    fragment: &FragmentInstanceRecord,
    request: &FragmentProgramRequest,
) -> Result<(), FragmentValidationError> {
    let fail = |reason: &str| {
        failure(format!(
            "B2 shared-table-read instance {} {reason}",
            fragment.instance_id
        ))
    };
    let fragment_index = program
        .record
        .fragments
        .iter()
        .position(|candidate| candidate.instance_id == fragment.instance_id)
        .ok_or_else(|| fail("is not present in its owning fragment plan"))?;
    let word = match request.xlen {
        riscv_instruction_types::XLen::X32 => 4u64,
        riscv_instruction_types::XLen::X64 => 8u64,
    };
    let table_bytes = word * 4;
    let table_end = fragment
        .shared_rw_base
        .checked_add(table_bytes)
        .ok_or_else(|| fail("table byte range overflows"))?;
    if fragment.kind != FragmentKind::SharedRead
        || fragment.variant != "shared-table-read"
        || fragment.shared_access != FragmentSharedAccess::StableRead
        || fragment.interleaving != FragmentInterleaving::StableReadOnly
        || fragment.internal_join
        || fragment.shared_rw_size < table_bytes
        || fragment.seals.len() != 2
        || fragment.instruction_manifest.len() != 2
        || fragment.instruction_roles.len() != 2
    {
        return Err(fail("does not preserve the stable-read two-hart scene contract"));
    }
    let table_accesses = fragment
        .accesses
        .iter()
        .filter(|access| {
            access.fragment_index == fragment_index
                && access.object_id == super::emitter::DATA_SYMBOL
                && access.byte_offset < table_end
                && fragment.shared_rw_base
                    < access.byte_offset.saturating_add(u64::from(access.width_bytes))
        })
        .collect::<Vec<_>>();
    let expected_init_offsets = (0..4)
        .map(|slot| fragment.shared_rw_base + slot * word)
        .collect::<BTreeSet<_>>();
    let table_writes = table_accesses
        .iter()
        .copied()
        .filter(|access| access.write)
        .collect::<Vec<_>>();
    let actual_init_offsets = table_writes
        .iter()
        .map(|access| access.byte_offset)
        .collect::<BTreeSet<_>>();
    if table_writes.len() != 4
        || actual_init_offsets != expected_init_offsets
        || table_writes.iter().any(|access| {
            access.hart_id != 0
                || access.width_bytes as u64 != word
                || access.traceable_ordinal >= fragment.seals[0].init_end
        })
        || fragment.dynamic_accesses.iter().any(|access| {
            access.fragment_index == fragment_index
                && access.write
                && access.ownership_start < table_end
                && fragment.shared_rw_base < access.ownership_end
        })
    {
        return Err(fail(
            "does not retain exactly four one-writer INIT table words and a write-frozen BODY",
        ));
    }
    if fragment
        .instruction_roles
        .iter()
        .zip(&fragment.seals)
        .any(|(roles, seal)| roles.len() != seal.end)
    {
        return Err(fail("has an incomplete sealed role stream"));
    }
    let spans = shared_table_read_iteration_spans(fragment, fragment.body_length)?;
    for hart in 0..2usize {
        if spans[hart].iter().enumerate().any(|(iteration, span)| {
            span.first < fragment.seals[hart].body_start
                || span.end > fragment.seals[hart].body_end
                || !shared_table_read_iteration_accesses_valid(
                    fragment,
                    fragment_index,
                    hart,
                    *span,
                    fragment.shared_rw_base,
                    table_end,
                    word,
                )
                || !shared_table_read_iteration_has_consumer(
                    fragment,
                    fragment_index,
                    hart,
                    *span,
                    request.xlen,
                )
                || iteration >= fragment.body_length
        }) {
            return Err(fail("has a B2 iteration without one table read and real GPR consumer"));
        }
    }
    let table_reads = table_accesses
        .iter()
        .filter(|access| !access.write)
        .count()
        + fragment
            .dynamic_accesses
            .iter()
            .filter(|access| {
                access.fragment_index == fragment_index
                    && access.object_id == super::emitter::DATA_SYMBOL
                    && !access.write
                    && access.ownership_start < table_end
                    && fragment.shared_rw_base < access.ownership_end
            })
            .count();
    if table_reads != fragment.body_length.saturating_mul(2) {
        return Err(fail("does not have exactly one stable table read per body iteration and hart"));
    }
    Ok(())
}

fn shared_table_read_iteration_accesses_valid(
    fragment: &FragmentInstanceRecord,
    fragment_index: usize,
    hart: usize,
    span: SharedTableReadIterationSpan,
    table_start: u64,
    table_end: u64,
    word: u64,
) -> bool {
    let static_shared = fragment
        .accesses
        .iter()
        .filter(|access| {
            access.fragment_index == fragment_index
                && access.hart_id == hart as u32
                && span.first <= access.traceable_ordinal
                && access.traceable_ordinal < span.end
                && access.object_id == super::emitter::DATA_SYMBOL
                && access.byte_offset < table_end
                && table_start < access.byte_offset.saturating_add(u64::from(access.width_bytes))
        })
        .collect::<Vec<_>>();
    let dynamic_shared = fragment
        .dynamic_accesses
        .iter()
        .filter(|access| {
            access.fragment_index == fragment_index
                && access.hart_id == hart as u32
                && span.first <= access.traceable_ordinal
                && access.traceable_ordinal < span.end
                && access.object_id == super::emitter::DATA_SYMBOL
                && access.ownership_start < table_end
                && table_start < access.ownership_end
        })
        .collect::<Vec<_>>();
    if static_shared.len() + dynamic_shared.len() != 1
        || static_shared.iter().any(|access| {
            access.write
                || access.poll
                || access.invariant
                || access.width_bytes == 0
                || u64::from(access.width_bytes) > word
                || access.byte_offset % u64::from(access.width_bytes) != 0
                || access.byte_offset < table_start
                || access
                    .byte_offset
                    .checked_add(u64::from(access.width_bytes))
                    .is_none_or(|end| end > table_end)
        })
        || dynamic_shared.iter().any(|access| {
            access.record_version != riscv_instruction_types::FRAGMENT_DYNAMIC_ACCESS_RECORD_VERSION
                || access.write
                || access.poll
                || access.invariant
                || access.width_bytes == 0
                || u64::from(access.width_bytes) > word
                || access.address_minimum_offset != table_start
                || access.address_maximum_offset < access.address_minimum_offset
                || access.address_maximum_offset
                    .checked_add(u64::from(access.width_bytes))
                    .is_none_or(|end| end > table_end)
                || access.ownership_start != table_start
                || access.ownership_end > table_end
        })
    {
        return false;
    }
    true
}

fn shared_table_read_iteration_has_consumer(
    fragment: &FragmentInstanceRecord,
    fragment_index: usize,
    hart: usize,
    span: SharedTableReadIterationSpan,
    xlen: riscv_instruction_types::XLen,
) -> bool {
    let load_ordinals = fragment
        .accesses
        .iter()
        .filter(|access| {
            access.fragment_index == fragment_index
                && access.hart_id == hart as u32
                && span.first <= access.traceable_ordinal
                && access.traceable_ordinal < span.end
                && access.object_id == super::emitter::DATA_SYMBOL
                && !access.write
                && !access.poll
        })
        .map(|access| access.traceable_ordinal)
        .chain(
            fragment
                .dynamic_accesses
                .iter()
                .filter(|access| {
                    access.fragment_index == fragment_index
                        && access.hart_id == hart as u32
                        && span.first <= access.traceable_ordinal
                        && access.traceable_ordinal < span.end
                        && access.object_id == super::emitter::DATA_SYMBOL
                        && !access.write
                        && !access.poll
                })
                .map(|access| access.traceable_ordinal),
        )
        .collect::<Vec<_>>();
    let [load_ordinal] = load_ordinals.as_slice() else {
        return false;
    };
    let Some(load_text) = fragment
        .instruction_manifest
        .get(hart)
        .and_then(|instructions| instructions.get(*load_ordinal))
    else {
        return false;
    };
    let context = match xlen {
        riscv_instruction_types::XLen::X32 => IsaDecodeContext::RV32,
        riscv_instruction_types::XLen::X64 => IsaDecodeContext::RV64,
    };
    let Ok(load) = RiscvInstruction::decode_asm_with_context(load_text, context) else {
        return false;
    };
    let destinations = RuntimeOperandAccess::register_operands(&load)
        .into_iter()
        .filter(|operand| {
            operand.register.bank == RegisterBank::Integer
                && operand.register.physical_number != 0
                && operand.usage == RuntimeOperandUsage::Destination
        })
        .map(|operand| operand.register.physical_number)
        .collect::<Vec<_>>();
    let [loaded_register] = destinations.as_slice() else {
        return false;
    };
    let scene: serde_json::Value = fragment
        .scene_ir_json
        .as_deref()
        .and_then(|json| serde_json::from_str(json).ok())
        .unwrap_or_default();
    let Some(target_slots) = scene
        .get("target_slots")
        .and_then(serde_json::Value::as_array)
    else {
        return false;
    };
    target_slots.iter().any(|slot| {
        slot.get("family").and_then(serde_json::Value::as_str) == Some("IntegerAlu")
            && slot.get("hart_id").and_then(serde_json::Value::as_u64) == Some(hart as u64)
            && slot
                .get("sites")
                .and_then(serde_json::Value::as_array)
                .is_some_and(|sites| {
                    sites.iter().any(|site| {
                        let Some(ordinal) = site
                            .get("ordinal")
                            .and_then(serde_json::Value::as_u64)
                            .and_then(|value| usize::try_from(value).ok())
                        else {
                            return false;
                        };
                        ordinal > *load_ordinal
                            && ordinal < span.end
                            && site
                                .get("instruction_role")
                                .and_then(serde_json::Value::as_str)
                                == Some("RandomBody")
                            && site
                                .get("source_registers")
                                .and_then(serde_json::Value::as_array)
                                .is_some_and(|registers| {
                                    registers.iter().any(|register| {
                                        register
                                            .get("bank")
                                            .and_then(serde_json::Value::as_str)
                                            == Some("Integer")
                                            && register
                                                .get("register_number")
                                                .and_then(serde_json::Value::as_u64)
                                                == Some(u64::from(*loaded_register))
                                            && register
                                                .get("usage")
                                                .and_then(serde_json::Value::as_str)
                                                == Some("Source")
                                    })
                                })
                    })
                })
    })
}

/// Map a retained B2 failure ordinal from the original owner stream to its
/// unique corresponding instruction in a shortened candidate. A site inside
/// a deleted tail iteration has no mapping.
pub fn shared_table_read_remap_ordinal(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
    hart: u32,
    original_ordinal: usize,
) -> Result<Option<usize>, FragmentValidationError> {
    if hart > 1 || !shared_table_read_candidate_preserves(original, candidate, owner_instance_id)? {
        return Ok(None);
    }
    let Some(before) = original
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
    else {
        return Ok(None);
    };
    let Some(after) = candidate
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
    else {
        return Ok(None);
    };
    let hart = hart as usize;
    let old_spans = shared_table_read_iteration_spans(before, before.body_length)?;
    let new_spans = shared_table_read_iteration_spans(after, after.body_length)?;
    let old_body = shared_table_read_outer_span(before, hart)?;
    let new_body = shared_table_read_outer_span(after, hart)?;
    if original_ordinal < old_body.0 {
        return Ok(Some(original_ordinal));
    }
    if original_ordinal >= old_body.1 {
        let Some(delta) = original_ordinal.checked_sub(old_body.1) else {
            return Ok(None);
        };
        return Ok(new_body.1.checked_add(delta));
    }
    for (index, old_span) in old_spans[hart].iter().enumerate() {
        if old_span.first <= original_ordinal && original_ordinal < old_span.end {
            let Some(new_span) = new_spans[hart].get(index) else {
                return Ok(None);
            };
            let Some(delta) = original_ordinal.checked_sub(old_span.first) else {
                return Ok(None);
            };
            return Ok(new_span.first.checked_add(delta));
        }
    }
    Ok(None)
}

fn shared_table_read_owner_accesses_preserved(
    before: &FragmentInstanceRecord,
    after: &FragmentInstanceRecord,
    fragment_index: usize,
    _retained_iterations: usize,
    before_spans: &[Vec<SharedTableReadIterationSpan>; 2],
    after_spans: &[Vec<SharedTableReadIterationSpan>; 2],
) -> Result<bool, FragmentValidationError> {
    let mut expected_static = Vec::<FragmentAccessRecord>::new();
    for old in before
        .accesses
        .iter()
        .filter(|access| access.fragment_index == fragment_index)
    {
        let Some(mapped) = shared_table_read_map_access_ordinal(
            old.hart_id,
            old.traceable_ordinal,
            before,
            after,
            before_spans,
            after_spans,
        )? else {
            continue;
        };
        let mut expected = old.clone();
        expected.traceable_ordinal = mapped;
        expected_static.push(expected);
    }
    let candidate_static = after
        .accesses
        .iter()
        .filter(|access| access.fragment_index == fragment_index)
        .cloned()
        .collect::<Vec<_>>();
    expected_static.sort_by_key(|access| (access.hart_id, access.traceable_ordinal, access.local_order));
    let mut candidate_static_sorted = candidate_static;
    candidate_static_sorted.sort_by_key(|access| (access.hart_id, access.traceable_ordinal, access.local_order));
    if expected_static != candidate_static_sorted {
        return Ok(false);
    }

    let mut expected_dynamic = Vec::<FragmentDynamicAccessRecord>::new();
    for old in before
        .dynamic_accesses
        .iter()
        .filter(|access| access.fragment_index == fragment_index)
    {
        let Some(mapped) = shared_table_read_map_access_ordinal(
            old.hart_id,
            old.traceable_ordinal,
            before,
            after,
            before_spans,
            after_spans,
        )? else {
            continue;
        };
        let mut expected = old.clone();
        expected.traceable_ordinal = mapped;
        expected_dynamic.push(expected);
    }
    let mut candidate_dynamic = after
        .dynamic_accesses
        .iter()
        .filter(|access| access.fragment_index == fragment_index)
        .cloned()
        .collect::<Vec<_>>();
    expected_dynamic.sort_by_key(|access| (access.hart_id, access.traceable_ordinal, access.local_order));
    candidate_dynamic.sort_by_key(|access| (access.hart_id, access.traceable_ordinal, access.local_order));
    Ok(expected_dynamic == candidate_dynamic)
}

fn shared_table_read_map_access_ordinal(
    hart_id: u32,
    ordinal: usize,
    before: &FragmentInstanceRecord,
    after: &FragmentInstanceRecord,
    before_spans: &[Vec<SharedTableReadIterationSpan>; 2],
    after_spans: &[Vec<SharedTableReadIterationSpan>; 2],
) -> Result<Option<usize>, FragmentValidationError> {
    let hart = usize::try_from(hart_id).ok().filter(|hart| *hart < 2);
    let Some(hart) = hart else {
        return Ok(None);
    };
    let old_body = shared_table_read_outer_span(before, hart)?;
    let new_body = shared_table_read_outer_span(after, hart)?;
    if ordinal < old_body.0 {
        return Ok(Some(ordinal));
    }
    if ordinal >= old_body.1 {
        let Some(delta) = ordinal.checked_sub(old_body.1) else {
            return Ok(None);
        };
        return Ok(new_body.1.checked_add(delta));
    }
    for (index, old_span) in before_spans[hart].iter().enumerate() {
        if old_span.first <= ordinal && ordinal < old_span.end {
            let Some(new_span) = after_spans[hart].get(index) else {
                return Ok(None);
            };
            let Some(delta) = ordinal.checked_sub(old_span.first) else {
                return Ok(None);
            };
            return Ok(new_span.first.checked_add(delta));
        }
    }
    Ok(None)
}

fn shared_table_read_polls_preserved(
    before: &FragmentInstanceRecord,
    after: &FragmentInstanceRecord,
    before_spans: &[Vec<SharedTableReadIterationSpan>; 2],
    after_spans: &[Vec<SharedTableReadIterationSpan>; 2],
) -> Result<bool, FragmentValidationError> {
    let mut expected = Vec::<FragmentPollRecord>::new();
    for old in &before.polls {
        let (Some(load), Some(branch)) = (
            shared_table_read_map_access_ordinal(
                old.hart_id,
                old.load_ordinal,
                before,
                after,
                before_spans,
                after_spans,
            )?,
            shared_table_read_map_access_ordinal(
                old.hart_id,
                old.branch_ordinal,
                before,
                after,
                before_spans,
                after_spans,
            )?,
        ) else {
            return Ok(false);
        };
        let mut mapped = old.clone();
        mapped.load_ordinal = load;
        mapped.branch_ordinal = branch;
        expected.push(mapped);
    }
    expected.sort_by_key(|poll| (poll.hart_id, poll.load_ordinal, poll.branch_ordinal));
    let mut candidate = after.polls.clone();
    candidate.sort_by_key(|poll| (poll.hart_id, poll.load_ordinal, poll.branch_ordinal));
    Ok(expected == candidate)
}

/// Compare S17's installed-artifact and system-resource provenance while
/// allowing absolute source ordinals to move with a shortened owner BODY.
/// The runner additionally rebinds these records to each final provider ELF.
fn s17_owner_artifact_records_preserved(
    before: &riscv_instruction_types::FragmentInstanceRecord,
    after: &riscv_instruction_types::FragmentInstanceRecord,
) -> bool {
    let (Some(before_system), Some(after_system)) = (&before.system, &after.system) else {
        return false;
    };
    let normalize = |system: &riscv_instruction_types::FragmentSystemRecord| {
        let descriptor = serde_json::from_str::<FragmentSpec>(&system.descriptor_json).ok()?;
        let descriptor = serde_json::to_value(descriptor).ok()?;
        let versions = system
            .code_versions
            .iter()
            .map(|version| {
                serde_json::json!({
                    "version": version.version,
                    "mode": version.mode,
                    "random_alu_instruction_count": version.random_alu_instruction_count,
                    "randomization_planned": version.randomization_planned,
                    "randomization_emitted": version.randomization_emitted,
                    "randomization_fallback_reason": version.randomization_fallback_reason,
                    "slot_offset": version.slot_offset,
                    "size_bytes": version.size_bytes,
                    "instructions": version.instructions,
                    "bytes": version.bytes,
                    "toolchain_fingerprint": version.toolchain_fingerprint,
                    "artifact_symbol": version.artifact_symbol,
                    "installation_hart": version.installation_hart,
                    "execution_hart": version.execution_hart,
                    "restores_baseline": version.restores_baseline,
                    "calls": version.calls.iter().map(|call| serde_json::json!({
                        "hart_id": call.hart_id,
                        "return_register": call.return_register,
                        "result_register": call.result_register,
                    })).collect::<Vec<_>>(),
                })
            })
            .collect::<Vec<_>>();
        let accesses = system
            .access_bindings
            .iter()
            .map(|access| {
                serde_json::json!({
                    "hart_id": access.hart_id,
                    "virtual_address": access.virtual_address,
                    "byte_offset": access.byte_offset,
                    "width_bytes": access.width_bytes,
                    "expected_trap": access.expected_trap,
                })
            })
            .collect::<Vec<_>>();
        let mut restorations = system
            .restoration
            .iter()
            .map(|restore| {
                serde_json::json!({
                    "hart_id": restore.hart_id,
                    "operation": restore.operation,
                    "byte_offset": restore.byte_offset,
                    "value": restore.value,
                })
            })
            .collect::<Vec<_>>();
        restorations.sort_by_key(|value| value.to_string());
        Some(serde_json::json!({
            "descriptor": descriptor,
            "accesses": accesses,
            "code_versions": versions,
            "expected_traps": system.expected_traps,
            "restorations": restorations,
        }))
    };
    let (Some(mut before_identity), Some(mut after_identity)) =
        (normalize(before_system), normalize(after_system))
    else {
        return false;
    };
    for identity in [&mut before_identity, &mut after_identity] {
        let Some(descriptor) = identity
            .get_mut("descriptor")
            .and_then(serde_json::Value::as_object_mut)
        else {
            return false;
        };
        descriptor.insert(
            "body_length".into(),
            serde_json::Value::from(before.body_length as u64),
        );
    }
    before_identity == after_identity
}

/// Independently gate an owner-local B0/B4/S08/S11 candidate before replay. Peer
/// instance records must be byte-for-byte equivalent after ignoring only
/// absolute start ordinals. The owner keeps its descriptor/resources, an exact
/// RandomBody prefix, and an unchanged non-RandomBody stream on both harts.
pub fn owner_random_body_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest = serde_json::from_str(
        &original.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;

    let Some(reduction) = candidate_request.owner_random_body_reduction else {
        return Ok(false);
    };
    let mut expected_request = original_request.clone();
    expected_request.owner_random_body_reduction = Some(reduction);
    let (expected_kind, expected_variant) = reduction.shape.binding();
    let rng_supported = match reduction.shape {
        OwnerRandomBodyReductionShape::RegisterChain => {
            original_request.rng_scheme.uses_isolated_v3_behavior()
        }
        OwnerRandomBodyReductionShape::B4Roundtrip
        | OwnerRandomBodyReductionShape::S08WarmHandoff => {
            original_request.rng_scheme.uses_isolated_v35_behavior()
        }
        OwnerRandomBodyReductionShape::S11ControlDependency => {
            original_request.rng_scheme.uses_isolated_v21_or_later_behavior()
        }
        OwnerRandomBodyReductionShape::S12Ppo13 => {
            original_request.rng_scheme.uses_isolated_v34_behavior()
        }
        OwnerRandomBodyReductionShape::S14ControlAmo => {
            original_request.rng_scheme.uses_isolated_v25_behavior()
        }
        OwnerRandomBodyReductionShape::S17CodePublish => {
            original_request.rng_scheme.uses_isolated_v22_or_later_behavior()
                && original_request.capabilities.code_patch
        }
        OwnerRandomBodyReductionShape::S18LeafPte => {
            original_request.rng_scheme.uses_isolated_v20_or_later_behavior()
                && original_request.capabilities.translation
        }
    };
    if expected_request != candidate_request
        || original_request.owner_random_body_reduction.is_some()
        || reduction.owner_instance_id != owner_instance_id
        || original_request.randomization != FragmentRandomization::On
        || original_request.rng_scheme != candidate_request.rng_scheme
        || !rng_supported
        || original.harts.len() != 2
        || candidate.harts.len() != 2
        || !owner_random_body_fragment_identities_match(original, candidate)
        || original.record.schema_version != candidate.record.schema_version
        || original.record.xlen != candidate.record.xlen
        || original.record.hart_count != candidate.record.hart_count
        || original.record.shuffle_seed != candidate.record.shuffle_seed
        || original.record.descriptor_seed != candidate.record.descriptor_seed
        || original.record.coverage_schedule != candidate.record.coverage_schedule
        || original.record.objects != candidate.record.objects
        || original.record.initial_data != candidate.record.initial_data
        || original.record.control_word_count != candidate.record.control_word_count
        || original.record.control_base != candidate.record.control_base
        || original.record.control_word_stride != candidate.record.control_word_stride
        || original.record.temp_registers != candidate.record.temp_registers
        || original.record.address_registers != candidate.record.address_registers
    {
        return Ok(false);
    }

    let Some(before) = original
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
    else {
        return Ok(false);
    };
    let Some(after) = candidate
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
    else {
        return Ok(false);
    };
    let expected_after_body_length = match reduction.shape {
        OwnerRandomBodyReductionShape::S12Ppo13 => reduction.original_body_length,
        _ => reduction.body_length,
    };
    if before.kind != expected_kind
        || before.variant != expected_variant
        || after.kind != before.kind
        || after.variant != before.variant
        || before.body_length != reduction.original_body_length
        || after.body_length != expected_after_body_length
        || (reduction.shape != OwnerRandomBodyReductionShape::S12Ppo13
            && after.body_length >= before.body_length)
        || reduction.body_length == 0
    {
        return Ok(false);
    }
    let before_descriptor: FragmentSpec = serde_json::from_str(&before.descriptor_json)
        .map_err(|error| failure(format!("original owner descriptor is invalid: {error}")))?;
    let mut after_descriptor: FragmentSpec = serde_json::from_str(&after.descriptor_json)
        .map_err(|error| failure(format!("candidate owner descriptor is invalid: {error}")))?;
    if before_descriptor.body_length != before.body_length
        || after_descriptor.body_length != after.body_length
        || after_descriptor.instance_id != owner_instance_id
    {
        return Ok(false);
    }
    after_descriptor.body_length = before_descriptor.body_length;
    if after_descriptor != before_descriptor
        || before.seed != after.seed
        || before.random_streams != after.random_streams
        || before.private_bases != after.private_bases
        || before.shared_rw_base != after.shared_rw_base
        || before.shared_rw_size != after.shared_rw_size
        || before.shared_access != after.shared_access
        || before.interleaving != after.interleaving
        || before.internal_join != after.internal_join
        || before.control_words != after.control_words
        || before.ready_words != after.ready_words
        || before.done_words != after.done_words
    {
        return Ok(false);
    }

    let mut original_random_sites = 0usize;
    let mut candidate_random_sites = 0usize;
    for hart in 0..2usize {
        let (Some(old_text), Some(new_text), Some(old_roles), Some(new_roles)) = (
            before.instruction_manifest.get(hart),
            after.instruction_manifest.get(hart),
            before.instruction_roles.get(hart),
            after.instruction_roles.get(hart),
        ) else {
            return Ok(false);
        };
        if old_text.len() != old_roles.len() || new_text.len() != new_roles.len() {
            return Ok(false);
        }
        let old_random = old_text
            .iter()
            .zip(old_roles)
            .filter(|(_, role)| **role == FragmentInstructionRole::RandomBody)
            .map(|(text, _)| text)
            .collect::<Vec<_>>();
        let new_random = new_text
            .iter()
            .zip(new_roles)
            .filter(|(_, role)| **role == FragmentInstructionRole::RandomBody)
            .map(|(text, _)| text)
            .collect::<Vec<_>>();
        let old_fixed = old_text
            .iter()
            .zip(old_roles)
            .filter(|(_, role)| **role != FragmentInstructionRole::RandomBody)
            .map(|(text, role)| (text, *role))
            .collect::<Vec<_>>();
        let new_fixed = new_text
            .iter()
            .zip(new_roles)
            .filter(|(_, role)| **role != FragmentInstructionRole::RandomBody)
            .map(|(text, role)| (text, *role))
            .collect::<Vec<_>>();
        let random_prefix_preserved = match reduction.shape {
            OwnerRandomBodyReductionShape::S11ControlDependency
            | OwnerRandomBodyReductionShape::S12Ppo13
            | OwnerRandomBodyReductionShape::S14ControlAmo
            | OwnerRandomBodyReductionShape::S17CodePublish
            | OwnerRandomBodyReductionShape::S18LeafPte => {
                owner_random_body_slot_prefixes_preserved(before, after)
            }
            _ => old_random.get(..new_random.len()) == Some(new_random.as_slice()),
        };
        let per_hart_budget_preserved = match reduction.shape {
            OwnerRandomBodyReductionShape::S12Ppo13 if hart == 0 => {
                new_random.len() < old_random.len()
            }
            OwnerRandomBodyReductionShape::S12Ppo13 => new_random.len() == old_random.len(),
            OwnerRandomBodyReductionShape::S17CodePublish
            | OwnerRandomBodyReductionShape::S18LeafPte => new_random.len() <= old_random.len(),
            _ => new_random.len() < old_random.len(),
        };
        let system_shape = matches!(
            reduction.shape,
            OwnerRandomBodyReductionShape::S17CodePublish
                | OwnerRandomBodyReductionShape::S18LeafPte
        );
        if (!system_shape && new_random.is_empty())
            || !per_hart_budget_preserved
            || !random_prefix_preserved
            || old_fixed != new_fixed
        {
            return Ok(false);
        }
        original_random_sites = original_random_sites.saturating_add(old_random.len());
        candidate_random_sites = candidate_random_sites.saturating_add(new_random.len());
    }
    if candidate_random_sites >= original_random_sites {
        return Ok(false);
    }

    let relation_preserved = match reduction.shape {
        OwnerRandomBodyReductionShape::RegisterChain => true,
        OwnerRandomBodyReductionShape::B4Roundtrip => {
            b4_roundtrip_relation_candidate_preserves(original, candidate, owner_instance_id)?
        }
        OwnerRandomBodyReductionShape::S08WarmHandoff => {
            s08_warm_handoff_relation_candidate_preserves(original, candidate, owner_instance_id)?
        }
        OwnerRandomBodyReductionShape::S11ControlDependency => {
            s11_control_dependency_relation_candidate_preserves(
                original,
                candidate,
                owner_instance_id,
            )?
        }
        OwnerRandomBodyReductionShape::S14ControlAmo => {
            s14_control_amo_relation_candidate_preserves(
                original,
                candidate,
                owner_instance_id,
            )?
        }
        OwnerRandomBodyReductionShape::S12Ppo13 => {
            s12_ppo13_relation_candidate_preserves(original, candidate, owner_instance_id)?
        }
        OwnerRandomBodyReductionShape::S17CodePublish => {
            s17_owner_artifact_records_preserved(before, after)
        }
        OwnerRandomBodyReductionShape::S18LeafPte => {
            let original_request: FragmentProgramRequest = serde_json::from_str(
                &original.record.generator_request,
            )
            .map_err(|error| failure(format!("persisted original S18 request is invalid: {error}")))?;
            let candidate_request: FragmentProgramRequest = serde_json::from_str(
                &candidate.record.generator_request,
            )
            .map_err(|error| failure(format!("persisted candidate S18 request is invalid: {error}")))?;
            let original_relations = s18_leaf_pte_relations(original, &original_request)?;
            let candidate_relations = s18_leaf_pte_relations(candidate, &candidate_request)?;
            s18_leaf_pte_relation_contract_preserved(
                &original_relations,
                &candidate_relations,
                owner_instance_id,
            )
        }
    };
    if !relation_preserved {
        return Ok(false);
    }

    for old in original
        .record
        .fragments
        .iter()
        .filter(|fragment| fragment.instance_id != owner_instance_id)
    {
        let Some(new) = candidate
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == old.instance_id)
        else {
            return Ok(false);
        };
        let mut old_normalized = old.clone();
        let mut new_normalized = new.clone();
        new_normalized.start_ordinals = old_normalized.start_ordinals.clone();
        if old_normalized != new_normalized {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Compare S11/S14 randomized instruction prefixes per named emitter slot.
/// These scenes have independent producer, proof-adjacent, and consumer
/// streams; flattening them into one prefix could compare one slot's new first
/// instruction with another slot's old tail. Every RandomBody ordinal must be
/// covered by persisted spans, and each `(hart, slot_id)` stream must retain a
/// nonempty exact prefix.
fn owner_random_body_slot_prefixes_preserved(
    before: &riscv_instruction_types::FragmentInstanceRecord,
    after: &riscv_instruction_types::FragmentInstanceRecord,
) -> bool {
    let collect = |fragment: &riscv_instruction_types::FragmentInstanceRecord|
     -> Option<BTreeMap<(u32, String), Vec<String>>> {
        let scene: serde_json::Value =
            serde_json::from_str(fragment.scene_ir_json.as_deref()?).ok()?;
        let spans = scene.get("emitter_spans")?.as_array()?;
        let mut by_slot = BTreeMap::<(u32, String), Vec<(usize, Vec<String>)>>::new();
        let mut covered = [Vec::new(), Vec::new()];
        for hart in 0..2 {
            covered[hart] = vec![false; fragment.instruction_roles.get(hart)?.len()];
        }
        for span in spans {
            let hart = usize::try_from(span.get("hart_id")?.as_u64()?).ok()?;
            if hart >= 2 {
                return None;
            }
            let first = usize::try_from(span.get("first_ordinal")?.as_u64()?).ok()?;
            let end = usize::try_from(span.get("end_ordinal")?.as_u64()?).ok()?;
            let slot_id = span.get("slot_id")?.as_str()?.to_string();
            let roles = fragment.instruction_roles.get(hart)?;
            let instructions = traceable_fragment_manifest_instructions(fragment, hart)?;
            if first > end || end > roles.len() || end > instructions.len() {
                return None;
            }
            let random_count = roles[first..end]
                .iter()
                .filter(|role| **role == FragmentInstructionRole::RandomBody)
                .count();
            if span
                .get("random_body_instruction_count")
                .and_then(serde_json::Value::as_u64)
                != Some(random_count as u64)
            {
                return None;
            }
            if random_count == 0 {
                continue;
            }
            let mut random_instructions = Vec::with_capacity(random_count);
            for ordinal in first..end {
                if roles[ordinal] == FragmentInstructionRole::RandomBody {
                    covered[hart][ordinal] = true;
                    random_instructions.push(instructions[ordinal].clone());
                }
            }
            by_slot
                .entry((hart as u32, slot_id))
                .or_default()
                .push((first, random_instructions));
        }
        for hart in 0..2 {
            if fragment.instruction_roles[hart]
                .iter()
                .enumerate()
                .any(|(ordinal, role)| {
                    *role == FragmentInstructionRole::RandomBody && !covered[hart][ordinal]
                })
            {
                return None;
            }
        }
        let mut grouped = BTreeMap::new();
        for (key, mut spans) in by_slot {
            spans.sort_by_key(|(first, _)| *first);
            let mut instructions = Vec::new();
            for (_, span_instructions) in spans {
                instructions.extend(span_instructions);
            }
            if !instructions.is_empty() && grouped.insert(key, instructions).is_some() {
                return None;
            }
        }
        Some(grouped)
    };
    let (Some(before_slots), Some(after_slots)) = (collect(before), collect(after)) else {
        return false;
    };
    before_slots.len() == after_slots.len()
        && before_slots.iter().all(|(key, before_instructions)| {
            after_slots.get(key).is_some_and(|after_instructions| {
                !after_instructions.is_empty()
                    && before_instructions.starts_with(after_instructions)
            })
        })
}

/// Rebuild one ordinary, unfocused B1 private-memory-mix owner with a shorter
/// positive count of complete per-access BODY iterations. The request-wide
/// budget and all peer instances remain fixed. The full original access plan
/// is used to recreate INIT before only the selected owner prefix is retained.
pub fn reduce_b1_private_memory_mix_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentB1PrivateMemoryMixReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2
        || request.randomization != FragmentRandomization::On
        || !request.rng_scheme.uses_isolated_v3_behavior()
        || request.body_length_range.max == 0
        || request.b1_private_memory_mix_reduction.is_some()
        || request.owner_random_body_reduction.is_some()
        || request.b1_address_late_reduction.is_some()
        || request.s06_false_sharing_reduction.is_some()
        || request.s07_known_image_reduction.is_some()
        || request.s02_store_merge_reduction.is_some()
        || request.s05_access_reduction.is_some()
        || request.s04_static_alias_reduction.is_some()
        || request.s21_fp_rounding_reduction.is_some()
        || request.b3_runtime_init_invariant_reduction.is_some()
        || request.s22_vector_frozen_consumer_reduction.is_some()
        || request.s15_lrsc_retry_reduction.is_some()
        || request.focus_alu_opcode.is_some()
        || request.focus_amo_opcode.is_some()
        || request.focus_memory_opcode.is_some()
        || request.focus_fp_opcode.is_some()
        || request.focus_vector_opcode.is_some()
        || request.focus_branch_opcode.is_some()
        || request.focus_variant.is_some()
        || request.focus_dataflow_relation.is_some()
    {
        return Err(FragmentReductionError::Validation(failure(
            "B1 private-memory-mix owner reduction requires an unfocused, unreduced two-hart V3+ request",
        )));
    }
    let Some(owner) = program
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
    else {
        return Err(FragmentReductionError::Validation(failure(
            "B1 private-memory-mix reducer cannot find the designated instance",
        )));
    };
    let original_body_length = owner.body_length;
    if owner.kind != FragmentKind::PrivateMem
        || owner.variant != "private-memory-mix"
        || original_body_length <= 1
        || original_body_length as u64 > request.body_length_range.max
    {
        return Err(FragmentReductionError::Validation(failure(
            "B1 private-memory-mix reduction requires an ordinary owner with at least two complete BODY iterations",
        )));
    }
    let original_random_body_site_count = owner
        .instruction_roles
        .iter()
        .map(|roles| {
            roles
                .iter()
                .filter(|role| **role == FragmentInstructionRole::RandomBody)
                .count()
        })
        .sum();
    if original_random_body_site_count == 0 {
        return Err(FragmentReductionError::Validation(failure(
            "B1 private-memory-mix owner has no sealed RandomBody sites",
        )));
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }
    if max_candidate_attempts == 0 {
        return Ok(FragmentB1PrivateMemoryMixReductionResult {
            program: program.clone(),
            owner_instance_id,
            original_body_length,
            reduced_body_length: original_body_length,
            original_random_body_site_count,
            reduced_random_body_site_count: original_random_body_site_count,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }

    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for body_length in 1..original_body_length {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.b1_private_memory_mix_reduction =
            Some(B1PrivateMemoryMixReductionOverride {
                owner_instance_id,
                original_body_length,
                body_length,
            });
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let candidate_request_record: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(request) => request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if candidate_request_record != candidate_request
            || !b1_private_memory_mix_candidate_preserves(
                program,
                &candidate,
                owner_instance_id,
            )
            .unwrap_or(false)
        {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        let reduced_owner = candidate
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == owner_instance_id)
            .expect("B1 candidate gate retained the owner");
        let reduced_random_body_site_count = reduced_owner
            .instruction_roles
            .iter()
            .map(|roles| {
                roles
                    .iter()
                    .filter(|role| **role == FragmentInstructionRole::RandomBody)
                    .count()
            })
            .sum();
        return Ok(FragmentB1PrivateMemoryMixReductionResult {
            program: candidate,
            owner_instance_id,
            original_body_length,
            reduced_body_length: body_length,
            original_random_body_site_count,
            reduced_random_body_site_count,
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }

    Ok(FragmentB1PrivateMemoryMixReductionResult {
        program: program.clone(),
        owner_instance_id,
        original_body_length,
        reduced_body_length: original_body_length,
        original_random_body_site_count,
        reduced_random_body_site_count: original_random_body_site_count,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

/// Independently recheck the B1 private-memory-mix candidate contract before
/// its fresh failure pass. This certifies unchanged INIT/resource permissions,
/// complete generated BODY-iteration prefixes, exact fixed owner code, and
/// byte-for-byte peer-instance records (apart from absolute stream starts).
pub fn b1_private_memory_mix_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest = serde_json::from_str(
        &original.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;

    let Some(reduction) = candidate_request.b1_private_memory_mix_reduction else {
        return Ok(false);
    };
    let mut expected_request = original_request.clone();
    expected_request.b1_private_memory_mix_reduction = Some(reduction);
    if expected_request != candidate_request
        || original_request.b1_private_memory_mix_reduction.is_some()
        || reduction.owner_instance_id != owner_instance_id
        || original_request.randomization != FragmentRandomization::On
        || original_request.rng_scheme != candidate_request.rng_scheme
        || !original_request.rng_scheme.uses_isolated_v3_behavior()
        || original.harts.len() != 2
        || candidate.harts.len() != 2
        || !owner_random_body_fragment_identities_match(original, candidate)
        || original.record.initial_data != candidate.record.initial_data
        || original.record.objects != candidate.record.objects
    {
        return Ok(false);
    }

    let Some(before) = original
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
    else {
        return Ok(false);
    };
    let Some(after) = candidate
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
    else {
        return Ok(false);
    };
    if before.kind != FragmentKind::PrivateMem
        || before.variant != "private-memory-mix"
        || after.kind != before.kind
        || after.variant != before.variant
        || before.body_length != reduction.original_body_length
        || after.body_length != reduction.body_length
        || after.body_length >= before.body_length
        || reduction.body_length == 0
    {
        return Ok(false);
    }
    let before_descriptor: FragmentSpec = serde_json::from_str(&before.descriptor_json)
        .map_err(|error| failure(format!("original B1 descriptor is invalid: {error}")))?;
    let mut after_descriptor: FragmentSpec = serde_json::from_str(&after.descriptor_json)
        .map_err(|error| failure(format!("candidate B1 descriptor is invalid: {error}")))?;
    if before_descriptor.body_length != before.body_length
        || after_descriptor.body_length != after.body_length
        || after_descriptor.instance_id != owner_instance_id
    {
        return Ok(false);
    }
    after_descriptor.body_length = before_descriptor.body_length;
    if after_descriptor != before_descriptor
        || before.seed != after.seed
        || before.random_streams != after.random_streams
        || before.private_bases != after.private_bases
        || before.shared_rw_base != after.shared_rw_base
        || before.shared_rw_size != after.shared_rw_size
        || before.shared_access != after.shared_access
        || before.interleaving != after.interleaving
        || before.internal_join != after.internal_join
        || before.control_words != after.control_words
        || before.ready_words != after.ready_words
        || before.done_words != after.done_words
        || before.writable_registers != after.writable_registers
        || before.readonly_registers != after.readonly_registers
        || before.temp_registers != after.temp_registers
        || before.address_registers != after.address_registers
    {
        return Ok(false);
    }

    let Some((old_fixed, old_random, old_fixed_dynamic, old_random_dynamic, old_init)) =
        b1_private_memory_mix_access_signatures(before)
    else {
        return Ok(false);
    };
    let Some((new_fixed, new_random, new_fixed_dynamic, new_random_dynamic, new_init)) =
        b1_private_memory_mix_access_signatures(after)
    else {
        return Ok(false);
    };
    if old_fixed != new_fixed
        || old_fixed_dynamic != new_fixed_dynamic
        || old_init != new_init
        || new_random.is_empty()
        || new_random.len() >= old_random.len()
        || old_random.get(..new_random.len()) != Some(new_random.as_slice())
        || new_random_dynamic.len() > old_random_dynamic.len()
        || old_random_dynamic.get(..new_random_dynamic.len())
            != Some(new_random_dynamic.as_slice())
    {
        return Ok(false);
    }

    let mut original_random_sites = 0usize;
    let mut candidate_random_sites = 0usize;
    for hart in 0..2usize {
        let (Some(old_text), Some(new_text), Some(old_roles), Some(new_roles)) = (
            before.instruction_manifest.get(hart),
            after.instruction_manifest.get(hart),
            before.instruction_roles.get(hart),
            after.instruction_roles.get(hart),
        ) else {
            return Ok(false);
        };
        if old_text.len() != old_roles.len() || new_text.len() != new_roles.len() {
            return Ok(false);
        }
        let old_random = old_text
            .iter()
            .zip(old_roles)
            .filter(|(_, role)| **role == FragmentInstructionRole::RandomBody)
            .map(|(text, role)| (text, role))
            .collect::<Vec<_>>();
        let new_random = new_text
            .iter()
            .zip(new_roles)
            .filter(|(_, role)| **role == FragmentInstructionRole::RandomBody)
            .map(|(text, role)| (text, role))
            .collect::<Vec<_>>();
        let old_fixed = old_text
            .iter()
            .zip(old_roles)
            .filter(|(_, role)| **role != FragmentInstructionRole::RandomBody)
            .map(|(text, role)| (text, role))
            .collect::<Vec<_>>();
        let new_fixed = new_text
            .iter()
            .zip(new_roles)
            .filter(|(_, role)| **role != FragmentInstructionRole::RandomBody)
            .map(|(text, role)| (text, role))
            .collect::<Vec<_>>();
        if new_random.is_empty()
            || new_random.len() >= old_random.len()
            || old_random.get(..new_random.len()) != Some(new_random.as_slice())
            || old_fixed != new_fixed
        {
            return Ok(false);
        }
        let old_seal = before.seals.get(hart).ok_or_else(|| {
            failure(format!("original B1 hart {hart} has no INIT/BODY seal"))
        })?;
        let new_seal = after.seals.get(hart).ok_or_else(|| {
            failure(format!("candidate B1 hart {hart} has no INIT/BODY seal"))
        })?;
        if old_text.get(..old_seal.body_start) != new_text.get(..new_seal.body_start)
            || old_roles.get(..old_seal.body_start) != new_roles.get(..new_seal.body_start)
            || old_seal.body_start != new_seal.body_start
        {
            return Ok(false);
        }
        original_random_sites = original_random_sites.saturating_add(old_random.len());
        candidate_random_sites = candidate_random_sites.saturating_add(new_random.len());
    }
    if candidate_random_sites >= original_random_sites {
        return Ok(false);
    }

    for old in original
        .record
        .fragments
        .iter()
        .filter(|fragment| fragment.instance_id != owner_instance_id)
    {
        let Some(new) = candidate
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == old.instance_id)
        else {
            return Ok(false);
        };
        let mut old_normalized = old.clone();
        let mut new_normalized = new.clone();
        new_normalized.start_ordinals = old_normalized.start_ordinals.clone();
        if old_normalized != new_normalized {
            return Ok(false);
        }
    }
    Ok(true)
}

fn b1_private_memory_mix_access_signatures(
    fragment: &FragmentInstanceRecord,
) -> Option<(Vec<String>, Vec<String>, Vec<String>, Vec<String>, Vec<String>)> {
    let mut fixed = Vec::new();
    let mut random = Vec::new();
    let mut fixed_dynamic = Vec::new();
    let mut random_dynamic = Vec::new();
    let mut init = Vec::new();
    for hart in 0..2usize {
        let text = fragment.instruction_manifest.get(hart)?;
        let roles = fragment.instruction_roles.get(hart)?;
        let seal = fragment.seals.get(hart)?;
        if text.len() != roles.len() || seal.body_start > text.len() {
            return None;
        }
        for access in fragment
            .accesses
            .iter()
            .filter(|access| access.hart_id as usize == hart)
        {
            let instruction = text.get(access.traceable_ordinal)?;
            let role = *roles.get(access.traceable_ordinal)?;
            let signature = format!(
                "h{hart}|{role:?}|{instruction}|{}|{}|{}|{}|{}",
                access.object_id,
                access.byte_offset,
                access.width_bytes,
                access.write,
                access.poll,
            ) + &format!("|{}", access.invariant);
            if access.traceable_ordinal < seal.body_start {
                init.push(signature.clone());
            }
            if role == FragmentInstructionRole::RandomBody {
                random.push((hart, access.local_order, signature));
            } else {
                fixed.push((hart, access.local_order, signature.clone()));
            }
        }
        for access in fragment
            .dynamic_accesses
            .iter()
            .filter(|access| access.hart_id as usize == hart)
        {
            let instruction = text.get(access.traceable_ordinal)?;
            let role = *roles.get(access.traceable_ordinal)?;
            let signature = format!(
                "h{hart}|{role:?}|{instruction}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                access.object_id,
                access.base_register,
                access.displacement,
                access.width_bytes,
                access.write,
                access.poll,
                access.address_minimum_offset,
                access.address_maximum_offset,
                access.address_step_bytes,
                access.ownership_start,
                access.ownership_end,
            ) + &format!("|{}", access.invariant);
            if access.traceable_ordinal < seal.body_start {
                init.push(signature.clone());
            }
            if role == FragmentInstructionRole::RandomBody {
                random_dynamic.push((hart, access.local_order, signature));
            } else {
                fixed_dynamic.push((hart, access.local_order, signature));
            }
        }
    }
    fixed.sort();
    random.sort();
    fixed_dynamic.sort();
    random_dynamic.sort();
    init.sort();
    Some((
        fixed.into_iter().map(|(_, _, signature)| signature).collect(),
        random.into_iter().map(|(_, _, signature)| signature).collect(),
        fixed_dynamic
            .into_iter()
            .map(|(_, _, signature)| signature)
            .collect(),
        random_dynamic
            .into_iter()
            .map(|(_, _, signature)| signature)
            .collect(),
        init,
    ))
}

fn owner_random_body_fragment_identities_match(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
) -> bool {
    original.record.fragments.len() == candidate.record.fragments.len()
        && original
            .record
            .fragments
            .iter()
            .zip(&candidate.record.fragments)
            .all(|(old, new)| {
                old.instance_id == new.instance_id
                    && old.order_index == new.order_index
                    && old.kind == new.kind
                    && old.variant == new.variant
            })
}

/// Reduce a focused ALU producer/consumer chain while preserving its exact
/// target and the caller's failure predicate.
///
/// This entry point is for requests with `focus_alu_opcode` set. It lowers the
/// randomized BODY budget using the same validated request recomposition as
/// [`reduce_fragment_body_budget_preserving_failure`], then checks the
/// materialized Scene/Slot dependency component around each focused target.
/// The target and every producer/consumer role present in the original
/// component must remain present. A candidate is returned only when that
/// connected component is strictly smaller; unrelated randomized work may be
/// reduced by recomposition as well, but the API does not claim per-instruction
/// deletion or per-instance isolation.
///
/// The minimum budget is left to the selected architecture- and extension-
/// aware fragment builder. For ordinary value-carrying focused ALU operations
/// this means retaining the real producer → target → consumer chain, while
/// the request's exact opcode, ISA, resources, randomization mode and scenario
/// selection remain unchanged. Source-free targets keep the builder's
/// target-followed-by-consumer form. If no strictly smaller valid chain keeps
/// failing, the original program is returned.
pub fn reduce_focused_alu_chain_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    max_candidate_attempts: usize,
    failure_predicate: F,
) -> Result<FragmentAluChainReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    let Some(focused_opcode) = request.focus_alu_opcode.clone() else {
        return Err(FragmentReductionError::Validation(failure(
            "focused ALU chain reduction requires a request with focus_alu_opcode",
        )));
    };
    let original_components = focused_alu_components(program, &focused_opcode)
        .map_err(FragmentReductionError::Validation)?;
    if original_components.is_empty() {
        return Err(FragmentReductionError::Validation(failure(format!(
            "focused ALU opcode `{focused_opcode}` has no materialized producer/consumer target",
        ))));
    }
    let original_chain_site_count = original_components
        .iter()
        .map(|component| component.sites.len())
        .sum();
    let original_budget = if request.randomization == FragmentRandomization::On {
        request.body_length_range.max
    } else {
        0
    };

    let reduced = reduce_fragment_body_budget_preserving_failure(
        program,
        max_candidate_attempts,
        failure_predicate,
    )?;
    let reduced_components = focused_alu_components(&reduced.program, &focused_opcode)
        .map_err(FragmentReductionError::Validation)?;
    let contract_preserved =
        verify_focused_component_contract(&original_components, &reduced_components)
            .map_err(FragmentReductionError::Validation)?;
    let reduced_chain_site_count = reduced_components
        .iter()
        .map(|component| component.sites.len())
        .sum();

    // Body-budget recomposition is allowed to reduce other randomized work,
    // but this API specifically reports a producer/consumer-chain reduction.
    // Keep the original if the focused dependency component did not shrink.
    let (candidate, chain_site_count, reduced_budget) =
        if contract_preserved && reduced_chain_site_count < original_chain_site_count {
            (
                reduced.program,
                reduced_chain_site_count,
                reduced.reduced_budget,
            )
        } else {
            (program.clone(), original_chain_site_count, original_budget)
        };

    Ok(FragmentAluChainReductionResult {
        program: candidate,
        focused_opcode,
        original_chain_site_count,
        reduced_chain_site_count: chain_site_count,
        reduced_budget,
        candidate_attempts: reduced.candidate_attempts,
        composition_rejections: reduced.composition_rejections,
    })
}

/// Reduce one or more materialized S13/PPO12 relations while retaining the
/// complete cross-hart publication -> successful poll -> ordinary producer ->
/// dependent Z store -> designated read-back -> Data-load consumer contract.
///
/// Candidates are recomposed from the original request, sealed-program
/// validation and typed relation reconstruction run first, and only then is
/// the caller's failure predicate invoked. Unsupported/legacy S13 shapes and
/// candidates whose relation cannot be rebuilt are rejected fail-closed.
/// This is budget recomposition, not instruction deletion.
pub fn reduce_s13_ppo12_relation_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS13Ppo12ReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2 {
        return Err(FragmentReductionError::Validation(failure(
            "S13/PPO12 relation reduction requires two sealed hart streams",
        )));
    }
    let original_relations = s13_ppo12_relations(program)
        .map_err(FragmentReductionError::Validation)?;
    let original_linked_site_count = s13_linked_site_count(&original_relations);
    if original_linked_site_count == 0 {
        return Err(FragmentReductionError::Validation(failure(
            "S13/PPO12 relation reduction found no producer/consumer sites",
        )));
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let original_range = request.body_length_range;
    let randomization_active =
        request.randomization == FragmentRandomization::On && original_range.max > 0;
    let effective_original_budget = if randomization_active {
        original_range.max
    } else {
        0
    };
    if !randomization_active || max_candidate_attempts == 0 {
        return Ok(FragmentS13Ppo12ReductionResult {
            program: program.clone(),
            relation_count: original_relations.len(),
            original_linked_site_count,
            reduced_linked_site_count: original_linked_site_count,
            reduced_budget: effective_original_budget,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }

    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    // S13's randomized target exists only at a positive budget. Try the
    // smallest candidate first, but require an actual linked-site reduction
    // before asking the caller whether the failure still reproduces.
    for budget in 1..original_range.max {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.body_length_range =
            InclusiveRange::new(original_range.min.min(budget), budget);
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let candidate_relations = match s13_ppo12_relations(&candidate) {
            Ok(relations) => relations,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if !s13_relation_contract_preserved(&original_relations, &candidate_relations) {
            relation_rejections += 1;
            continue;
        }
        let reduced_linked_site_count = s13_linked_site_count(&candidate_relations);
        if reduced_linked_site_count >= original_linked_site_count {
            relation_rejections += 1;
            continue;
        }
        // A candidate reaches the fresh-pass predicate only after its sealed
        // streams and reconstructed cross-hart relation have both passed.
        if failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            return Ok(FragmentS13Ppo12ReductionResult {
                program: candidate,
                relation_count: candidate_relations.len(),
                original_linked_site_count,
                reduced_linked_site_count,
                reduced_budget: budget,
                candidate_attempts,
                composition_rejections,
                relation_rejections,
            });
        }
    }

    Ok(FragmentS13Ppo12ReductionResult {
        program: program.clone(),
        relation_count: original_relations.len(),
        original_linked_site_count,
        reduced_linked_site_count: original_linked_site_count,
        reduced_budget: effective_original_budget,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

#[derive(Clone, Debug, Deserialize)]
struct S13Ppo12RelationEvidence {
    slot_id: String,
    producer_first_ordinal: usize,
    producer_end_ordinal: usize,
    producer_step_writers: Vec<usize>,
    producer_mnemonics: Vec<String>,
    poll_source_register: u8,
    poll_source_load_ordinal: usize,
    xor_fold_ordinal: usize,
    poll_fold_ordinal: usize,
    dependency_join_ordinal: usize,
    constant_one_fold_ordinal: usize,
    dependent_store_ordinal: usize,
    z_readback_ordinal: usize,
    z_read_sources: Vec<S13Ppo12ByteSourceEvidence>,
    data_load_ordinal: usize,
    consumer_writers: Vec<usize>,
}

#[derive(Clone, Debug, Deserialize)]
struct S13Ppo12ByteSourceEvidence {
    byte_offset: u64,
    store_ordinal: usize,
    store_byte_index: u8,
    data_register: u8,
    data_register_version: u64,
    deterministic: bool,
    certain: bool,
}

fn s13_ppo12_relations(
    program: &ComposedFragmentProgram,
) -> Result<BTreeMap<u64, S13Ppo12RelationEvidence>, FragmentValidationError> {
    let mut found_scene = false;
    let mut relations = BTreeMap::new();
    for fragment in &program.record.fragments {
        if fragment.kind != FragmentKind::OrderedShared || fragment.variant != "ppo12" {
            continue;
        }
        found_scene = true;
        let scene_json = fragment.scene_ir_json.as_deref().ok_or_else(|| {
            failure(format!(
                "S13/PPO12 relation metadata is absent for instance {}",
                fragment.instance_id
            ))
        })?;
        let scene: serde_json::Value = serde_json::from_str(scene_json).map_err(|error| {
            failure(format!(
                "S13/PPO12 relation metadata is invalid for instance {}: {error}",
                fragment.instance_id
            ))
        })?;
        let raw_relation = scene
            .get("s13_ppo12_dependent_store_chain")
            .filter(|value| !value.is_null())
            .ok_or_else(|| {
                failure(format!(
                    "S13/PPO12 instance {} has no supported typed producer/consumer relation",
                    fragment.instance_id
                ))
            })?;
        let relation: S13Ppo12RelationEvidence =
            serde_json::from_value(raw_relation.clone()).map_err(|error| {
                failure(format!(
                    "S13/PPO12 typed relation is malformed for instance {}: {error}",
                    fragment.instance_id
                ))
            })?;
        validate_s13_relation_shape(&relation).map_err(|error| {
            failure(format!(
                "S13/PPO12 typed relation is invalid for instance {}: {error}",
                fragment.instance_id
            ))
        })?;
        if relations.insert(fragment.instance_id, relation).is_some() {
            return Err(failure(format!(
                "S13/PPO12 relation repeats instance id {}",
                fragment.instance_id
            )));
        }
    }
    if !found_scene || relations.is_empty() {
        return Err(failure(
            "request has no supported materialized S13/PPO12 multi-hart relation",
        ));
    }
    Ok(relations)
}

fn validate_s13_relation_shape(
    relation: &S13Ppo12RelationEvidence,
) -> Result<(), &'static str> {
    if relation.slot_id != "s13-ppo12-producer-fold" {
        return Err("unexpected relation slot id");
    }
    if relation.producer_step_writers.is_empty()
        || relation.producer_step_writers.len() != relation.producer_mnemonics.len()
        || relation.consumer_writers.is_empty()
    {
        return Err("producer or consumer chain is empty or malformed");
    }
    if relation.producer_step_writers.first().copied() != Some(relation.producer_first_ordinal)
        || relation
            .producer_step_writers
            .last()
            .copied()
            .and_then(|ordinal| ordinal.checked_add(1))
            != Some(relation.producer_end_ordinal)
        || relation.producer_step_writers.windows(2).any(|pair| {
            pair[0].checked_add(1) != Some(pair[1])
        })
    {
        return Err("producer step ordinals do not form the sealed producer span");
    }
    if relation.poll_source_load_ordinal >= relation.producer_first_ordinal
        || relation.producer_end_ordinal != relation.xor_fold_ordinal
        || relation.xor_fold_ordinal.checked_add(1) != Some(relation.poll_fold_ordinal)
        || relation.poll_fold_ordinal.checked_add(1) != Some(relation.dependency_join_ordinal)
        || relation.dependency_join_ordinal.checked_add(1)
            != Some(relation.constant_one_fold_ordinal)
        || relation.constant_one_fold_ordinal.checked_add(1)
            != Some(relation.dependent_store_ordinal)
        || relation.dependent_store_ordinal.checked_add(1) != Some(relation.z_readback_ordinal)
        || relation.z_readback_ordinal >= relation.data_load_ordinal
        || relation.consumer_writers[0] <= relation.data_load_ordinal
        || relation.consumer_writers.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return Err("poll, producer, fold, store, read-back, and consumer order changed");
    }
    if relation.z_read_sources.len() != 4 {
        return Err("designated Z read-back does not cover four bytes");
    }
    let first_byte = relation.z_read_sources[0].byte_offset;
    let data_register = relation.z_read_sources[0].data_register;
    let data_version = relation.z_read_sources[0].data_register_version;
    for (index, source) in relation.z_read_sources.iter().enumerate() {
        if source.byte_offset != first_byte.checked_add(index as u64).ok_or("Z byte offset overflows")?
            || source.store_ordinal != relation.dependent_store_ordinal
            || source.store_byte_index != index as u8
            || source.data_register != data_register
            || source.data_register_version != data_version
            || !source.deterministic
            || !source.certain
        {
            return Err("Z read-back byte provenance is not the designated deterministic store");
        }
    }
    Ok(())
}

fn s13_linked_site_count(relations: &BTreeMap<u64, S13Ppo12RelationEvidence>) -> usize {
    relations
        .values()
        .map(|relation| relation.producer_step_writers.len() + relation.consumer_writers.len())
        .sum()
}

fn s13_relation_contract_preserved(
    original: &BTreeMap<u64, S13Ppo12RelationEvidence>,
    candidate: &BTreeMap<u64, S13Ppo12RelationEvidence>,
) -> bool {
    if original.len() != candidate.len() {
        return false;
    }
    original.iter().all(|(instance_id, before)| {
        let Some(after) = candidate.get(instance_id) else {
            return false;
        };
        if validate_s13_relation_shape(after).is_err()
            || after.poll_source_register != before.poll_source_register
            || after.producer_step_writers.len() > before.producer_step_writers.len()
            || after.consumer_writers.len() > before.consumer_writers.len()
            || after.z_read_sources.len() != before.z_read_sources.len()
        {
            return false;
        }
        before
            .z_read_sources
            .iter()
            .zip(&after.z_read_sources)
            .all(|(old, new)| {
                old.byte_offset == new.byte_offset
                    && old.store_byte_index == new.store_byte_index
                    && old.data_register == new.data_register
                    && old.data_register_version == new.data_register_version
                    && new.store_ordinal == after.dependent_store_ordinal
                    && new.deterministic
                    && new.certain
            })
    })
}

/// Recompose a request at lower BODY budgets while retaining the materialized
/// S16 producer -> guaranteed CAS -> returned old-value consumer -> memory
/// readback consumer relation on both harts. Every candidate is rebuilt and
/// passed through the normal sealed-program validator before its persisted
/// relation is considered or the failure predicate is called. This is a
/// request-wide budget reducer, not raw instruction deletion.
pub fn reduce_s16_cas_relation_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS16CasRelationReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2 {
        return Err(FragmentReductionError::Validation(failure(
            "S16 CAS relation reduction requires two sealed hart streams",
        )));
    }
    let original_relations = s16_cas_payload_relations(program)
        .map_err(FragmentReductionError::Validation)?;
    let original_linked_site_count = s16_linked_site_count(&original_relations)
        .ok_or_else(|| {
            FragmentReductionError::Validation(failure(
                "S16 CAS relation site count overflows its host representation",
            ))
        })?;
    if original_linked_site_count == 0 {
        return Err(FragmentReductionError::Validation(failure(
            "S16 CAS relation reduction found no producer/consumer sites",
        )));
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let original_range = request.body_length_range;
    let randomization_active =
        request.randomization == FragmentRandomization::On && original_range.max > 0;
    let effective_original_budget = if randomization_active {
        original_range.max
    } else {
        0
    };
    if !randomization_active || max_candidate_attempts == 0 {
        return Ok(FragmentS16CasRelationReductionResult {
            program: program.clone(),
            relation_count: original_relations.len(),
            original_linked_site_count,
            reduced_linked_site_count: original_linked_site_count,
            reduced_budget: effective_original_budget,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }

    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    // The V16 S16 relation is emitted only for a positive budget. Start at
    // one, validate the complete CAS/readback chain, and require a strict
    // linked-site reduction before evaluating the caller's predicate.
    for budget in 1..original_range.max {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.body_length_range =
            InclusiveRange::new(original_range.min.min(budget), budget);
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let candidate_relations = match s16_cas_payload_relations(&candidate) {
            Ok(relations) => relations,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if !s16_cas_relation_contract_preserved(&original_relations, &candidate_relations) {
            relation_rejections += 1;
            continue;
        }
        let Some(reduced_linked_site_count) = s16_linked_site_count(&candidate_relations) else {
            relation_rejections += 1;
            continue;
        };
        if reduced_linked_site_count >= original_linked_site_count {
            relation_rejections += 1;
            continue;
        }
        if failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            return Ok(FragmentS16CasRelationReductionResult {
                program: candidate,
                relation_count: candidate_relations.len(),
                original_linked_site_count,
                reduced_linked_site_count,
                reduced_budget: budget,
                candidate_attempts,
                composition_rejections,
                relation_rejections,
            });
        }
    }

    Ok(FragmentS16CasRelationReductionResult {
        program: program.clone(),
        relation_count: original_relations.len(),
        original_linked_site_count,
        reduced_linked_site_count: original_linked_site_count,
        reduced_budget: effective_original_budget,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

/// Recompose only V28's S15 auxiliary BODY budget while preserving every
/// selected fragment's fixed retry/readback core. The request BODY range and
/// every other request field remain unchanged; candidates without the typed
/// V28 Scene spans are rejected, including legacy descriptors that merely
/// deserialize the new request field to its zero default.
pub fn reduce_s15_lrsc_auxiliary_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS15LrscAuxiliaryReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2 {
        return Err(FragmentReductionError::Validation(failure(
            "S15 LR/SC auxiliary reduction requires two sealed hart streams",
        )));
    }
    if !request.rng_scheme.uses_isolated_v28_behavior()
        || request.randomization != FragmentRandomization::On
        || request.body_length_range.max == 0
        || request.lrsc_auxiliary_body_budget == 0
    {
        return Err(FragmentReductionError::Validation(failure(
            "S15 auxiliary reduction requires an active V28 request with a positive typed auxiliary budget",
        )));
    }

    let original_relations = s15_lrsc_auxiliary_relations(program, &request)
        .map_err(FragmentReductionError::Validation)?;
    let Some(owner_relation) = original_relations.get(&owner_instance_id) else {
        return Err(FragmentReductionError::Validation(failure(
            "S15 auxiliary reduction owner has no typed retry/readback and prelude/consumer evidence",
        )));
    };
    if owner_relation.linked_random_site_count() == 0 {
        return Err(FragmentReductionError::Validation(failure(
            "S15 auxiliary reduction owner has no linked RandomBody sites",
        )));
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let original_budget = request.lrsc_auxiliary_body_budget;
    if max_candidate_attempts == 0 || original_budget <= 1 {
        return Ok(FragmentS15LrscAuxiliaryReductionResult {
            program: program.clone(),
            owner_instance_id,
            original_auxiliary_budget: original_budget,
            reduced_auxiliary_budget: original_budget,
            protected_retry_unit_count: owner_relation.retry_unit_count,
            original_linked_site_count: owner_relation.linked_random_site_count(),
            reduced_linked_site_count: owner_relation.linked_random_site_count(),
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }

    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for auxiliary_budget in 1..original_budget {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.lrsc_auxiliary_body_budget = auxiliary_budget;
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let candidate_request_record: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(candidate_request) => candidate_request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if candidate_request_record != candidate_request {
            relation_rejections += 1;
            continue;
        }
        let candidate_relations = match s15_lrsc_auxiliary_relations(&candidate, &candidate_request)
        {
            Ok(relations) => relations,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if !s15_lrsc_auxiliary_relation_contract_preserved(
            &original_relations,
            &candidate_relations,
            owner_instance_id,
        ) {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        let reduced_owner = candidate_relations
            .get(&owner_instance_id)
            .expect("the relation contract checked the S15 owner");
        return Ok(FragmentS15LrscAuxiliaryReductionResult {
            program: candidate,
            owner_instance_id,
            original_auxiliary_budget: original_budget,
            reduced_auxiliary_budget: auxiliary_budget,
            protected_retry_unit_count: owner_relation.retry_unit_count,
            original_linked_site_count: owner_relation.linked_random_site_count(),
            reduced_linked_site_count: reduced_owner.linked_random_site_count(),
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }

    Ok(FragmentS15LrscAuxiliaryReductionResult {
        program: program.clone(),
        owner_instance_id,
        original_auxiliary_budget: original_budget,
        reduced_auxiliary_budget: original_budget,
        protected_retry_unit_count: owner_relation.retry_unit_count,
        original_linked_site_count: owner_relation.linked_random_site_count(),
        reduced_linked_site_count: owner_relation.linked_random_site_count(),
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

#[derive(Clone, Debug, Deserialize)]
struct S15SceneSpanEvidence {
    scene_ir_schema_version: u32,
    #[serde(default)]
    emitter_spans: Vec<S15EmitterSpanEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct S15EmitterSpanEvidence {
    slot_id: String,
    hart_id: u32,
    first_ordinal: usize,
    end_ordinal: usize,
    traceable_instruction_count: usize,
    body_instruction_count: usize,
    random_body_instruction_count: usize,
    required_step_instruction_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct S15LrscAuxiliaryRelationEvidence {
    body_length: usize,
    auxiliary_budget: usize,
    retry_unit_count: usize,
    retry_units_by_hart: Vec<Vec<(u64, u8, u8, u8, u8)>>,
    readbacks_by_hart: Vec<Vec<(u64, u8)>>,
    prelude_random_sites_by_hart: Vec<usize>,
    consumer_random_sites_by_hart: Vec<usize>,
}

impl S15LrscAuxiliaryRelationEvidence {
    fn checked_linked_random_site_count(&self) -> Option<usize> {
        self.prelude_random_sites_by_hart
            .iter()
            .zip(&self.consumer_random_sites_by_hart)
            .try_fold(0usize, |total, (prelude, consumer)| {
                total.checked_add(*prelude)?.checked_add(*consumer)
            })
    }
}

impl S15LrscAuxiliaryRelationEvidence {
    fn retry_unit_count(&self) -> usize {
        self.retry_units_by_hart.first().map_or(0, Vec::len)
    }

    fn linked_random_site_count(&self) -> usize {
        self.checked_linked_random_site_count().unwrap_or(usize::MAX)
    }
}

fn s15_lrsc_auxiliary_relations(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
) -> Result<BTreeMap<u64, S15LrscAuxiliaryRelationEvidence>, FragmentValidationError> {
    let mut relations = BTreeMap::new();
    for fragment in &program.record.fragments {
        if fragment.kind != FragmentKind::PrivateMem || fragment.variant != "lr-sc-retry" {
            continue;
        }
        let descriptor: FragmentSpec = serde_json::from_str(&fragment.descriptor_json).map_err(
            |error| {
                failure(format!(
                    "S15 instance {} descriptor is invalid: {error}",
                    fragment.instance_id
                ))
            },
        )?;
        if descriptor.instance_id != fragment.instance_id
            || descriptor.kind != fragment.kind
            || descriptor.variant != fragment.variant
            || descriptor.rng_scheme != request.rng_scheme
            || descriptor.body_length != fragment.body_length
            || descriptor.lrsc_auxiliary_body_budget != request.lrsc_auxiliary_body_budget
        {
            return Err(failure(format!(
                "S15 instance {} descriptor does not bind the request's V28 auxiliary budget and fixed BODY length",
                fragment.instance_id
            )));
        }
        let scene_json = fragment.scene_ir_json.as_deref().ok_or_else(|| {
            failure(format!(
                "S15 instance {} has no typed Scene span evidence",
                fragment.instance_id
            ))
        })?;
        let scene: S15SceneSpanEvidence = serde_json::from_str(scene_json).map_err(|error| {
            failure(format!(
                "S15 instance {} Scene span evidence is invalid: {error}",
                fragment.instance_id
            ))
        })?;
        if scene.scene_ir_schema_version < 22 {
            return Err(failure(format!(
                "S15 instance {} predates typed emitter-span evidence",
                fragment.instance_id
            )));
        }
        if fragment.seals.len() != 2
            || fragment.instruction_roles.len() != 2
            || fragment.retries.is_empty()
        {
            return Err(failure(format!(
                "S15 instance {} has incomplete sealed retry evidence",
                fragment.instance_id
            )));
        }

        let mut retry_units_by_hart = Vec::with_capacity(2);
        let mut readbacks_by_hart = Vec::with_capacity(2);
        let mut prelude_random_sites_by_hart = Vec::with_capacity(2);
        let mut consumer_random_sites_by_hart = Vec::with_capacity(2);
        let expected_retry_units = descriptor.body_length.max(1);
        for hart in 0..2u32 {
            let seal = fragment.seals.get(hart as usize).ok_or_else(|| {
                failure(format!("S15 instance {} is missing h{hart} seal", fragment.instance_id))
            })?;
            let roles = &fragment.instruction_roles[hart as usize];
            if seal.body_start >= seal.body_end || seal.body_end > roles.len() {
                return Err(failure(format!(
                    "S15 instance {} h{hart} has malformed sealed BODY boundaries",
                    fragment.instance_id
                )));
            }

            let mut retry_units = fragment
                .retries
                .iter()
                .filter(|retry| retry.hart_id == hart)
                .map(|retry| {
                    if retry.lr_ordinal < seal.body_start
                        || retry.exit_ordinal > seal.body_end
                        || retry.sc_ordinal != retry.lr_ordinal + 1
                        || retry.branch_ordinal != retry.sc_ordinal + 1
                        || retry.exit_ordinal != retry.branch_ordinal + 1
                        || roles.get(retry.lr_ordinal)
                            != Some(&FragmentInstructionRole::Retry)
                        || roles.get(retry.sc_ordinal)
                            != Some(&FragmentInstructionRole::Retry)
                        || roles.get(retry.branch_ordinal)
                            != Some(&FragmentInstructionRole::Retry)
                    {
                        return Err(failure(format!(
                            "S15 instance {} h{hart} has malformed protected LR/SC retry-unit evidence",
                            fragment.instance_id
                        )));
                    }
                    Ok((
                        retry.byte_offset,
                        retry.width_bytes,
                        retry.old_register,
                        retry.status_register,
                        retry.new_value_register,
                    ))
                })
                .collect::<Result<Vec<_>, FragmentValidationError>>()?;
            if retry_units.len() != expected_retry_units {
                return Err(failure(format!(
                    "S15 instance {} h{hart} has {} retry units, expected {expected_retry_units}",
                    fragment.instance_id,
                    retry_units.len()
                )));
            }
            retry_units.sort_unstable();
            retry_units_by_hart.push(retry_units);

            let readbacks = fragment
                .accesses
                .iter()
                .filter(|access| {
                    access.hart_id == hart
                        && !access.write
                        && !access.poll
                        && access.traceable_ordinal >= seal.body_start
                        && access.traceable_ordinal < seal.body_end
                        && roles.get(access.traceable_ordinal)
                            == Some(&FragmentInstructionRole::RequiredStep)
                })
                .collect::<Vec<_>>();
            if readbacks.len() != expected_retry_units {
                return Err(failure(format!(
                    "S15 instance {} h{hart} has {} required readbacks, expected {expected_retry_units}",
                    fragment.instance_id,
                    readbacks.len()
                )));
            }
            let mut readback_shapes = readbacks
                .iter()
                .map(|readback| (readback.byte_offset, readback.width_bytes))
                .collect::<Vec<_>>();
            readback_shapes.sort_unstable();
            let mut retry_access_shapes = fragment
                .retries
                .iter()
                .filter(|retry| retry.hart_id == hart)
                .map(|retry| (retry.byte_offset, retry.width_bytes))
                .collect::<Vec<_>>();
            retry_access_shapes.sort_unstable();
            if readback_shapes != retry_access_shapes {
                return Err(failure(format!(
                    "S15 instance {} h{hart} readbacks do not cover the same protected words and widths as the retry units",
                    fragment.instance_id
                )));
            }
            readbacks_by_hart.push(readback_shapes);

            let find_one_span = |slot_id: &str| -> Result<&S15EmitterSpanEvidence, FragmentValidationError> {
                let spans = scene
                    .emitter_spans
                    .iter()
                    .filter(|span| span.slot_id == slot_id && span.hart_id == hart)
                    .collect::<Vec<_>>();
                if spans.len() != 1 {
                    return Err(failure(format!(
                        "S15 instance {} h{hart} needs one typed `{slot_id}` span, found {}",
                        fragment.instance_id,
                        spans.len()
                    )));
                }
                let span = spans[0];
                if span.first_ordinal > span.end_ordinal
                    || span.end_ordinal > seal.body_end
                    || span.traceable_instruction_count != span.end_ordinal - span.first_ordinal
                    || span.body_instruction_count != span.traceable_instruction_count
                {
                    return Err(failure(format!(
                        "S15 instance {} h{hart} has malformed `{slot_id}` ordinal evidence",
                        fragment.instance_id
                    )));
                }
                Ok(span)
            };
            let prelude = find_one_span("s15-lrsc-aux-prelude")?;
            let consumer = find_one_span("s15-lrsc-aux-consumer")?;
            let expected_auxiliary_sites = request.lrsc_auxiliary_body_budget;
            if prelude.random_body_instruction_count < expected_auxiliary_sites
                || prelude.required_step_instruction_count != 2
                || prelude.traceable_instruction_count
                    != prelude.random_body_instruction_count + 2
                || consumer.random_body_instruction_count != expected_auxiliary_sites
                || consumer.required_step_instruction_count != 0
                || consumer.traceable_instruction_count != expected_auxiliary_sites
            {
                return Err(failure(format!(
                    "S15 instance {} h{hart} typed prelude/consumer spans do not match auxiliary budget {expected_auxiliary_sites}",
                    fragment.instance_id
                )));
            }
            prelude_random_sites_by_hart.push(prelude.random_body_instruction_count);
            consumer_random_sites_by_hart.push(consumer.random_body_instruction_count);
        }
        if retry_units_by_hart[0].len() != retry_units_by_hart[1].len()
            || readbacks_by_hart[0].len() != readbacks_by_hart[1].len()
        {
            return Err(failure(format!(
                "S15 instance {} paired harts have different protected retry/readback unit counts",
                fragment.instance_id
            )));
        }
        let relation = S15LrscAuxiliaryRelationEvidence {
            body_length: descriptor.body_length,
            auxiliary_budget: descriptor.lrsc_auxiliary_body_budget,
            retry_unit_count: expected_retry_units,
            retry_units_by_hart,
            readbacks_by_hart,
            prelude_random_sites_by_hart,
            consumer_random_sites_by_hart,
        };
        if relation.checked_linked_random_site_count().is_none()
            || relations.insert(fragment.instance_id, relation).is_some()
        {
            return Err(failure(format!(
                "S15 instance {} has an overflowing or duplicate typed auxiliary relation",
                fragment.instance_id
            )));
        }
    }
    if relations.is_empty() {
        return Err(failure(
            "request has no V28 S15 LR/SC auxiliary relation with typed Scene spans",
        ));
    }
    Ok(relations)
}

fn s15_lrsc_auxiliary_relation_contract_preserved(
    original: &BTreeMap<u64, S15LrscAuxiliaryRelationEvidence>,
    candidate: &BTreeMap<u64, S15LrscAuxiliaryRelationEvidence>,
    owner_instance_id: u64,
) -> bool {
    if original.len() != candidate.len()
        || !original.contains_key(&owner_instance_id)
        || original.keys().ne(candidate.keys())
    {
        return false;
    }
    original.iter().all(|(instance_id, old)| {
        let Some(new) = candidate.get(instance_id) else {
            return false;
        };
        let Some(old_linked_sites) = old.checked_linked_random_site_count() else {
            return false;
        };
        let Some(new_linked_sites) = new.checked_linked_random_site_count() else {
            return false;
        };
        old.body_length == new.body_length
            && old.retry_unit_count == new.retry_unit_count
            && old.retry_units_by_hart == new.retry_units_by_hart
            && old.readbacks_by_hart == new.readbacks_by_hart
            && new.auxiliary_budget < old.auxiliary_budget
            && new_linked_sites < old_linked_sites
    })
}

/// Independently check that a recomposed S15 candidate changed only the V28
/// auxiliary request field, kept all selected fragment identities and fixed
/// retry/readback units, and strictly reduced the owner's typed prelude and
/// consumer RandomBody sites. Missing/legacy Scene span evidence is rejected.
pub fn s15_lrsc_auxiliary_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest =
        serde_json::from_str(&original.record.generator_request).map_err(|error| {
            failure(format!("persisted original fragment request is invalid: {error}"))
        })?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate fragment request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let mut expected_candidate_request = original_request.clone();
    expected_candidate_request.lrsc_auxiliary_body_budget =
        candidate_request.lrsc_auxiliary_body_budget;
    if expected_candidate_request != candidate_request
        || candidate_request.rng_scheme != original_request.rng_scheme
        || !candidate_request.rng_scheme.uses_isolated_v28_behavior()
        || candidate_request.lrsc_auxiliary_body_budget
            >= original_request.lrsc_auxiliary_body_budget
        || original.harts.len() != 2
        || candidate.harts.len() != 2
    {
        return Ok(false);
    }
    let original_relations = s15_lrsc_auxiliary_relations(original, &original_request)?;
    let candidate_relations = s15_lrsc_auxiliary_relations(candidate, &candidate_request)?;
    Ok(s15_lrsc_auxiliary_relation_contract_preserved(
        &original_relations,
        &candidate_relations,
        owner_instance_id,
    ))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct S15RetryAccessShape {
    object_id: String,
    byte_offset: u64,
    width_bytes: u8,
    write: bool,
    poll: bool,
    invariant: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct S15RetryUnitEvidence {
    byte_offset: u64,
    width_bytes: u8,
    old_register: u8,
    status_register: u8,
    new_value_register: u8,
    instructions: Vec<String>,
    lr_access: S15RetryAccessShape,
    sc_access: S15RetryAccessShape,
    readback_access: S15RetryAccessShape,
}

#[derive(Clone, Debug, Deserialize)]
struct S15RetryDataflowSiteEvidence {
    hart_id: u32,
    ordinal: usize,
    roles: Vec<String>,
    #[serde(default)]
    related_sites: Vec<S15RetryDataflowRefEvidence>,
    #[serde(default)]
    stage_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S15RetryDataflowRefEvidence {
    hart_id: u32,
    ordinal: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct S15LrscRetryRelationEvidence {
    body_length: usize,
    auxiliary_budget: usize,
    units_by_hart: Vec<Vec<S15RetryUnitEvidence>>,
    prelude_instructions_by_hart: Vec<Vec<String>>,
    consumer_instructions_by_hart: Vec<Vec<String>>,
    fixed_accesses_by_hart: Vec<Vec<S15RetryAccessShape>>,
    readback_consumer_edge_by_hart: Vec<bool>,
}

fn s15_manifest_line_is_traceable(line: &str) -> bool {
    let line = line.trim();
    !line.is_empty()
        && !line.starts_with('.')
        && !line.ends_with(':')
        && !line.starts_with('#')
        && !line.starts_with("//")
        && !line.starts_with(';')
}

fn s15_access_shape(
    access: &riscv_instruction_types::FragmentAccessRecord,
) -> S15RetryAccessShape {
    S15RetryAccessShape {
        object_id: access.object_id.clone(),
        byte_offset: access.byte_offset,
        width_bytes: access.width_bytes,
        write: access.write,
        poll: access.poll,
        invariant: access.invariant,
    }
}

fn s15_span_instructions(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    hart: u32,
    span: &S15EmitterSpanEvidence,
) -> Result<Vec<String>, FragmentValidationError> {
    let manifest = fragment
        .instruction_manifest
        .get(hart as usize)
        .ok_or_else(|| failure(format!("S15 h{hart} is missing its instruction manifest")))?;
    let traceable = manifest
        .iter()
        .filter(|line| s15_manifest_line_is_traceable(line))
        .collect::<Vec<_>>();
    if span.first_ordinal > span.end_ordinal || span.end_ordinal > traceable.len() {
        return Err(failure(format!("S15 h{hart} has an out-of-range emitter span")));
    }
    Ok(traceable[span.first_ordinal..span.end_ordinal]
        .iter()
        .map(|line| (*line).clone())
        .collect())
}

fn s15_lrsc_retry_relations(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
) -> Result<BTreeMap<u64, S15LrscRetryRelationEvidence>, FragmentValidationError> {
    let mut relations = BTreeMap::new();
    for fragment in &program.record.fragments {
        if fragment.kind != FragmentKind::PrivateMem || fragment.variant != "lr-sc-retry" {
            continue;
        }
        let descriptor: FragmentSpec = serde_json::from_str(&fragment.descriptor_json).map_err(
            |error| failure(format!("S15 instance {} descriptor is invalid: {error}", fragment.instance_id)),
        )?;
        if descriptor.instance_id != fragment.instance_id
            || descriptor.kind != fragment.kind
            || descriptor.variant != fragment.variant
            || descriptor.rng_scheme != request.rng_scheme
            || descriptor.body_length != fragment.body_length
            || descriptor.lrsc_auxiliary_body_budget != request.lrsc_auxiliary_body_budget
        {
            return Err(failure(format!(
                "S15 instance {} descriptor is not bound to the request and fixed LR/SC budget",
                fragment.instance_id
            )));
        }
        let scene_value: serde_json::Value = serde_json::from_str(
            fragment.scene_ir_json.as_deref().ok_or_else(|| {
                failure(format!("S15 instance {} has no Scene evidence", fragment.instance_id))
            })?,
        )
        .map_err(|error| {
            failure(format!("S15 instance {} Scene evidence is invalid: {error}", fragment.instance_id))
        })?;
        let scene_version = scene_value
            .get("scene_ir_schema_version")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or_default();
        if scene_version < 35 {
            return Err(failure(format!(
                "S15 instance {} predates the typed retry/readback Scene contract",
                fragment.instance_id
            )));
        }
        let spans: Vec<S15EmitterSpanEvidence> = serde_json::from_value(
            scene_value
                .get("emitter_spans")
                .cloned()
                .ok_or_else(|| failure("S15 Scene omits emitter_spans"))?,
        )
        .map_err(|error| failure(format!("S15 emitter spans are malformed: {error}")))?;
        let dataflow_sites: Vec<S15RetryDataflowSiteEvidence> = serde_json::from_value(
            scene_value
                .get("dataflow_sites")
                .cloned()
                .ok_or_else(|| failure("S15 Scene omits dataflow_sites"))?,
        )
        .map_err(|error| failure(format!("S15 dataflow sites are malformed: {error}")))?;
        if fragment.seals.len() != 2
            || fragment.instruction_roles.len() != 2
            || fragment.instruction_manifest.len() != 2
            || fragment.retries.is_empty()
        {
            return Err(failure(format!(
                "S15 instance {} has incomplete paired retry evidence",
                fragment.instance_id
            )));
        }

        let mut units_by_hart = Vec::with_capacity(2);
        let mut prelude_instructions_by_hart = Vec::with_capacity(2);
        let mut consumer_instructions_by_hart = Vec::with_capacity(2);
        let mut fixed_accesses_by_hart = Vec::with_capacity(2);
        let mut readback_consumer_edge_by_hart = Vec::with_capacity(2);
        for hart in 0..2u32 {
            let seal = fragment.seals.get(hart as usize).ok_or_else(|| {
                failure(format!("S15 instance {} is missing h{hart} seal", fragment.instance_id))
            })?;
            let roles = fragment.instruction_roles.get(hart as usize).ok_or_else(|| {
                failure(format!("S15 instance {} is missing h{hart} roles", fragment.instance_id))
            })?;
            let manifest = fragment
                .instruction_manifest
                .get(hart as usize)
                .ok_or_else(|| failure(format!("S15 instance {} is missing h{hart} manifest", fragment.instance_id)))?;
            let traceable = manifest
                .iter()
                .filter(|line| s15_manifest_line_is_traceable(line))
                .collect::<Vec<_>>();
            if seal.body_start >= seal.body_end
                || seal.body_end > roles.len()
                || traceable.len() != roles.len()
            {
                return Err(failure(format!("S15 instance {} has malformed h{hart} sealed bounds", fragment.instance_id)));
            }
            let mut retries = fragment
                .retries
                .iter()
                .filter(|retry| retry.hart_id == hart)
                .collect::<Vec<_>>();
            retries.sort_by_key(|retry| retry.lr_ordinal);
            let expected_units = descriptor.body_length.max(1);
            if retries.len() != expected_units {
                return Err(failure(format!(
                    "S15 instance {} h{hart} has {} reservation units, expected {expected_units}",
                    fragment.instance_id,
                    retries.len()
                )));
            }
            let mut readbacks = fragment
                .accesses
                .iter()
                .filter(|access| {
                    access.hart_id == hart
                        && !access.write
                        && !access.poll
                        && access.traceable_ordinal >= seal.body_start
                        && access.traceable_ordinal < seal.body_end
                        && roles.get(access.traceable_ordinal)
                            == Some(&FragmentInstructionRole::RequiredStep)
                })
                .collect::<Vec<_>>();
            readbacks.sort_by_key(|access| access.traceable_ordinal);
            if readbacks.len() != expected_units {
                return Err(failure(format!(
                    "S15 instance {} h{hart} has {} required readbacks, expected {expected_units}",
                    fragment.instance_id,
                    readbacks.len()
                )));
            }
            let mut units = Vec::with_capacity(expected_units);
            let mut removed_access_ordinals = BTreeSet::new();
            for (unit_index, (retry, readback)) in retries.iter().zip(&readbacks).enumerate() {
                if retry.lr_ordinal < seal.body_start
                    || retry.exit_ordinal >= seal.body_end
                    || retry.lr_ordinal + 1 != retry.sc_ordinal
                    || retry.sc_ordinal + 1 != retry.branch_ordinal
                    || retry.branch_ordinal + 1 != retry.exit_ordinal
                    || readback.traceable_ordinal != retry.exit_ordinal + 1
                    || readback.byte_offset != retry.byte_offset
                    || readback.width_bytes != retry.width_bytes
                    || roles.get(retry.lr_ordinal) != Some(&FragmentInstructionRole::Retry)
                    || roles.get(retry.sc_ordinal) != Some(&FragmentInstructionRole::Retry)
                    || roles.get(retry.branch_ordinal) != Some(&FragmentInstructionRole::Retry)
                    || roles.get(retry.exit_ordinal) != Some(&FragmentInstructionRole::RequiredStep)
                    || roles.get(readback.traceable_ordinal)
                        != Some(&FragmentInstructionRole::RequiredStep)
                    || retries
                        .get(unit_index + 1)
                        .is_some_and(|next| readback.traceable_ordinal >= next.lr_ordinal)
                {
                    return Err(failure(format!(
                        "S15 instance {} h{hart} unit {unit_index} is not a complete adjacent LR/SC/branch/result/readback unit",
                        fragment.instance_id
                    )));
                }
                let access_at = |ordinal: usize, write: bool| {
                    let matching = fragment
                        .accesses
                        .iter()
                        .filter(|access| {
                            access.hart_id == hart
                                && access.traceable_ordinal == ordinal
                                && access.write == write
                                && !access.poll
                        })
                        .collect::<Vec<_>>();
                    (matching.len() == 1).then(|| matching[0])
                };
                let lr_access = access_at(retry.lr_ordinal, false).ok_or_else(|| {
                    failure(format!("S15 instance {} h{hart} LR access is absent or ambiguous", fragment.instance_id))
                })?;
                let sc_access = access_at(retry.sc_ordinal, true).ok_or_else(|| {
                    failure(format!("S15 instance {} h{hart} SC access is absent or ambiguous", fragment.instance_id))
                })?;
                if [lr_access, sc_access, *readback]
                    .iter()
                    .any(|access| access.byte_offset != retry.byte_offset || access.width_bytes != retry.width_bytes)
                    || lr_access.object_id != sc_access.object_id
                    || lr_access.object_id != readback.object_id
                {
                    return Err(failure(format!(
                        "S15 instance {} h{hart} unit {unit_index} changes reservation/readback object or width",
                        fragment.instance_id
                    )));
                }
                let end = readback.traceable_ordinal.checked_add(1).ok_or_else(|| {
                    failure("S15 readback ordinal overflow")
                })?;
                if end > traceable.len() {
                    return Err(failure("S15 readback unit exceeds its final instruction manifest"));
                }
                let instructions = traceable[retry.lr_ordinal..end]
                    .iter()
                    .map(|line| (*line).clone())
                    .collect();
                removed_access_ordinals.extend([
                    retry.lr_ordinal,
                    retry.sc_ordinal,
                    readback.traceable_ordinal,
                ]);
                units.push(S15RetryUnitEvidence {
                    byte_offset: retry.byte_offset,
                    width_bytes: retry.width_bytes,
                    old_register: retry.old_register,
                    status_register: retry.status_register,
                    new_value_register: retry.new_value_register,
                    instructions,
                    lr_access: s15_access_shape(lr_access),
                    sc_access: s15_access_shape(sc_access),
                    readback_access: s15_access_shape(readback),
                });
            }

            let span_for = |slot_id: &str| -> Result<Option<&S15EmitterSpanEvidence>, FragmentValidationError> {
                let matching = spans
                    .iter()
                    .filter(|span| span.slot_id == slot_id && span.hart_id == hart)
                    .collect::<Vec<_>>();
                if matching.len() > 1 {
                    return Err(failure(format!("S15 instance {} h{hart} duplicates `{slot_id}` Scene span", fragment.instance_id)));
                }
                Ok(matching.first().copied())
            };
            let prelude = span_for("s15-lrsc-aux-prelude")?;
            let consumer = span_for("s15-lrsc-aux-consumer")?;
            if (request.lrsc_auxiliary_body_budget > 0) != (prelude.is_some() && consumer.is_some())
                || prelude.is_some() != consumer.is_some()
            {
                return Err(failure(format!(
                    "S15 instance {} h{hart} auxiliary Scene spans do not match their independent budget",
                    fragment.instance_id
                )));
            }
            let (prelude_instructions, consumer_instructions, readback_consumer_edge) =
                if let (Some(prelude), Some(consumer)) = (prelude, consumer) {
                    if prelude.random_body_instruction_count < request.lrsc_auxiliary_body_budget
                        || prelude.required_step_instruction_count != 2
                        || prelude.traceable_instruction_count
                            != prelude.random_body_instruction_count + 2
                        || consumer.random_body_instruction_count != request.lrsc_auxiliary_body_budget
                        || consumer.required_step_instruction_count != 0
                        || consumer.traceable_instruction_count != request.lrsc_auxiliary_body_budget
                    {
                        return Err(failure(format!(
                            "S15 instance {} h{hart} auxiliary span counts do not match the independent budget",
                            fragment.instance_id
                        )));
                    }
                    let prelude_code = s15_span_instructions(fragment, hart, prelude)?;
                    let consumer_code = s15_span_instructions(fragment, hart, consumer)?;
                    let final_readback = readbacks.last().ok_or_else(|| failure("S15 has no final readback"))?;
                    if consumer.first_ordinal != final_readback.traceable_ordinal + 1 {
                        return Err(failure(format!(
                            "S15 instance {} h{hart} consumer span does not start after its final readback",
                            fragment.instance_id
                        )));
                    }
                    let consumer_site = dataflow_sites.iter().find(|site| {
                        site.hart_id == hart && site.ordinal == consumer.first_ordinal
                    });
                    let readback_site = dataflow_sites.iter().find(|site| {
                        site.hart_id == hart && site.ordinal == final_readback.traceable_ordinal
                    });
                    let edge = scene_version >= 36
                        && consumer_site.is_some_and(|site| {
                            site.stage_id.as_deref() == Some("s15-lrsc-readback-consumer")
                                && site.roles.iter().any(|role| role == "Consumer")
                                && site.related_sites.iter().any(|related| {
                                    related.hart_id == hart
                                        && related.ordinal == final_readback.traceable_ordinal
                                })
                        })
                        && readback_site.is_some_and(|site| {
                            site.roles.iter().any(|role| role == "Producer")
                                && site.related_sites.iter().any(|related| {
                                    related.hart_id == hart && related.ordinal == consumer.first_ordinal
                                })
                        });
                    if !edge {
                        return Err(failure(format!(
                            "S15 instance {} h{hart} Scene omits the final-readback-to-consumer dataflow edge",
                            fragment.instance_id
                        )));
                    }
                    (prelude_code, consumer_code, true)
                } else {
                    (Vec::new(), Vec::new(), false)
                };

            let mut fixed_accesses = fragment
                .accesses
                .iter()
                .filter(|access| access.hart_id == hart && !removed_access_ordinals.contains(&access.traceable_ordinal))
                .map(s15_access_shape)
                .collect::<Vec<_>>();
            fixed_accesses.sort_by(|left, right| {
                (
                    &left.object_id,
                    left.byte_offset,
                    left.width_bytes,
                    left.write,
                    left.poll,
                    left.invariant,
                )
                    .cmp(&(
                        &right.object_id,
                        right.byte_offset,
                        right.width_bytes,
                        right.write,
                        right.poll,
                        right.invariant,
                    ))
            });
            units_by_hart.push(units);
            prelude_instructions_by_hart.push(prelude_instructions);
            consumer_instructions_by_hart.push(consumer_instructions);
            fixed_accesses_by_hart.push(fixed_accesses);
            readback_consumer_edge_by_hart.push(readback_consumer_edge);
        }
        if units_by_hart[0].len() != units_by_hart[1].len() {
            return Err(failure(format!("S15 instance {} paired harts have different unit counts", fragment.instance_id)));
        }
        let evidence = S15LrscRetryRelationEvidence {
            body_length: descriptor.body_length,
            auxiliary_budget: descriptor.lrsc_auxiliary_body_budget,
            units_by_hart,
            prelude_instructions_by_hart,
            consumer_instructions_by_hart,
            fixed_accesses_by_hart,
            readback_consumer_edge_by_hart,
        };
        if relations.insert(fragment.instance_id, evidence).is_some() {
            return Err(failure(format!("duplicate S15 instance {} in sealed plan", fragment.instance_id)));
        }
    }
    if relations.is_empty() {
        return Err(failure("request has no sealed S15 LR/SC retry relation"));
    }
    Ok(relations)
}

fn s15_lrsc_retry_relation_contract_preserved(
    original: &BTreeMap<u64, S15LrscRetryRelationEvidence>,
    candidate: &BTreeMap<u64, S15LrscRetryRelationEvidence>,
    owner_instance_id: u64,
) -> bool {
    if original.len() != candidate.len()
        || !original.contains_key(&owner_instance_id)
        || original.keys().ne(candidate.keys())
    {
        return false;
    }
    original.iter().all(|(instance_id, before)| {
        let Some(after) = candidate.get(instance_id) else {
            return false;
        };
        if *instance_id != owner_instance_id {
            return before == after;
        }
        before.body_length > 1
            && after.body_length > 0
            && after.body_length < before.body_length
            && before.auxiliary_budget == after.auxiliary_budget
            && before.prelude_instructions_by_hart == after.prelude_instructions_by_hart
            && before.consumer_instructions_by_hart == after.consumer_instructions_by_hart
            && before.fixed_accesses_by_hart == after.fixed_accesses_by_hart
            && before.readback_consumer_edge_by_hart == after.readback_consumer_edge_by_hart
            && (0..2).all(|hart| {
                after.units_by_hart[hart].len() == after.body_length
                    && before.units_by_hart[hart].len() == before.body_length
                    && after.units_by_hart[hart]
                        == before.units_by_hart[hart][..after.body_length]
            })
    })
}

/// Reduce complete LR/SC-success/readback units in exactly one V28+ S15
/// instance. A candidate is composed with an explicit owner override; the
/// request-wide BODY and auxiliary budgets stay unchanged. The Scene/access/
/// dataflow evidence must prove the retained prefix before the failure
/// predicate is evaluated.
pub fn reduce_s15_lrsc_retry_units_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS15LrscRetryReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2
        || !request.rng_scheme.uses_isolated_v28_behavior()
        || request.randomization != FragmentRandomization::On
        || request.body_length_range.max == 0
        || !request.capabilities.lrsc
        || request.s15_lrsc_retry_reduction.is_some()
    {
        return Err(FragmentReductionError::Validation(failure(
            "S15 retry-unit reduction requires an unmodified V28+ two-hart LR/SC request",
        )));
    }
    let original_relations = s15_lrsc_retry_relations(program, &request)
        .map_err(FragmentReductionError::Validation)?;
    let Some(owner_relation) = original_relations.get(&owner_instance_id) else {
        return Err(FragmentReductionError::Validation(failure(
            "S15 retry-unit owner has no typed retry/readback Scene relation",
        )));
    };
    if owner_relation.body_length <= 1 {
        return Ok(FragmentS15LrscRetryReductionResult {
            program: program.clone(),
            owner_instance_id,
            original_retry_unit_count: owner_relation.body_length,
            reduced_retry_unit_count: owner_relation.body_length,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }
    let owner_fragment = program
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
        .ok_or_else(|| FragmentReductionError::Validation(failure("S15 owner fragment disappeared")))?;
    if owner_fragment.body_length != owner_relation.body_length {
        return Err(FragmentReductionError::Validation(failure(
            "S15 owner descriptor and retry relation have different body lengths",
        )));
    }
    let mut original_request = request.clone();
    original_request.s15_lrsc_retry_reduction = None;
    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for body_length in 1..owner_relation.body_length {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = original_request.clone();
        candidate_request.s15_lrsc_retry_reduction = Some(S15LrscRetryReductionOverride {
            owner_instance_id,
            original_body_length: owner_relation.body_length,
            body_length,
        });
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let candidate_request_record: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(candidate_request) => candidate_request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if candidate_request_record != candidate_request {
            relation_rejections += 1;
            continue;
        }
        let candidate_relations = match s15_lrsc_retry_relations(&candidate, &candidate_request) {
            Ok(relations) => relations,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        let candidate_owner = candidate_relations.get(&owner_instance_id);
        let exact_override = S15LrscRetryReductionOverride {
            owner_instance_id,
            original_body_length: owner_relation.body_length,
            body_length,
        };
        let mut expected_request = original_request.clone();
        expected_request.s15_lrsc_retry_reduction = Some(exact_override);
        if candidate_request != expected_request
            || candidate_owner.is_none_or(|owner| owner.body_length != body_length)
            || !s15_lrsc_retry_relation_contract_preserved(
                &original_relations,
                &candidate_relations,
                owner_instance_id,
            )
        {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        return Ok(FragmentS15LrscRetryReductionResult {
            program: candidate,
            owner_instance_id,
            original_retry_unit_count: owner_relation.body_length,
            reduced_retry_unit_count: body_length,
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }
    Ok(FragmentS15LrscRetryReductionResult {
        program: program.clone(),
        owner_instance_id,
        original_retry_unit_count: owner_relation.body_length,
        reduced_retry_unit_count: owner_relation.body_length,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

/// Independently check that a recomposed S15 retry-unit candidate changes
/// only the owner-local retry-count override and preserves the complete
/// successful-unit prefix, auxiliary slots, fixed accesses, and readback
/// consumer relation.
pub fn s15_lrsc_retry_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest =
        serde_json::from_str(&original.record.generator_request).map_err(|error| {
            failure(format!("persisted original fragment request is invalid: {error}"))
        })?;
    let candidate_request: FragmentProgramRequest =
        serde_json::from_str(&candidate.record.generator_request).map_err(|error| {
            failure(format!("persisted candidate fragment request is invalid: {error}"))
        })?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    if original.harts.len() != 2
        || candidate.harts.len() != 2
        || original_request.s15_lrsc_retry_reduction.is_some()
        || !original_request.rng_scheme.uses_isolated_v28_behavior()
        || original_request.randomization != FragmentRandomization::On
        || !original_request.capabilities.lrsc
    {
        return Ok(false);
    }
    let Some(override_record) = candidate_request.s15_lrsc_retry_reduction else {
        return Ok(false);
    };
    if override_record.owner_instance_id != owner_instance_id {
        return Ok(false);
    }
    let mut expected_candidate_request = original_request.clone();
    expected_candidate_request.s15_lrsc_retry_reduction = Some(override_record);
    if candidate_request != expected_candidate_request {
        return Ok(false);
    }

    let original_relations = s15_lrsc_retry_relations(original, &original_request)?;
    let candidate_relations = s15_lrsc_retry_relations(candidate, &candidate_request)?;
    let Some(original_owner) = original_relations.get(&owner_instance_id) else {
        return Ok(false);
    };
    let Some(candidate_owner) = candidate_relations.get(&owner_instance_id) else {
        return Ok(false);
    };
    if override_record.original_body_length != original_owner.body_length
        || override_record.body_length != candidate_owner.body_length
        || override_record.body_length >= original_owner.body_length
    {
        return Ok(false);
    }
    Ok(s15_lrsc_retry_relation_contract_preserved(
        &original_relations,
        &candidate_relations,
        owner_instance_id,
    ))
}

/// Recompose progressively smaller request BODY budgets while preserving the
/// typed V20+ S18 leaf-PTE lifecycle. The request-supported page payload
/// producer chains, PTE versions, all four protocol handoffs, both local
/// sfence lifecycles, translated loads and their first consumers, and every
/// restore-before-DONE record remain fixed. Only optional RandomBody runs may
/// shrink, and the failure-owning S18 instance must strictly shrink them.
pub fn reduce_s18_leaf_pte_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS18LeafPteReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2 {
        return Err(FragmentReductionError::Validation(failure(
            "S18 leaf-PTE reduction requires two sealed hart streams",
        )));
    }
    if !request.rng_scheme.uses_isolated_v20_or_later_behavior()
        || request.randomization != FragmentRandomization::On
        || request.body_length_range.max == 0
    {
        return Err(FragmentReductionError::Validation(failure(
            "S18 leaf-PTE reduction requires active V20+ request randomization",
        )));
    }
    let original_relations = s18_leaf_pte_relations(program, &request)
        .map_err(FragmentReductionError::Validation)?;
    let Some(owner_relation) = original_relations.get(&owner_instance_id) else {
        return Err(FragmentReductionError::Validation(failure(
            "S18 reduction owner has no schema-25 typed leaf-PTE lifecycle relation",
        )));
    };
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let original_range = request.body_length_range;
    let effective_original_budget = original_range.max;
    if max_candidate_attempts == 0 || effective_original_budget <= 4 {
        return Ok(FragmentS18LeafPteReductionResult {
            program: program.clone(),
            owner_instance_id,
            body_length_range: original_range,
            reduced_budget: effective_original_budget,
            original_linked_site_count: owner_relation.random_body_site_count,
            reduced_linked_site_count: owner_relation.random_body_site_count,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }

    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    // Four deterministic request-supported producer operations establish the
    // original/new page payloads. Lower candidate ceilings are not admitted:
    // they would rewrite that RequiredStep producer chain instead of only
    // shrinking optional RandomBody work.
    for budget in 4..original_range.max {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.body_length_range =
            InclusiveRange::new(original_range.min.min(budget), budget);
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let candidate_request_record: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(candidate_request) => candidate_request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if candidate_request_record != candidate_request {
            relation_rejections += 1;
            continue;
        }
        let candidate_relations = match s18_leaf_pte_relations(&candidate, &candidate_request) {
            Ok(relations) => relations,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if !s18_leaf_pte_relation_contract_preserved(
            &original_relations,
            &candidate_relations,
            owner_instance_id,
        ) {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        let reduced_owner = candidate_relations
            .get(&owner_instance_id)
            .expect("the S18 relation contract checked the failure owner");
        return Ok(FragmentS18LeafPteReductionResult {
            program: candidate,
            owner_instance_id,
            body_length_range: candidate_request_record.body_length_range,
            reduced_budget: budget,
            original_linked_site_count: owner_relation.random_body_site_count,
            reduced_linked_site_count: reduced_owner.random_body_site_count,
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }

    Ok(FragmentS18LeafPteReductionResult {
        program: program.clone(),
        owner_instance_id,
        body_length_range: original_range,
        reduced_budget: effective_original_budget,
        original_linked_site_count: owner_relation.random_body_site_count,
        reduced_linked_site_count: owner_relation.random_body_site_count,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S18InstructionRefEvidence {
    hart_id: u32,
    ordinal: usize,
}

#[derive(Clone, Debug, Deserialize)]
struct S18SceneEvidence {
    scene_ir_schema_version: u32,
    s18_leaf_pte_publish_relation: Option<S18LeafPteRelationEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct S18PteVersionEvidence {
    store: S18InstructionRefEvidence,
    physical_page_offset: u64,
    pte_value: u64,
}

#[derive(Clone, Debug, Deserialize)]
struct S18PayloadProducerEvidence {
    physical_page_offset: u64,
    producer_first_ordinal: usize,
    producer_end_ordinal: usize,
    producer_ordinals: Vec<usize>,
    store: S18InstructionRefEvidence,
    payload_value: u64,
}

#[derive(Clone, Debug, Deserialize)]
struct S18HandoffEvidence {
    stage_id: String,
    publication: S18InstructionRefEvidence,
    peer_wait: S18InstructionRefEvidence,
    control_offset: u64,
}

#[derive(Clone, Debug, Deserialize)]
struct S18TargetedSfenceEvidence {
    instruction: S18InstructionRefEvidence,
    virtual_address: u64,
    address_register: u8,
    follows_handoff: S18InstructionRefEvidence,
    precedes_translated_load: S18InstructionRefEvidence,
}

#[derive(Clone, Debug, Deserialize)]
struct S18TranslatedLoadEvidence {
    instruction: S18InstructionRefEvidence,
    physical_page_offset: u64,
    mapping_pte_store: S18InstructionRefEvidence,
    destination_register: u8,
    consumer: S18InstructionRefEvidence,
    consumer_mnemonic: String,
}

#[derive(Clone, Debug, Deserialize)]
struct S18LeafPteRelationEvidence {
    slot_id: String,
    initial_baseline_pte: S18PteVersionEvidence,
    replacement_pte: S18PteVersionEvidence,
    restored_baseline_pte: S18PteVersionEvidence,
    payload_producers: Vec<S18PayloadProducerEvidence>,
    protocol_handoffs: Vec<S18HandoffEvidence>,
    targeted_local_sfence: S18TargetedSfenceEvidence,
    translated_loads: Vec<S18TranslatedLoadEvidence>,
    restoration_sfences: Vec<S18InstructionRefEvidence>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum S18TraceSegment {
    Fixed(String),
    RandomBody {
        first_ordinal: usize,
        instructions: Vec<String>,
    },
}

#[derive(Clone, Debug)]
struct S18LifecycleEvidence {
    body_length: usize,
    relation: S18LeafPteRelationEvidence,
    restore_records: Vec<(u32, String, Option<u64>, Option<u64>)>,
    trace_segments_by_hart: Vec<Vec<S18TraceSegment>>,
    random_body_site_count: usize,
}

fn s18_leaf_pte_relations(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
) -> Result<BTreeMap<u64, S18LifecycleEvidence>, FragmentValidationError> {
    let mut relations = BTreeMap::new();
    for fragment in &program.record.fragments {
        if fragment.kind != FragmentKind::OrderedShared || fragment.variant != "leaf-pte-publish" {
            continue;
        }
        let descriptor: FragmentSpec = serde_json::from_str(&fragment.descriptor_json).map_err(
            |error| {
                failure(format!(
                    "S18 instance {} descriptor is invalid: {error}",
                    fragment.instance_id
                ))
            },
        )?;
        if descriptor.instance_id != fragment.instance_id
            || descriptor.kind != fragment.kind
            || descriptor.variant != fragment.variant
            || descriptor.body_length != fragment.body_length
            || descriptor.rng_scheme != request.rng_scheme
        {
            return Err(failure(format!(
                "S18 instance {} descriptor differs from its selected sealed instance",
                fragment.instance_id
            )));
        }
        let scene_json = fragment.scene_ir_json.as_deref().ok_or_else(|| {
            failure(format!(
                "S18 instance {} has no persisted Scene relation",
                fragment.instance_id
            ))
        })?;
        let scene: S18SceneEvidence = serde_json::from_str(scene_json).map_err(|error| {
            failure(format!(
                "S18 instance {} Scene relation is invalid: {error}",
                fragment.instance_id
            ))
        })?;
        if scene.scene_ir_schema_version < 25 {
            return Err(failure(format!(
                "S18 instance {} predates schema-25 leaf-PTE lifecycle evidence",
                fragment.instance_id
            )));
        }
        let relation = scene.s18_leaf_pte_publish_relation.ok_or_else(|| {
            failure(format!(
                "S18 instance {} lacks its active schema-25 leaf-PTE lifecycle relation",
                fragment.instance_id
            ))
        })?;
        if relation.slot_id != "s18-leaf-pte-translation-lifecycle"
            || relation.payload_producers.len() != 2
            || relation.protocol_handoffs.len() != 4
            || relation.translated_loads.len() != 3
            || relation.restoration_sfences.len() != 2
            || fragment.seals.len() != 2
            || fragment.instruction_roles.len() != 2
        {
            return Err(failure(format!(
                "S18 instance {} has incomplete typed PTE lifecycle evidence",
                fragment.instance_id
            )));
        }
        let system = fragment.system.as_ref().ok_or_else(|| {
            failure(format!(
                "S18 instance {} has no system restoration records",
                fragment.instance_id
            ))
        })?;
        let mut restore_records = Vec::with_capacity(system.restoration.len());
        for restore in &system.restoration {
            let seal = fragment.seals.get(restore.hart_id as usize).ok_or_else(|| {
                failure(format!(
                    "S18 instance {} restoration refers to absent h{}",
                    fragment.instance_id, restore.hart_id
                ))
            })?;
            if restore.instruction_ordinal >= seal.body_end {
                return Err(failure(format!(
                    "S18 instance {} has a restoration record at or after DONE",
                    fragment.instance_id
                )));
            }
            restore_records.push((
                restore.hart_id,
                restore.operation.clone(),
                restore.byte_offset,
                restore.value,
            ));
        }
        restore_records.sort();

        let mut trace_segments_by_hart = Vec::with_capacity(2);
        let mut random_body_site_count = 0usize;
        for hart in 0..2usize {
            let seal = &fragment.seals[hart];
            let roles = &fragment.instruction_roles[hart];
            let mut ordinal = 0usize;
            let mut segments = Vec::new();
            let mut random_run = Vec::new();
            let mut random_run_first_ordinal = None;
            for instruction in &fragment.instruction_manifest[hart] {
                if reducer_source_mnemonic(instruction).is_none() {
                    continue;
                }
                let role = roles.get(ordinal).ok_or_else(|| {
                    failure(format!(
                        "S18 instance {} h{hart} traceable stream exceeds its role table",
                        fragment.instance_id
                    ))
                })?;
                if ordinal >= seal.body_start && ordinal < seal.body_end
                    && *role == FragmentInstructionRole::RandomBody
                {
                    random_run_first_ordinal.get_or_insert(ordinal);
                    random_run.push(instruction.clone());
                    random_body_site_count = random_body_site_count.checked_add(1).ok_or_else(|| {
                        failure("S18 RandomBody site count overflows the host representation")
                    })?;
                } else {
                    if !random_run.is_empty() {
                        segments.push(S18TraceSegment::RandomBody {
                            first_ordinal: random_run_first_ordinal.take().ok_or_else(|| {
                                failure("S18 RandomBody run lost its first traceable ordinal")
                            })?,
                            instructions: std::mem::take(&mut random_run),
                        });
                    }
                    segments.push(S18TraceSegment::Fixed(instruction.clone()));
                }
                ordinal += 1;
            }
            if !random_run.is_empty() {
                segments.push(S18TraceSegment::RandomBody {
                    first_ordinal: random_run_first_ordinal.ok_or_else(|| {
                        failure("S18 trailing RandomBody run lost its first traceable ordinal")
                    })?,
                    instructions: random_run,
                });
            }
            if ordinal != seal.end || roles.len() != seal.end {
                return Err(failure(format!(
                    "S18 instance {} h{hart} traceable stream differs from sealed role count",
                    fragment.instance_id
                )));
            }
            trace_segments_by_hart.push(segments);
        }
        let evidence = S18LifecycleEvidence {
            body_length: descriptor.body_length,
            relation,
            restore_records,
            trace_segments_by_hart,
            random_body_site_count,
        };
        if relations.insert(fragment.instance_id, evidence).is_some() {
            return Err(failure(format!(
                "S18 relation repeats instance id {}",
                fragment.instance_id
            )));
        }
    }
    if relations.is_empty() {
        return Err(failure(
            "request has no active S18 leaf-PTE lifecycle with schema-25 Scene evidence",
        ));
    }
    Ok(relations)
}

fn s18_leaf_pte_relation_contract_preserved(
    original: &BTreeMap<u64, S18LifecycleEvidence>,
    candidate: &BTreeMap<u64, S18LifecycleEvidence>,
    owner_instance_id: u64,
) -> bool {
    if original.len() != candidate.len()
        || !original.contains_key(&owner_instance_id)
        || original.keys().ne(candidate.keys())
    {
        return false;
    }
    original.iter().all(|(instance_id, old)| {
        let Some(new) = candidate.get(instance_id) else {
            return false;
        };
        if !s18_scene_relation_contract_preserved(&old.relation, &new.relation)
            || old.restore_records != new.restore_records
            || old.trace_segments_by_hart.len() != new.trace_segments_by_hart.len()
        {
            return false;
        }
        let mut linked_sites_before = 0usize;
        let mut linked_sites_after = 0usize;
        for (hart, (before, after)) in old
            .trace_segments_by_hart
            .iter()
            .zip(&new.trace_segments_by_hart)
            .enumerate()
        {
            if before.len() != after.len() {
                return false;
            }
            for (old_segment, new_segment) in before.iter().zip(after) {
                match (old_segment, new_segment) {
                    (S18TraceSegment::Fixed(old), S18TraceSegment::Fixed(new)) if old == new => {}
                    (
                        S18TraceSegment::RandomBody {
                            instructions: old_random,
                            ..
                        },
                        S18TraceSegment::RandomBody {
                            instructions: new_random,
                            ..
                        },
                    ) => {
                        if new_random.len() > old_random.len()
                            || old_random[..new_random.len()] != new_random[..]
                        {
                            return false;
                        }
                        linked_sites_before = match linked_sites_before.checked_add(old_random.len()) {
                            Some(count) => count,
                            None => return false,
                        };
                        linked_sites_after = match linked_sites_after.checked_add(new_random.len()) {
                            Some(count) => count,
                            None => return false,
                        };
                    }
                    _ => return false,
                }
            }
        }
        // Every translated load's immediate consumer is the first instruction
        // of the RandomBody run directly following that required load. Bind
        // the typed Scene edge to that exact run in both streams; checking an
        // arbitrary nonempty run would allow an unrelated slot to stand in.
        for (old_load, new_load) in old
            .relation
            .translated_loads
            .iter()
            .zip(&new.relation.translated_loads)
        {
            let hart = old_load.consumer.hart_id as usize;
            let Some(old_segments) = old.trace_segments_by_hart.get(hart) else {
                return false;
            };
            let Some(new_segments) = new.trace_segments_by_hart.get(hart) else {
                return false;
            };
            if hart >= old.trace_segments_by_hart.len()
                || new_load.consumer.hart_id as usize != hart
                || old_load.instruction.ordinal.checked_add(1)
                    != Some(old_load.consumer.ordinal)
                || new_load.instruction.ordinal.checked_add(1)
                    != Some(new_load.consumer.ordinal)
            {
                return false;
            }
            let Some((old_run_index, old_offset)) = s18_random_body_run_for_ordinal(
                old_segments,
                old_load.consumer.ordinal,
            ) else {
                return false;
            };
            let Some((new_run_index, new_offset)) = s18_random_body_run_for_ordinal(
                new_segments,
                new_load.consumer.ordinal,
            ) else {
                return false;
            };
            if old_run_index != new_run_index
                || old_offset != 0
                || new_offset != 0
                || old_run_index >= old_segments.len()
                || new_run_index >= new_segments.len()
            {
                return false;
            }
            let (
                S18TraceSegment::RandomBody {
                    instructions: old_run,
                    ..
                },
                S18TraceSegment::RandomBody {
                    instructions: new_run,
                    ..
                },
            ) = (&old_segments[old_run_index], &new_segments[new_run_index])
            else {
                return false;
            };
            if old_run.first().and_then(|text| reducer_source_mnemonic(text)).as_deref()
                != Some(old_load.consumer_mnemonic.as_str())
                || new_run.first().and_then(|text| reducer_source_mnemonic(text)).as_deref()
                    != Some(new_load.consumer_mnemonic.as_str())
            {
                return false;
            }
        }
        if *instance_id == owner_instance_id {
            if linked_sites_after >= linked_sites_before
                || linked_sites_before != old.random_body_site_count
                || linked_sites_after != new.random_body_site_count
            {
                return false;
            }
        } else if linked_sites_after != linked_sites_before
            || old.random_body_site_count != new.random_body_site_count
        {
            // This reducer is scoped to the failure owner; other fragment
            // instances retain their complete instruction streams.
            return false;
        }
        true
    })
}

fn reducer_source_mnemonic(instruction: &str) -> Option<String> {
    let text = instruction.trim();
    if text.is_empty() || text.starts_with('.') || text.ends_with(':') || text.starts_with('#') {
        return None;
    }
    text.split_whitespace().next().map(str::to_ascii_lowercase)
}

fn s18_random_body_run_for_ordinal(
    segments: &[S18TraceSegment],
    ordinal: usize,
) -> Option<(usize, usize)> {
    segments
        .iter()
        .enumerate()
        .find_map(|(index, segment)| match segment {
            S18TraceSegment::RandomBody {
                first_ordinal,
                instructions,
            } => {
            let end = first_ordinal.checked_add(instructions.len())?;
                (ordinal >= *first_ordinal && ordinal < end)
                    .then_some((index, ordinal - *first_ordinal))
            }
            S18TraceSegment::Fixed(_) => None,
        })
}

fn s18_scene_relation_contract_preserved(
    original: &S18LeafPteRelationEvidence,
    candidate: &S18LeafPteRelationEvidence,
) -> bool {
    let old_pte_versions = [
        &original.initial_baseline_pte,
        &original.replacement_pte,
        &original.restored_baseline_pte,
    ];
    let new_pte_versions = [
        &candidate.initial_baseline_pte,
        &candidate.replacement_pte,
        &candidate.restored_baseline_pte,
    ];
    for (old, new) in old_pte_versions.iter().zip(new_pte_versions) {
        if old.store.hart_id != new.store.hart_id
            || old.physical_page_offset != new.physical_page_offset
            || old.pte_value != new.pte_value
        {
            return false;
        }
    }
    if original.payload_producers.len() != candidate.payload_producers.len()
        || original.protocol_handoffs.len() != candidate.protocol_handoffs.len()
        || original.translated_loads.len() != candidate.translated_loads.len()
        || original.restoration_sfences.len() != candidate.restoration_sfences.len()
    {
        return false;
    }
    for (old, new) in original
        .payload_producers
        .iter()
        .zip(&candidate.payload_producers)
    {
        if old.physical_page_offset != new.physical_page_offset
            || old.store.hart_id != new.store.hart_id
            || old.payload_value != new.payload_value
            || old.producer_ordinals.len() != new.producer_ordinals.len()
            || old.producer_end_ordinal.saturating_sub(old.producer_first_ordinal)
                != new.producer_end_ordinal.saturating_sub(new.producer_first_ordinal)
        {
            return false;
        }
    }
    for (old, new) in original
        .protocol_handoffs
        .iter()
        .zip(&candidate.protocol_handoffs)
    {
        if old.stage_id != new.stage_id
            || old.publication.hart_id != new.publication.hart_id
            || old.peer_wait.hart_id != new.peer_wait.hart_id
            || old.control_offset != new.control_offset
        {
            return false;
        }
    }
    let old_fence = &original.targeted_local_sfence;
    let new_fence = &candidate.targeted_local_sfence;
    if old_fence.instruction.hart_id != new_fence.instruction.hart_id
        || old_fence.virtual_address != new_fence.virtual_address
        || old_fence.address_register != new_fence.address_register
        || !same_s18_handoff_ref(&original.protocol_handoffs, &old_fence.follows_handoff,
            &candidate.protocol_handoffs, &new_fence.follows_handoff)
        || s18_translated_load_index(original, &old_fence.precedes_translated_load)
            != s18_translated_load_index(candidate, &new_fence.precedes_translated_load)
    {
        return false;
    }
    for (index, (old, new)) in original
        .translated_loads
        .iter()
        .zip(&candidate.translated_loads)
        .enumerate()
    {
        if old.instruction.hart_id != new.instruction.hart_id
            || old.physical_page_offset != new.physical_page_offset
            || old.destination_register != new.destination_register
            || old.consumer.hart_id != new.consumer.hart_id
            || old.consumer_mnemonic != new.consumer_mnemonic
            || s18_pte_version_index(original, &old.mapping_pte_store)
                != Some(index)
            || s18_pte_version_index(candidate, &new.mapping_pte_store)
                != Some(index)
        {
            return false;
        }
    }
    original
        .restoration_sfences
        .iter()
        .zip(&candidate.restoration_sfences)
        .all(|(old, new)| old.hart_id == new.hart_id)
}

fn s18_pte_version_index(
    relation: &S18LeafPteRelationEvidence,
    site: &S18InstructionRefEvidence,
) -> Option<usize> {
    [
        &relation.initial_baseline_pte,
        &relation.replacement_pte,
        &relation.restored_baseline_pte,
    ]
    .iter()
    .position(|version| &version.store == site)
}

fn s18_translated_load_index(
    relation: &S18LeafPteRelationEvidence,
    site: &S18InstructionRefEvidence,
) -> Option<usize> {
    relation
        .translated_loads
        .iter()
        .position(|load| &load.instruction == site)
}

fn same_s18_handoff_ref(
    original: &[S18HandoffEvidence],
    original_site: &S18InstructionRefEvidence,
    candidate: &[S18HandoffEvidence],
    candidate_site: &S18InstructionRefEvidence,
) -> bool {
    let old_stage = original.iter().find(|handoff| &handoff.peer_wait == original_site);
    let new_stage = candidate
        .iter()
        .find(|handoff| &handoff.peer_wait == candidate_site);
    old_stage
        .zip(new_stage)
        .is_some_and(|(old, new)| old.stage_id == new.stage_id)
}

/// Check a fresh S18 recomposition independently of the budget search. The
/// request may change only its inclusive BODY range; all non-owner instruction
/// streams remain exact, and the owner's removed instructions must form tails
/// of validated request-supported RandomBody runs.
pub fn s18_leaf_pte_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest =
        serde_json::from_str(&original.record.generator_request).map_err(|error| {
            failure(format!("persisted original fragment request is invalid: {error}"))
        })?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate fragment request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let mut expected_candidate_request = original_request.clone();
    expected_candidate_request.body_length_range = candidate_request.body_length_range;
    if expected_candidate_request != candidate_request
        || candidate_request.rng_scheme != original_request.rng_scheme
        || !candidate_request.rng_scheme.uses_isolated_v20_or_later_behavior()
        || candidate_request.body_length_range.max
            >= original_request.body_length_range.max
        || original.harts.len() != 2
        || candidate.harts.len() != 2
    {
        return Ok(false);
    }
    let original_relations = s18_leaf_pte_relations(original, &original_request)?;
    let candidate_relations = s18_leaf_pte_relations(candidate, &candidate_request)?;
    Ok(s18_leaf_pte_relation_contract_preserved(
        &original_relations,
        &candidate_relations,
        owner_instance_id,
    ))
}

/// Recompose smaller request BODY budgets while retaining the active S19
/// expected-fault recovery lifecycle. The fixed fault/resume witness, both
/// parent-PTE versions, handler/restoration handoffs, both local restore
/// fences and the final translated readback remain sealed; only validated
/// RandomBody tails may be removed.
pub fn reduce_s19_expected_fault_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS19ExpectedFaultReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2 {
        return Err(FragmentReductionError::Validation(failure(
            "S19 expected-fault reduction requires two sealed hart streams",
        )));
    }
    if !request.rng_scheme.uses_isolated_v24_behavior()
        || request.randomization != FragmentRandomization::On
        || request.body_length_range.max == 0
    {
        return Err(FragmentReductionError::Validation(failure(
            "S19 expected-fault reduction requires active V24+ request randomization",
        )));
    }
    let original_relations = s19_expected_fault_relations(program, &request)
        .map_err(FragmentReductionError::Validation)?;
    let Some(owner_relation) = original_relations.get(&owner_instance_id) else {
        return Err(FragmentReductionError::Validation(failure(
            "S19 reduction owner lacks schema-26 typed expected-fault recovery evidence",
        )));
    };
    if owner_relation.relation.recovery_consumer_ordinals.is_empty()
        || owner_relation.random_body_site_count == 0
    {
        return Err(FragmentReductionError::Validation(failure(
            "S19 reduction owner has no active recovery RandomBody chain",
        )));
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let original_range = request.body_length_range;
    let effective_original_budget = original_range.max;
    if max_candidate_attempts == 0 || effective_original_budget <= 1 {
        return Ok(FragmentS19ExpectedFaultReductionResult {
            program: program.clone(),
            owner_instance_id,
            body_length_range: original_range,
            reduced_budget: effective_original_budget,
            original_linked_site_count: owner_relation.random_body_site_count,
            reduced_linked_site_count: owner_relation.random_body_site_count,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }

    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for budget in 1..original_range.max {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.body_length_range = InclusiveRange::new(original_range.min.min(budget), budget);
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let candidate_request_record: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(candidate_request) => candidate_request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if candidate_request_record != candidate_request {
            relation_rejections += 1;
            continue;
        }
        let candidate_relations = match s19_expected_fault_relations(&candidate, &candidate_request) {
            Ok(relations) => relations,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if !s19_expected_fault_relation_contract_preserved(
            &original_relations,
            &candidate_relations,
            owner_instance_id,
        ) {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        let reduced_owner = candidate_relations
            .get(&owner_instance_id)
            .expect("the S19 relation contract checked the failure owner");
        return Ok(FragmentS19ExpectedFaultReductionResult {
            program: candidate,
            owner_instance_id,
            body_length_range: candidate_request_record.body_length_range,
            reduced_budget: budget,
            original_linked_site_count: owner_relation.random_body_site_count,
            reduced_linked_site_count: reduced_owner.random_body_site_count,
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }

    Ok(FragmentS19ExpectedFaultReductionResult {
        program: program.clone(),
        owner_instance_id,
        body_length_range: original_range,
        reduced_budget: effective_original_budget,
        original_linked_site_count: owner_relation.random_body_site_count,
        reduced_linked_site_count: owner_relation.random_body_site_count,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S19InstructionRefEvidence {
    hart_id: u32,
    ordinal: usize,
}

#[derive(Clone, Debug, Deserialize)]
struct S19SceneEvidence {
    scene_ir_schema_version: u32,
    s19_expected_page_fault_relation: Option<S19ExpectedFaultRelationEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct S19ExpectedFaultEvidence {
    instruction: S19InstructionRefEvidence,
    cause: u64,
    tval: u64,
    expected_page_offset: u64,
    access_width_bytes: u8,
    instruction_bytes: u8,
    destination_register: u8,
    preserved_value: i64,
    resume_witness: S19InstructionRefEvidence,
}

#[derive(Clone, Debug, Deserialize)]
struct S19ParentPteEvidence {
    store: S19InstructionRefEvidence,
    next_table_physical_address: u64,
    pte_value: u64,
}

#[derive(Clone, Debug, Deserialize)]
struct S19PageImageEvidence {
    store: S19InstructionRefEvidence,
    physical_page_offset: u64,
    width_bytes: u8,
    value: u64,
}

#[derive(Clone, Debug, Deserialize)]
struct S19HandoffEvidence {
    stage_id: String,
    publication: S19InstructionRefEvidence,
    peer_wait: S19InstructionRefEvidence,
    control_offset: u64,
}

#[derive(Clone, Debug, Deserialize)]
struct S19TranslatedReadbackEvidence {
    instruction: S19InstructionRefEvidence,
    virtual_address: u64,
    physical_page_offset: u64,
    mapping_pte_store: S19InstructionRefEvidence,
    destination_register: u8,
    consumer: S19InstructionRefEvidence,
    consumer_mnemonic: String,
}

#[derive(Clone, Debug, Deserialize)]
struct S19ExpectedFaultRelationEvidence {
    slot_id: String,
    expected_fault: S19ExpectedFaultEvidence,
    recovery_witness: S19InstructionRefEvidence,
    recovery_consumer_ordinals: Vec<usize>,
    faulting_parent_pte: S19ParentPteEvidence,
    restored_parent_pte: S19ParentPteEvidence,
    restored_page_image: S19PageImageEvidence,
    handled_handoff: S19HandoffEvidence,
    restored_handoff: S19HandoffEvidence,
    restoration_sfences: Vec<S19InstructionRefEvidence>,
    translated_readback: S19TranslatedReadbackEvidence,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum S19TraceSegment {
    Fixed(String),
    RandomBody {
        first_ordinal: usize,
        instructions: Vec<String>,
    },
}

#[derive(Clone, Debug)]
struct S19LifecycleEvidence {
    relation: S19ExpectedFaultRelationEvidence,
    restore_records: Vec<(u32, String, Option<u64>, Option<u64>)>,
    trace_segments_by_hart: Vec<Vec<S19TraceSegment>>,
    traceable_by_hart: Vec<Vec<String>>,
    random_body_site_count: usize,
}

fn s19_expected_fault_relations(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
) -> Result<BTreeMap<u64, S19LifecycleEvidence>, FragmentValidationError> {
    let mut relations = BTreeMap::new();
    for fragment in &program.record.fragments {
        if fragment.kind != FragmentKind::OrderedShared
            || fragment.variant != "expected-page-fault"
        {
            continue;
        }
        let descriptor: FragmentSpec = serde_json::from_str(&fragment.descriptor_json).map_err(
            |error| {
                failure(format!(
                    "S19 instance {} descriptor is invalid: {error}",
                    fragment.instance_id
                ))
            },
        )?;
        if descriptor.instance_id != fragment.instance_id
            || descriptor.kind != fragment.kind
            || descriptor.variant != fragment.variant
            || descriptor.body_length != fragment.body_length
            || descriptor.rng_scheme != request.rng_scheme
        {
            return Err(failure(format!(
                "S19 instance {} descriptor differs from its selected sealed instance",
                fragment.instance_id
            )));
        }
        let scene_json = fragment.scene_ir_json.as_deref().ok_or_else(|| {
            failure(format!("S19 instance {} has no persisted Scene evidence", fragment.instance_id))
        })?;
        let scene: S19SceneEvidence = serde_json::from_str(scene_json).map_err(|error| {
            failure(format!(
                "S19 instance {} Scene evidence is invalid: {error}",
                fragment.instance_id
            ))
        })?;
        if scene.scene_ir_schema_version < 26 {
            return Err(failure(format!(
                "S19 instance {} predates schema-26 expected-fault recovery evidence",
                fragment.instance_id
            )));
        }
        let relation = scene.s19_expected_page_fault_relation.ok_or_else(|| {
            failure(format!(
                "S19 instance {} lacks active schema-26 expected-fault evidence",
                fragment.instance_id
            ))
        })?;
        if relation.slot_id != "s19-expected-page-fault-recovery-lifecycle"
            || relation.recovery_consumer_ordinals.is_empty()
            || relation.restoration_sfences.len() != 2
            || fragment.seals.len() != 2
            || fragment.instruction_roles.len() != 2
            || fragment.instruction_manifest.len() != 2
        {
            return Err(failure(format!(
                "S19 instance {} has incomplete typed recovery lifecycle evidence",
                fragment.instance_id
            )));
        }
        let system = fragment.system.as_ref().ok_or_else(|| {
            failure(format!("S19 instance {} has no system restoration record", fragment.instance_id))
        })?;
        let mut restore_records = Vec::with_capacity(system.restoration.len());
        for restore in &system.restoration {
            let seal = fragment.seals.get(restore.hart_id as usize).ok_or_else(|| {
                failure(format!("S19 instance {} restore refers to absent hart", fragment.instance_id))
            })?;
            if restore.instruction_ordinal >= seal.body_end {
                return Err(failure(format!(
                    "S19 instance {} has a restore operation at or after DONE",
                    fragment.instance_id
                )));
            }
            restore_records.push((
                restore.hart_id,
                restore.operation.clone(),
                restore.byte_offset,
                restore.value,
            ));
        }
        restore_records.sort();

        let mut trace_segments_by_hart = Vec::with_capacity(2);
        let mut traceable_by_hart = Vec::with_capacity(2);
        let mut random_body_site_count = 0usize;
        for hart in 0..2usize {
            let seal = &fragment.seals[hart];
            let roles = &fragment.instruction_roles[hart];
            let traceable = fragment.instruction_manifest[hart]
                .iter()
                .filter(|instruction| reducer_source_mnemonic(instruction).is_some())
                .cloned()
                .collect::<Vec<_>>();
            if traceable.len() != seal.end
                || roles.len() != seal.end
                || seal.init_end > seal.body_start
                || seal.body_start > seal.body_end
                || seal.body_end > seal.end
            {
                return Err(failure(format!(
                    "S19 instance {} h{hart} traceable stream differs from its sealed role table",
                    fragment.instance_id
                )));
            }
            let mut segments = Vec::new();
            let mut random_run = Vec::new();
            let mut random_run_first_ordinal = None;
            for (ordinal, instruction) in traceable.iter().enumerate() {
                if ordinal >= seal.body_start
                    && ordinal < seal.body_end
                    && roles[ordinal] == FragmentInstructionRole::RandomBody
                {
                    random_run_first_ordinal.get_or_insert(ordinal);
                    random_run.push(instruction.clone());
                    random_body_site_count = random_body_site_count.checked_add(1).ok_or_else(|| {
                        failure("S19 RandomBody site count overflows host representation")
                    })?;
                } else {
                    if !random_run.is_empty() {
                        segments.push(S19TraceSegment::RandomBody {
                            first_ordinal: random_run_first_ordinal.take().ok_or_else(|| {
                                failure("S19 RandomBody run lost its first ordinal")
                            })?,
                            instructions: std::mem::take(&mut random_run),
                        });
                    }
                    segments.push(S19TraceSegment::Fixed(instruction.clone()));
                }
            }
            if !random_run.is_empty() {
                segments.push(S19TraceSegment::RandomBody {
                    first_ordinal: random_run_first_ordinal.ok_or_else(|| {
                        failure("S19 trailing RandomBody run lost its first ordinal")
                    })?,
                    instructions: random_run,
                });
            }
            trace_segments_by_hart.push(segments);
            traceable_by_hart.push(traceable);
        }
        let evidence = S19LifecycleEvidence {
            relation,
            restore_records,
            trace_segments_by_hart,
            traceable_by_hart,
            random_body_site_count,
        };
        if !s19_relation_matches_sealed_stream(&evidence, fragment) {
            return Err(failure(format!(
                "S19 instance {} typed relation does not bind its sealed fault/recovery stream",
                fragment.instance_id
            )));
        }
        if relations.insert(fragment.instance_id, evidence).is_some() {
            return Err(failure(format!("S19 relation repeats instance id {}", fragment.instance_id)));
        }
    }
    if relations.is_empty() {
        return Err(failure(
            "request has no active S19 expected-fault lifecycle with schema-26 Scene evidence",
        ));
    }
    Ok(relations)
}

fn s19_relation_matches_sealed_stream(
    evidence: &S19LifecycleEvidence,
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
) -> bool {
    let relation = &evidence.relation;
    let roles = &fragment.instruction_roles;
    let seals = &fragment.seals;
    let fault = &relation.expected_fault;
    let Some(fault_instruction) = s19_instruction_at(evidence, &fault.instruction) else {
        return false;
    };
    let Some(recovery_witness) = s19_instruction_at(evidence, &relation.recovery_witness) else {
        return false;
    };
    let Some(fault_seal) = seals.get(fault.instruction.hart_id as usize) else {
        return false;
    };
    let Some(witness_role) = s19_role_at(roles, &fault.resume_witness) else {
        return false;
    };
    if fault.instruction.hart_id != 1
        || fault.resume_witness.hart_id != 1
        || relation.recovery_witness != fault.resume_witness
        || fault.cause != 13
        || fault.instruction_bytes != 4
        || fault.access_width_bytes != 8
        || fault.destination_register == 0
        || fault.instruction.ordinal.checked_add(1) != Some(fault.resume_witness.ordinal)
        || s19_role_at(roles, &fault.instruction)
            != Some(FragmentInstructionRole::ExpectedTrap)
        || witness_role != FragmentInstructionRole::RequiredStep
        || fault.instruction.ordinal >= fault_seal.body_end
        || fault.resume_witness.ordinal >= fault_seal.body_end
        || reducer_source_mnemonic(fault_instruction).as_deref() != Some("ld")
        || recovery_witness.is_empty()
    {
        return false;
    }
    let recovery = &relation.recovery_consumer_ordinals;
    let (Some(recovery_first), Some(recovery_last)) = (recovery.first(), recovery.last()) else {
        return false;
    };
    let Some((recovery_run_index, recovery_first_offset)) =
        s19_random_body_run_for_ordinal(
            &evidence.trace_segments_by_hart[1],
            *recovery_first,
        )
    else {
        return false;
    };
    let Some((recovery_last_run_index, recovery_last_offset)) =
        s19_random_body_run_for_ordinal(
            &evidence.trace_segments_by_hart[1],
            *recovery_last,
        )
    else {
        return false;
    };
    if recovery.first().copied()
        != fault.resume_witness.ordinal.checked_add(1)
        || recovery.windows(2).any(|pair| pair[0].checked_add(1) != Some(pair[1]))
        || recovery_run_index != recovery_last_run_index
        || recovery_first_offset != 0
        || recovery_last_offset.checked_add(1) != Some(recovery.len())
        || recovery.iter().any(|ordinal| {
            roles.get(1).and_then(|hart_roles| hart_roles.get(*ordinal))
                != Some(&FragmentInstructionRole::RandomBody)
                || *ordinal >= seals[1].body_end
        })
        || recovery.last().is_some_and(|ordinal| {
            *ordinal >= relation.handled_handoff.publication.ordinal
        })
    {
        return false;
    }
    let faulting_pte = &relation.faulting_parent_pte;
    let restored_pte = &relation.restored_parent_pte;
    let page_image = &relation.restored_page_image;
    let Some(h0_seal) = seals.first() else {
        return false;
    };
    let Some(readback_instruction) =
        s19_instruction_at(evidence, &relation.translated_readback.instruction)
    else {
        return false;
    };
    let Some(readback_consumer) =
        s19_instruction_at(evidence, &relation.translated_readback.consumer)
    else {
        return false;
    };
    if faulting_pte.store.hart_id != 0
        || restored_pte.store.hart_id != 0
        || faulting_pte.store.ordinal >= h0_seal.body_end
        || restored_pte.store.ordinal >= h0_seal.body_end
        || faulting_pte.next_table_physical_address != restored_pte.next_table_physical_address
        || faulting_pte.pte_value == restored_pte.pte_value
        || page_image.store.hart_id != 0
        || page_image.store.ordinal >= h0_seal.init_end
        || page_image.width_bytes != 8
        || page_image.physical_page_offset != fault.expected_page_offset
        || s19_role_at(roles, &page_image.store)
            != Some(FragmentInstructionRole::RequiredStep)
    {
        return false;
    }
    let handled = &relation.handled_handoff;
    let restored = &relation.restored_handoff;
    if handled.stage_id != "fault-handler-completed"
        || handled.publication.hart_id != 1
        || handled.peer_wait.hart_id != 0
        || restored.stage_id != "parent-pte-restored"
        || restored.publication.hart_id != 0
        || restored.peer_wait.hart_id != 1
        || handled.control_offset == restored.control_offset
        || s19_role_at(roles, &handled.peer_wait) != Some(FragmentInstructionRole::Poll)
        || s19_role_at(roles, &restored.peer_wait) != Some(FragmentInstructionRole::Poll)
        || s19_role_at(roles, &handled.publication) == Some(FragmentInstructionRole::Poll)
        || s19_role_at(roles, &restored.publication) == Some(FragmentInstructionRole::Poll)
        || recovery.last().is_none_or(|ordinal| *ordinal >= handled.publication.ordinal)
        || handled.peer_wait.ordinal >= restored_pte.store.ordinal
        || restored_pte.store.ordinal >= restored.publication.ordinal
    {
        return false;
    }
    let sfences = &relation.restoration_sfences;
    if sfences.len() != 2
        || sfences[0].hart_id != 0
        || sfences[1].hart_id != 1
        || sfences.iter().any(|site| {
            let Some(seal) = seals.get(site.hart_id as usize) else {
                return true;
            };
            let Some(instruction) = s19_instruction_at(evidence, site) else {
                return true;
            };
            site.ordinal >= seal.body_end
                || reducer_source_mnemonic(instruction).as_deref() != Some("sfence.vma")
        })
        || restored.publication.ordinal >= sfences[0].ordinal
        || restored.peer_wait.ordinal >= sfences[1].ordinal
    {
        return false;
    }
    let readback = &relation.translated_readback;
    if readback.instruction.hart_id != 1
        || readback.consumer.hart_id != 1
        || readback.mapping_pte_store != restored_pte.store
        || readback.physical_page_offset != page_image.physical_page_offset
        || readback.virtual_address != fault.tval
        || readback.instruction.ordinal.checked_add(1) != Some(readback.consumer.ordinal)
        || readback.instruction.ordinal <= sfences[1].ordinal
        || readback.consumer.ordinal >= seals[1].body_end
        || s19_role_at(roles, &readback.instruction)
            != Some(FragmentInstructionRole::RequiredStep)
        || s19_role_at(roles, &readback.consumer)
            != Some(FragmentInstructionRole::RandomBody)
        || reducer_source_mnemonic(readback_instruction).as_deref() != Some("ld")
        || reducer_source_mnemonic(readback_consumer).as_deref()
            != Some(readback.consumer_mnemonic.as_str())
    {
        return false;
    }
    let Some((_, offset)) = s19_random_body_run_for_ordinal(
        &evidence.trace_segments_by_hart[1],
        readback.consumer.ordinal,
    ) else {
        return false;
    };
    offset == 0
}

fn s19_instruction_at<'a>(
    evidence: &'a S19LifecycleEvidence,
    site: &S19InstructionRefEvidence,
) -> Option<&'a str> {
    evidence
        .traceable_by_hart
        .get(site.hart_id as usize)?
        .get(site.ordinal)
        .map(String::as_str)
}

fn s19_role_at(
    roles: &[Vec<FragmentInstructionRole>],
    site: &S19InstructionRefEvidence,
) -> Option<FragmentInstructionRole> {
    roles.get(site.hart_id as usize)?.get(site.ordinal).copied()
}

fn s19_expected_fault_relation_contract_preserved(
    original: &BTreeMap<u64, S19LifecycleEvidence>,
    candidate: &BTreeMap<u64, S19LifecycleEvidence>,
    owner_instance_id: u64,
) -> bool {
    if original.len() != candidate.len()
        || !original.contains_key(&owner_instance_id)
        || original.keys().ne(candidate.keys())
    {
        return false;
    }
    original.iter().all(|(instance_id, old)| {
        let Some(new) = candidate.get(instance_id) else {
            return false;
        };
        if old.restore_records != new.restore_records
            || old.trace_segments_by_hart.len() != new.trace_segments_by_hart.len()
            || !s19_scene_relation_contract_preserved(&old.relation, &new.relation)
        {
            return false;
        }
        let mut old_random_count = 0usize;
        let mut new_random_count = 0usize;
        for (before, after) in old
            .trace_segments_by_hart
            .iter()
            .zip(&new.trace_segments_by_hart)
        {
            if before.len() != after.len() {
                return false;
            }
            for (old_segment, new_segment) in before.iter().zip(after) {
                match (old_segment, new_segment) {
                    (S19TraceSegment::Fixed(old), S19TraceSegment::Fixed(new)) if old == new => {}
                    (
                        S19TraceSegment::RandomBody { instructions: old_run, .. },
                        S19TraceSegment::RandomBody { instructions: new_run, .. },
                    ) => {
                        if new_run.len() > old_run.len()
                            || old_run[..new_run.len()] != new_run[..]
                        {
                            return false;
                        }
                        old_random_count = match old_random_count.checked_add(old_run.len()) {
                            Some(count) => count,
                            None => return false,
                        };
                        new_random_count = match new_random_count.checked_add(new_run.len()) {
                            Some(count) => count,
                            None => return false,
                        };
                    }
                    _ => return false,
                }
            }
        }
        if old_random_count != old.random_body_site_count
            || new_random_count != new.random_body_site_count
        {
            return false;
        }
        if *instance_id == owner_instance_id {
            new_random_count < old_random_count
                && new.relation.recovery_consumer_ordinals.len()
                    < old.relation.recovery_consumer_ordinals.len()
        } else {
            new_random_count == old_random_count
        }
    })
}

fn s19_scene_relation_contract_preserved(
    original: &S19ExpectedFaultRelationEvidence,
    candidate: &S19ExpectedFaultRelationEvidence,
) -> bool {
    let old_fault = &original.expected_fault;
    let new_fault = &candidate.expected_fault;
    let old_pte = [&original.faulting_parent_pte, &original.restored_parent_pte];
    let new_pte = [&candidate.faulting_parent_pte, &candidate.restored_parent_pte];
    let old_handoffs = [&original.handled_handoff, &original.restored_handoff];
    let new_handoffs = [&candidate.handled_handoff, &candidate.restored_handoff];
    if original.slot_id != candidate.slot_id
        || original.slot_id != "s19-expected-page-fault-recovery-lifecycle"
        || old_fault.instruction.hart_id != new_fault.instruction.hart_id
        || old_fault.cause != new_fault.cause
        || old_fault.tval != new_fault.tval
        || old_fault.expected_page_offset != new_fault.expected_page_offset
        || old_fault.access_width_bytes != new_fault.access_width_bytes
        || old_fault.instruction_bytes != new_fault.instruction_bytes
        || old_fault.destination_register != new_fault.destination_register
        || old_fault.preserved_value != new_fault.preserved_value
        || old_fault.resume_witness.hart_id != new_fault.resume_witness.hart_id
        || original.recovery_witness.hart_id != candidate.recovery_witness.hart_id
        || original.recovery_consumer_ordinals.len()
            < candidate.recovery_consumer_ordinals.len()
        || original.recovery_consumer_ordinals.is_empty()
        || candidate.recovery_consumer_ordinals.is_empty()
        || original.restoration_sfences.len() != candidate.restoration_sfences.len()
        || old_pte.iter().zip(new_pte).any(|(old, new)| {
            old.store.hart_id != new.store.hart_id
                || old.next_table_physical_address != new.next_table_physical_address
                || old.pte_value != new.pte_value
        })
        || original.restored_page_image.store.hart_id
            != candidate.restored_page_image.store.hart_id
        || original.restored_page_image.physical_page_offset
            != candidate.restored_page_image.physical_page_offset
        || original.restored_page_image.width_bytes != candidate.restored_page_image.width_bytes
        || original.restored_page_image.value != candidate.restored_page_image.value
        || old_handoffs.iter().zip(new_handoffs).any(|(old, new)| {
            old.stage_id != new.stage_id
                || old.publication.hart_id != new.publication.hart_id
                || old.peer_wait.hart_id != new.peer_wait.hart_id
                || old.control_offset != new.control_offset
        })
        || original
            .restoration_sfences
            .iter()
            .zip(&candidate.restoration_sfences)
            .any(|(old, new)| old.hart_id != new.hart_id)
    {
        return false;
    }
    let old_readback = &original.translated_readback;
    let new_readback = &candidate.translated_readback;
    old_readback.instruction.hart_id == new_readback.instruction.hart_id
        && old_readback.virtual_address == new_readback.virtual_address
        && old_readback.physical_page_offset == new_readback.physical_page_offset
        && old_readback.mapping_pte_store.hart_id == new_readback.mapping_pte_store.hart_id
        && old_readback.destination_register == new_readback.destination_register
        && old_readback.consumer.hart_id == new_readback.consumer.hart_id
        && old_readback.consumer_mnemonic == new_readback.consumer_mnemonic
        && s19_pte_relation_index(original, &old_readback.mapping_pte_store) == Some(1)
        && s19_pte_relation_index(candidate, &new_readback.mapping_pte_store) == Some(1)
}

fn s19_pte_relation_index(
    relation: &S19ExpectedFaultRelationEvidence,
    site: &S19InstructionRefEvidence,
) -> Option<usize> {
    [&relation.faulting_parent_pte, &relation.restored_parent_pte]
        .iter()
        .position(|version| &version.store == site)
}

fn s19_random_body_run_for_ordinal(
    segments: &[S19TraceSegment],
    ordinal: usize,
) -> Option<(usize, usize)> {
    segments
        .iter()
        .enumerate()
        .find_map(|(index, segment)| match segment {
            S19TraceSegment::RandomBody { first_ordinal, instructions } => {
                let end = first_ordinal.checked_add(instructions.len())?;
                (ordinal >= *first_ordinal && ordinal < end)
                    .then_some((index, ordinal - *first_ordinal))
            }
            S19TraceSegment::Fixed(_) => None,
        })
}

/// Check a candidate separately from the reducer search. Only the persisted
/// BODY range may differ; all selected instances and request settings remain
/// identical and schema-26 typed lifecycle relations must still hold.
pub fn s19_expected_fault_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest =
        serde_json::from_str(&original.record.generator_request).map_err(|error| {
            failure(format!("persisted original fragment request is invalid: {error}"))
        })?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate fragment request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let mut expected_candidate_request = original_request.clone();
    expected_candidate_request.body_length_range = candidate_request.body_length_range;
    if expected_candidate_request != candidate_request
        || candidate_request.rng_scheme != original_request.rng_scheme
        || !candidate_request.rng_scheme.uses_isolated_v24_behavior()
        || candidate_request.body_length_range.max >= original_request.body_length_range.max
        || original.harts.len() != 2
        || candidate.harts.len() != 2
    {
        return Ok(false);
    }
    let original_relations = s19_expected_fault_relations(original, &original_request)?;
    let candidate_relations = s19_expected_fault_relations(candidate, &candidate_request)?;
    Ok(s19_expected_fault_relation_contract_preserved(
        &original_relations,
        &candidate_relations,
        owner_instance_id,
    ))
}

/// Recompose smaller request BODY budgets while retaining S01's per-byte
/// producer/store/load/consumer chains, paired JOIN and post-JOIN full-word
/// consumer. A candidate must strictly reduce both lane iterations and
/// request-supported RandomBody work in the retained owner instance.
pub fn reduce_s01_byte_lane_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS01ByteLaneReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2 {
        return Err(FragmentReductionError::Validation(failure(
            "S01 byte-lane reduction requires two sealed hart streams",
        )));
    }
    if !request.rng_scheme.uses_isolated_v13_behavior()
        || request.randomization != FragmentRandomization::On
        || request.body_length_range.max == 0
    {
        return Err(FragmentReductionError::Validation(failure(
            "S01 byte-lane reduction requires active V13+ request randomization",
        )));
    }
    let original_relations = s01_byte_lane_relations(program, &request)
        .map_err(FragmentReductionError::Validation)?;
    let Some(owner_relation) = original_relations.get(&owner_instance_id) else {
        return Err(FragmentReductionError::Validation(failure(
            "S01 reduction owner lacks schema-22 byte-lane/JOIN evidence",
        )));
    };
    if owner_relation.lane_iteration_count <= owner_relation.lanes_per_hart {
        return Err(FragmentReductionError::Validation(failure(
            "S01 owner has no reducible lane iterations beyond the mandatory per-lane minimum",
        )));
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let original_range = request.body_length_range;
    let effective_original_budget = original_range.max;
    if max_candidate_attempts == 0 || effective_original_budget <= 1 {
        return Ok(FragmentS01ByteLaneReductionResult {
            program: program.clone(),
            owner_instance_id,
            body_length_range: original_range,
            reduced_budget: effective_original_budget,
            original_linked_site_count: owner_relation.random_body_site_count,
            reduced_linked_site_count: owner_relation.random_body_site_count,
            original_lane_iteration_count: owner_relation.lane_iteration_count,
            reduced_lane_iteration_count: owner_relation.lane_iteration_count,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }

    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for budget in 1..original_range.max {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.body_length_range =
            InclusiveRange::new(original_range.min.min(budget), budget);
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let candidate_request_record: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(candidate_request) => candidate_request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if candidate_request_record != candidate_request {
            relation_rejections += 1;
            continue;
        }
        if !s01_fragment_identities_match(program, &candidate) {
            relation_rejections += 1;
            continue;
        }
        let candidate_relations = match s01_byte_lane_relations(&candidate, &candidate_request) {
            Ok(relations) => relations,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if !s01_byte_lane_relation_contract_preserved(
            &original_relations,
            &candidate_relations,
            owner_instance_id,
        ) {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        let reduced_owner = candidate_relations
            .get(&owner_instance_id)
            .expect("the S01 relation contract checked the failure owner");
        return Ok(FragmentS01ByteLaneReductionResult {
            program: candidate,
            owner_instance_id,
            body_length_range: candidate_request_record.body_length_range,
            reduced_budget: budget,
            original_linked_site_count: owner_relation.random_body_site_count,
            reduced_linked_site_count: reduced_owner.random_body_site_count,
            original_lane_iteration_count: owner_relation.lane_iteration_count,
            reduced_lane_iteration_count: reduced_owner.lane_iteration_count,
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }

    Ok(FragmentS01ByteLaneReductionResult {
        program: program.clone(),
        owner_instance_id,
        body_length_range: original_range,
        reduced_budget: effective_original_budget,
        original_linked_site_count: owner_relation.random_body_site_count,
        reduced_linked_site_count: owner_relation.random_body_site_count,
        original_lane_iteration_count: owner_relation.lane_iteration_count,
        reduced_lane_iteration_count: owner_relation.lane_iteration_count,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

/// Recompose one owner-local S02 candidate with a shorter paired merge prefix.
/// A merge iteration is indivisible: all three randomized payload chains,
/// wide/narrow/narrow writes, per-byte youngest source map, merged readback,
/// ordinary consumer, and live accumulator update remain together. The first
/// iteration is the fixed S02 core and may never be removed. The request-wide
/// budget and all non-owner instances stay unchanged.
pub fn reduce_s02_store_merge_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS02StoreMergeReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2
        || request.randomization != FragmentRandomization::On
        || !request.rng_scheme.uses_isolated_v5_behavior()
        || request.body_length_range.max == 0
        || request.s02_store_merge_reduction.is_some()
        || request.s06_false_sharing_reduction.is_some()
        || request.b1_address_late_reduction.is_some()
        || request.s07_known_image_reduction.is_some()
        || request.s05_access_reduction.is_some()
        || request.s21_fp_rounding_reduction.is_some()
        || request.b3_runtime_init_invariant_reduction.is_some()
        || request.s22_vector_frozen_consumer_reduction.is_some()
        || request.s15_lrsc_retry_reduction.is_some()
    {
        return Err(FragmentReductionError::Validation(failure(
            "S02 reducer requires an unreduced two-hart V5+ isolated-slot request",
        )));
    }
    let original_relations = s02_store_merge_relations(program, &request)
        .map_err(FragmentReductionError::Validation)?;
    let Some(owner_relation) = original_relations.get(&owner_instance_id) else {
        return Err(FragmentReductionError::Validation(failure(
            "S02 owner lacks complete typed store-merge evidence",
        )));
    };
    let owner_iterations = owner_relation.iterations_by_hart[0].len();
    if owner_iterations <= 1 {
        return Err(FragmentReductionError::Validation(failure(
            "S02 owner has no optional complete merge iteration after its fixed first iteration",
        )));
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let original_range = request.body_length_range;
    if max_candidate_attempts == 0 {
        return Ok(FragmentS02StoreMergeReductionResult {
            program: program.clone(),
            owner_instance_id,
            body_length_range: original_range,
            reduced_budget: owner_iterations as u64,
            original_random_body_site_count: owner_relation.random_body_instruction_count,
            reduced_random_body_site_count: owner_relation.random_body_instruction_count,
            original_iteration_count: owner_iterations,
            reduced_iteration_count: owner_iterations,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }

    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for retained_iterations in 1..owner_iterations {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.s02_store_merge_reduction = Some(S02StoreMergeReductionOverride {
            owner_instance_id,
            original_body_length: owner_iterations,
            body_length: retained_iterations,
        });
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let candidate_request_record: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(candidate_request) => candidate_request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if candidate_request_record != candidate_request
            || !s02_fragment_identities_match(program, &candidate)
        {
            relation_rejections += 1;
            continue;
        }
        let candidate_relations = match s02_store_merge_relations(&candidate, &candidate_request) {
            Ok(relations) => relations,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if !s02_store_merge_relation_contract_preserved(
            program,
            &candidate,
            &original_relations,
            &candidate_relations,
            owner_instance_id,
        ) {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        let reduced_owner = candidate_relations
            .get(&owner_instance_id)
            .expect("the S02 relation contract checked the failure owner");
        return Ok(FragmentS02StoreMergeReductionResult {
            program: candidate,
            owner_instance_id,
            body_length_range: candidate_request_record.body_length_range,
            reduced_budget: retained_iterations as u64,
            original_random_body_site_count: owner_relation.random_body_instruction_count,
            reduced_random_body_site_count: reduced_owner.random_body_instruction_count,
            original_iteration_count: owner_iterations,
            reduced_iteration_count: reduced_owner.iterations_by_hart[0].len(),
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }

    Ok(FragmentS02StoreMergeReductionResult {
        program: program.clone(),
        owner_instance_id,
        body_length_range: original_range,
        reduced_budget: owner_iterations as u64,
        original_random_body_site_count: owner_relation.random_body_instruction_count,
        reduced_random_body_site_count: owner_relation.random_body_instruction_count,
        original_iteration_count: owner_iterations,
        reduced_iteration_count: owner_iterations,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

/// Check whether a freshly recomposed S02 candidate only removes complete
/// optional merge iterations from paired suffixes. This public predicate is
/// also used by the diff runner before it replays the candidate.
pub fn s02_store_merge_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest = serde_json::from_str(
        &original.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted original fragment request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate fragment request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let mut expected_candidate_request = original_request.clone();
    let Some(reduction) = candidate_request.s02_store_merge_reduction else {
        return Ok(false);
    };
    expected_candidate_request.s02_store_merge_reduction = Some(reduction);
    let original_owner_iterations = original
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
        .map(|fragment| fragment.body_length);
    let candidate_owner_iterations = candidate
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
        .map(|fragment| fragment.body_length);
    if original_request.s02_store_merge_reduction.is_some()
        || reduction.owner_instance_id != owner_instance_id
        || original_owner_iterations != Some(reduction.original_body_length)
        || candidate_owner_iterations != Some(reduction.body_length)
        || reduction.body_length == 0
        || reduction.body_length >= reduction.original_body_length
        || candidate_request.body_length_range != original_request.body_length_range
        || expected_candidate_request != candidate_request
        || original_request.randomization != FragmentRandomization::On
        || candidate_request.randomization != FragmentRandomization::On
        || !original_request.rng_scheme.uses_isolated_v5_behavior()
        || candidate_request.rng_scheme != original_request.rng_scheme
        || original.harts.len() != 2
        || candidate.harts.len() != 2
        || original.record.initial_data != candidate.record.initial_data
        || !s02_fragment_identities_match(original, candidate)
    {
        return Ok(false);
    }
    let original_relations = s02_store_merge_relations(original, &original_request)?;
    let candidate_relations = s02_store_merge_relations(candidate, &candidate_request)?;
    Ok(s02_store_merge_relation_contract_preserved(
        original,
        candidate,
        &original_relations,
        &candidate_relations,
        owner_instance_id,
    ))
}

/// Remap an S02 owner failure site through deletion of complete paired tail
/// iterations. The retained INIT/BODY prefix keeps its ordinal; the fixed
/// RESTORE/DONE suffix shifts by the number of removed owner BODY sites. An
/// ordinal inside the deleted tail has no mapping. The mapping is exposed only
/// after independently rebuilding both manifests and checking the candidate's
/// byte-source and readback-consumer contract.
pub fn s02_store_merge_remap_ordinal(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
    hart_id: u32,
    original_ordinal: usize,
) -> Result<Option<usize>, FragmentValidationError> {
    if !s02_store_merge_candidate_preserves(original, candidate, owner_instance_id)? {
        return Ok(None);
    }
    let original_request: FragmentProgramRequest = serde_json::from_str(
        &original.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    let original_relations = s02_store_merge_relations(original, &original_request)?;
    let candidate_relations = s02_store_merge_relations(candidate, &candidate_request)?;
    let (Some(before), Some(after)) = (
        original_relations.get(&owner_instance_id),
        candidate_relations.get(&owner_instance_id),
    ) else {
        return Ok(None);
    };
    let hart = usize::try_from(hart_id).map_err(|_| failure("S02 remap hart is invalid"))?;
    let (Some(old_seal), Some(new_seal)) = (before.seals.get(hart), after.seals.get(hart)) else {
        return Ok(None);
    };
    if original_ordinal >= old_seal.end {
        return Ok(None);
    }
    let mapped = if original_ordinal < old_seal.body_start {
        original_ordinal
    } else if original_ordinal < new_seal.body_end {
        original_ordinal
    } else if original_ordinal < old_seal.body_end {
        return Ok(None);
    } else {
        new_seal
            .body_end
            .checked_add(original_ordinal - old_seal.body_end)
            .ok_or_else(|| failure("S02 remapped suffix ordinal overflows"))?
    };
    let (Some(old_manifest), Some(new_manifest), Some(old_roles), Some(new_roles)) = (
        before.instruction_manifest.get(hart),
        after.instruction_manifest.get(hart),
        before.instruction_roles.get(hart),
        after.instruction_roles.get(hart),
    ) else {
        return Ok(None);
    };
    let (Some(old_instruction), Some(new_instruction), Some(old_role), Some(new_role)) = (
        old_manifest.get(original_ordinal),
        new_manifest.get(mapped),
        old_roles.get(original_ordinal),
        new_roles.get(mapped),
    ) else {
        return Ok(None);
    };
    if old_instruction != new_instruction || old_role != new_role {
        return Ok(None);
    }
    Ok(Some(mapped))
}

/// Recompose an S06 candidate with a narrow per-instance override. The
/// request-wide BODY range remains byte-for-byte unchanged, so only complete
/// tail owner-pressure iterations in the selected false-sharing instance can
/// disappear. Scene/access evidence and the normal sealed validator are
/// rebuilt for both harts before the caller's failure predicate is evaluated.
pub fn reduce_s06_false_sharing_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS06FalseSharingReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2
        || request.randomization != FragmentRandomization::On
        || !request.rng_scheme.uses_isolated_v10_behavior()
        || request.body_length_range.max == 0
        || request.s06_false_sharing_reduction.is_some()
    {
        return Err(FragmentReductionError::Validation(failure(
            "S06 reducer requires two harts, active V10+ randomization and an unreduced positive-budget request",
        )));
    }
    let original_relations = s06_false_sharing_relations(program, &request)
        .map_err(FragmentReductionError::Validation)?;
    let Some(owner_relation) = original_relations.get(&owner_instance_id) else {
        return Err(FragmentReductionError::Validation(failure(
            "S06 owner lacks complete typed owner/JOIN/peer-consumer evidence",
        )));
    };
    let original_iterations = owner_relation.owner_iterations[0].len();
    if original_iterations <= 1 {
        if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
            return Err(FragmentReductionError::OriginalDoesNotMatch);
        }
        return Ok(FragmentS06FalseSharingReductionResult {
            program: program.clone(),
            owner_instance_id,
            original_iteration_count: original_iterations,
            reduced_iteration_count: original_iterations,
            original_random_body_site_count: owner_relation.random_body_instruction_count,
            reduced_random_body_site_count: owner_relation.random_body_instruction_count,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for body_length in 1..original_iterations {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.s06_false_sharing_reduction =
            Some(S06FalseSharingReductionOverride {
                owner_instance_id,
                body_length,
            });
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let persisted_request: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(request) => request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if persisted_request != candidate_request
            || !s06_fragment_identities_match(program, &candidate)
        {
            relation_rejections += 1;
            continue;
        }
        let candidate_relations = match s06_false_sharing_relations(&candidate, &candidate_request)
        {
            Ok(relations) => relations,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if !s06_false_sharing_relation_contract_preserved(
            program,
            &candidate,
            &original_relations,
            &candidate_relations,
            owner_instance_id,
        ) {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        let reduced_owner = candidate_relations
            .get(&owner_instance_id)
            .expect("S06 relation contract checked the owner instance");
        return Ok(FragmentS06FalseSharingReductionResult {
            program: candidate,
            owner_instance_id,
            original_iteration_count: original_iterations,
            reduced_iteration_count: reduced_owner.owner_iterations[0].len(),
            original_random_body_site_count: owner_relation.random_body_instruction_count,
            reduced_random_body_site_count: reduced_owner.random_body_instruction_count,
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }

    Ok(FragmentS06FalseSharingReductionResult {
        program: program.clone(),
        owner_instance_id,
        original_iteration_count: original_iterations,
        reduced_iteration_count: original_iterations,
        original_random_body_site_count: owner_relation.random_body_instruction_count,
        reduced_random_body_site_count: owner_relation.random_body_instruction_count,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

/// Independently gate a freshly recomposed S06 candidate. The request-wide
/// operation range cannot change; the only permitted request delta is a
/// positive smaller iteration count for this exact S06 instance.
pub fn s06_false_sharing_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest = serde_json::from_str(
        &original.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let mut expected = original_request.clone();
    let Some(reduction) = candidate_request.s06_false_sharing_reduction else {
        return Ok(false);
    };
    if reduction.owner_instance_id != owner_instance_id
        || reduction.body_length == 0
        || original_request.s06_false_sharing_reduction.is_some()
        || original_request.randomization != FragmentRandomization::On
        || !original_request.rng_scheme.uses_isolated_v10_behavior()
        || candidate_request.rng_scheme != original_request.rng_scheme
        || candidate_request.body_length_range != original_request.body_length_range
        || candidate_request.randomization != original_request.randomization
        || candidate_request.hart_count != 2
        || original.harts.len() != 2
        || candidate.harts.len() != 2
    {
        return Ok(false);
    }
    expected.s06_false_sharing_reduction = Some(reduction);
    if expected != candidate_request || !s06_fragment_identities_match(original, candidate) {
        return Ok(false);
    }
    let original_relations = s06_false_sharing_relations(original, &original_request)?;
    let candidate_relations = s06_false_sharing_relations(candidate, &candidate_request)?;
    Ok(s06_false_sharing_relation_contract_preserved(
        original,
        candidate,
        &original_relations,
        &candidate_relations,
        owner_instance_id,
    ))
}

/// Recompose a focused B1 AddressLate candidate while retaining its complete
/// selector/address/target chain and removing only a paired suffix of complete
/// optional memory-access units from the owning `private-memory-mix` scene.
pub fn reduce_b1_address_late_access_units_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentB1AddressLateReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2
        || request.randomization != FragmentRandomization::On
        || !request.rng_scheme.uses_isolated_v5_behavior()
        || request.focus_dataflow_relation != Some(DataflowRelationGoal::AddressLate)
        || request.focus_memory_opcode.is_none()
        || request.body_length_range.max == 0
        || request.b1_address_late_reduction.is_some()
        || request.s06_false_sharing_reduction.is_some()
    {
        return Err(FragmentReductionError::Validation(failure(
            "B1 AddressLate reducer requires an unreduced two-hart V5+ focused private-memory request",
        )));
    }
    let original = b1_address_late_lifecycle_evidence(program, &request, owner_instance_id)
        .map_err(FragmentReductionError::Validation)?;
    if original.body_length <= 1 {
        if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
            return Err(FragmentReductionError::OriginalDoesNotMatch);
        }
        return Ok(FragmentB1AddressLateReductionResult {
            program: program.clone(),
            owner_instance_id,
            original_access_unit_count: original.body_length,
            reduced_access_unit_count: original.body_length,
            original_random_body_site_count: original
                .instruction_roles
                .iter()
                .flatten()
                .filter(|role| **role == FragmentInstructionRole::RandomBody)
                .count(),
            reduced_random_body_site_count: original
                .instruction_roles
                .iter()
                .flatten()
                .filter(|role| **role == FragmentInstructionRole::RandomBody)
                .count(),
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let original_random_body_site_count = original
        .instruction_roles
        .iter()
        .flatten()
        .filter(|role| **role == FragmentInstructionRole::RandomBody)
        .count();
    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for retained_units in 1..original.body_length {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.b1_address_late_reduction =
            Some(B1AddressLateReductionOverride {
                owner_instance_id,
                original_body_length: original.body_length,
                body_length: retained_units,
            });
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let persisted_request: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(request) => request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if persisted_request != candidate_request
            || !b1_fragment_identities_match(program, &candidate)
            || !b1_address_late_candidate_preserves(
                program,
                &candidate,
                owner_instance_id,
            )
            .unwrap_or(false)
        {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        let reduced = b1_address_late_lifecycle_evidence(
            &candidate,
            &candidate_request,
            owner_instance_id,
        )
        .map_err(FragmentReductionError::Validation)?;
        let reduced_random_body_site_count = reduced
            .instruction_roles
            .iter()
            .flatten()
            .filter(|role| **role == FragmentInstructionRole::RandomBody)
            .count();
        return Ok(FragmentB1AddressLateReductionResult {
            program: candidate,
            owner_instance_id,
            original_access_unit_count: original.body_length,
            reduced_access_unit_count: reduced.body_length,
            original_random_body_site_count,
            reduced_random_body_site_count,
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }

    Ok(FragmentB1AddressLateReductionResult {
        program: program.clone(),
        owner_instance_id,
        original_access_unit_count: original.body_length,
        reduced_access_unit_count: original.body_length,
        original_random_body_site_count,
        reduced_random_body_site_count: original_random_body_site_count,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

/// Independently gate a recomposed B1 AddressLate access-unit candidate. The
/// request-wide budget and all peer instances stay fixed; only a strict prefix
/// of complete per-hart RandomBody units may remain in the selected owner.
pub fn b1_address_late_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest = serde_json::from_str(
        &original.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let Some(reduction) = candidate_request.b1_address_late_reduction else {
        return Ok(false);
    };
    let mut expected_request = original_request.clone();
    if reduction.owner_instance_id != owner_instance_id
        || reduction.body_length == 0
        || reduction.body_length >= reduction.original_body_length
        || original_request.b1_address_late_reduction.is_some()
        || original_request.s06_false_sharing_reduction.is_some()
        || original_request.randomization != FragmentRandomization::On
        || !original_request.rng_scheme.uses_isolated_v5_behavior()
        || original_request.focus_dataflow_relation != Some(DataflowRelationGoal::AddressLate)
        || original_request.focus_memory_opcode.is_none()
        || candidate_request.rng_scheme != original_request.rng_scheme
        || candidate_request.body_length_range != original_request.body_length_range
        || candidate_request.randomization != original_request.randomization
        || candidate_request.hart_count != 2
        || original.harts.len() != 2
        || candidate.harts.len() != 2
    {
        return Ok(false);
    }
    expected_request.b1_address_late_reduction = Some(reduction);
    if expected_request != candidate_request || !b1_fragment_identities_match(original, candidate)
    {
        return Ok(false);
    }
    let original_evidence = b1_address_late_lifecycle_evidence(
        original,
        &original_request,
        owner_instance_id,
    )?;
    let candidate_evidence = b1_address_late_lifecycle_evidence(
        candidate,
        &candidate_request,
        owner_instance_id,
    )?;
    if reduction.original_body_length != original_evidence.body_length
        || reduction.body_length != candidate_evidence.body_length
        || candidate_evidence.body_length >= original_evidence.body_length
        || !b1_other_instances_match(original, candidate, owner_instance_id)
    {
        return Ok(false);
    }
    Ok(b1_address_late_relation_contract_preserved(
        original,
        candidate,
        owner_instance_id,
        &original_evidence,
        &candidate_evidence,
    ))
}

fn b1_fragment_identities_match(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
) -> bool {
    let identities = |program: &ComposedFragmentProgram| {
        program
            .record
            .fragments
            .iter()
            .map(|fragment| {
                (
                    fragment.instance_id,
                    fragment.order_index,
                    fragment.kind,
                    fragment.variant.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    identities(original) == identities(candidate)
}

/// Reduce one S07 known-image instance by removing complete paired tail
/// iterations. Every candidate is independently recomposed and must retain
/// the invariant byte image and at least one valid random AMOOR relation.
pub fn reduce_s07_known_image_iterations_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS07KnownImageReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2
        || request.hart_count != 2
        || request.randomization != FragmentRandomization::On
        || !request.rng_scheme.uses_isolated_v7_behavior()
        || request.amo_width_bytes_domain.is_empty()
        || request.s07_known_image_reduction.is_some()
        || request.s06_false_sharing_reduction.is_some()
        || request.b1_address_late_reduction.is_some()
    {
        return Err(FragmentReductionError::Validation(failure(
            "S07 reducer requires an unreduced two-hart V7+ randomized AMO request",
        )));
    }
    let original = s07_known_image_lifecycle_evidence(program, &request, owner_instance_id)
        .map_err(FragmentReductionError::Validation)?;
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }
    let original_random_body_site_count = s07_random_body_site_count(&original);
    if original.body_length <= 1 {
        return Ok(FragmentS07KnownImageReductionResult {
            program: program.clone(),
            owner_instance_id,
            original_iteration_count: original.body_length,
            reduced_iteration_count: original.body_length,
            original_random_body_site_count,
            reduced_random_body_site_count: original_random_body_site_count,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }
    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for retained_iterations in 1..original.body_length {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.s07_known_image_reduction = Some(S07KnownImageReductionOverride {
            owner_instance_id,
            original_body_length: original.body_length,
            body_length: retained_iterations,
        });
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        if serde_json::from_str::<FragmentProgramRequest>(
            &candidate.record.generator_request,
        )
        .is_err()
            || candidate.record.generator_request
                != serde_json::to_string(&candidate_request).unwrap_or_default()
            || !s07_known_image_candidate_preserves(program, &candidate, owner_instance_id)
                .unwrap_or(false)
        {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        let reduced = s07_known_image_lifecycle_evidence(
            &candidate,
            &candidate_request,
            owner_instance_id,
        )
        .map_err(FragmentReductionError::Validation)?;
        return Ok(FragmentS07KnownImageReductionResult {
            program: candidate,
            owner_instance_id,
            original_iteration_count: original.body_length,
            reduced_iteration_count: reduced.body_length,
            original_random_body_site_count,
            reduced_random_body_site_count: s07_random_body_site_count(&reduced),
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }
    Ok(FragmentS07KnownImageReductionResult {
        program: program.clone(),
        owner_instance_id,
        original_iteration_count: original.body_length,
        reduced_iteration_count: original.body_length,
        original_random_body_site_count,
        reduced_random_body_site_count: original_random_body_site_count,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

/// Independently gate a recomposed S07 known-image iteration candidate.
pub fn s07_known_image_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest = serde_json::from_str(
        &original.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let Some(reduction) = candidate_request.s07_known_image_reduction else {
        return Ok(false);
    };
    if reduction.owner_instance_id != owner_instance_id
        || reduction.body_length == 0
        || reduction.body_length >= reduction.original_body_length
        || original_request.s07_known_image_reduction.is_some()
        || original_request.s06_false_sharing_reduction.is_some()
        || original_request.b1_address_late_reduction.is_some()
        || original_request.randomization != FragmentRandomization::On
        || !original_request.rng_scheme.uses_isolated_v7_behavior()
        || original_request.amo_width_bytes_domain.is_empty()
        || candidate_request.rng_scheme != original_request.rng_scheme
        || candidate_request.body_length_range != original_request.body_length_range
        || candidate_request.randomization != original_request.randomization
        || candidate_request.hart_count != 2
        || original.harts.len() != 2
        || candidate.harts.len() != 2
    {
        return Ok(false);
    }
    let mut expected_request = original_request.clone();
    expected_request.s07_known_image_reduction = Some(reduction);
    if expected_request != candidate_request || !s07_fragment_identities_match(original, candidate)
    {
        return Ok(false);
    }
    let original_evidence =
        s07_known_image_lifecycle_evidence(original, &original_request, owner_instance_id)?;
    let candidate_evidence =
        s07_known_image_lifecycle_evidence(candidate, &candidate_request, owner_instance_id)?;
    if reduction.original_body_length != original_evidence.body_length
        || reduction.body_length != candidate_evidence.body_length
        || candidate_evidence.body_length >= original_evidence.body_length
        || !s07_other_instances_match(original, candidate, owner_instance_id)
    {
        return Ok(false);
    }
    Ok(s07_known_image_relation_contract_preserved(
        original,
        candidate,
        owner_instance_id,
        &original_evidence,
        &candidate_evidence,
    ))
}

#[derive(Clone, Debug, Deserialize)]
struct S21SceneEvidence {
    scene_ir_schema_version: u32,
    #[serde(default)]
    target_slots: Vec<S21TargetSlotEvidence>,
    #[serde(default)]
    emitter_spans: Vec<S21EmitterSpanEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct S21TargetSlotEvidence {
    family: String,
    hart_id: u32,
    #[serde(default)]
    sites: Vec<S21TargetSiteEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct S21TargetSiteEvidence {
    ordinal: usize,
    mnemonic: String,
}

#[derive(Clone, Debug, Deserialize)]
struct S21EmitterSpanEvidence {
    slot_id: String,
    hart_id: u32,
    first_ordinal: usize,
    end_ordinal: usize,
    traceable_instruction_count: usize,
    body_instruction_count: usize,
    random_body_instruction_count: usize,
    required_step_instruction_count: usize,
}

#[derive(Clone, Debug)]
struct S21FpHartEvidence {
    seal: FragmentHartSealRecord,
    instructions: Vec<String>,
    roles: Vec<FragmentInstructionRole>,
    targets: Vec<(usize, String, String)>,
    terminal_span: (usize, usize),
}

#[derive(Clone, Debug)]
struct S21FpRoundingEvidence {
    body_length: usize,
    harts: Vec<S21FpHartEvidence>,
    accesses: Vec<(u32, u32, String, u64, u8, bool, bool, bool)>,
    restores: Vec<(u32, String, Option<u64>, Option<u64>)>,
}

fn s21_fp_rounding_evidence(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
    owner_instance_id: u64,
) -> Result<S21FpRoundingEvidence, FragmentValidationError> {
    let owner = program
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
        .ok_or_else(|| failure("S21 FP-rounding owner is absent from the sealed program"))?;
    let descriptor: FragmentSpec = serde_json::from_str(&owner.descriptor_json)
        .map_err(|error| failure(format!("S21 owner descriptor is invalid: {error}")))?;
    descriptor
        .validate_for(request)
        .map_err(|error| failure(format!("S21 owner descriptor is invalid: {error}")))?;
    if owner.kind != FragmentKind::OrderedShared
        || owner.variant != "fp-rounding"
        || descriptor.instance_id != owner_instance_id
        || descriptor.kind != FragmentKind::OrderedShared
        || descriptor.variant != "fp-rounding"
        || descriptor.body_length != owner.body_length
        || descriptor.rng_scheme != request.rng_scheme
        || owner.seals.len() != 2
        || owner.instruction_manifest.len() != 2
        || owner.instruction_roles.len() != 2
    {
        return Err(failure("S21 owner lacks a valid two-hart V29 FP target-consumer capsule"));
    }
    let scene_json = owner.scene_ir_json.as_deref().ok_or_else(|| {
        failure(format!("S21 instance {owner_instance_id} has no persisted Scene evidence"))
    })?;
    let scene: S21SceneEvidence = serde_json::from_str(scene_json)
        .map_err(|error| failure(format!("S21 Scene evidence is invalid: {error}")))?;
    if scene.scene_ir_schema_version < 30 {
        return Err(failure("S21 reducer requires schema-30 V29 terminal-consumer evidence"));
    }

    let mut harts = Vec::with_capacity(2);
    for hart in 0..2usize {
        let seal = owner.seals[hart].clone();
        let instructions = owner.instruction_manifest[hart].clone();
        let roles = owner.instruction_roles[hart].clone();
        if seal.end != instructions.len()
            || seal.end != roles.len()
            || seal.body_start > seal.body_end
            || seal.body_end > seal.end
        {
            return Err(failure(format!("S21 h{hart} manifest boundaries are malformed")));
        }
        let mut slots = scene
            .target_slots
            .iter()
            .filter(|slot| slot.family == "FpArithmetic" && slot.hart_id == hart as u32);
        let slot = slots
            .next()
            .ok_or_else(|| failure(format!("S21 h{hart} has no typed FP target slot")))?;
        if slots.next().is_some() {
            return Err(failure(format!("S21 h{hart} has duplicate FP target slots")));
        }
        let mut targets = slot
            .sites
            .iter()
            .map(|site| {
                let assembly = instructions.get(site.ordinal).cloned().ok_or_else(|| {
                    failure(format!("S21 h{hart} target ordinal is outside its manifest"))
                })?;
                if site.ordinal < seal.body_start
                    || site.ordinal >= seal.body_end
                    || assembly.split_whitespace().next() != Some(site.mnemonic.as_str())
                {
                    return Err(failure(format!(
                        "S21 h{hart} FP target evidence does not bind its BODY instruction"
                    )));
                }
                Ok((site.ordinal, assembly, site.mnemonic.clone()))
            })
            .collect::<Result<Vec<_>, FragmentValidationError>>()?;
        targets.sort_by_key(|target| target.0);
        if targets.len() != descriptor.body_length || targets.is_empty() {
            return Err(failure(format!(
                "S21 h{hart} target count differs from its positive descriptor budget"
            )));
        }
        let spans = scene
            .emitter_spans
            .iter()
            .filter(|span| {
                span.slot_id == "fp-target-gpr-consumer" && span.hart_id == hart as u32
            })
            .collect::<Vec<_>>();
        let [span] = spans.as_slice() else {
            return Err(failure(format!(
                "S21 h{hart} lacks its unique V29 target/conversion/consumer span"
            )));
        };
        if span.end_ordinal.checked_sub(span.first_ordinal) != Some(3)
            || span.first_ordinal != targets.last().map(|target| target.0).unwrap_or(usize::MAX)
            || span.first_ordinal < seal.body_start
            || span.end_ordinal > seal.body_end
            || span.traceable_instruction_count != 3
            || span.body_instruction_count != 3
            || span.random_body_instruction_count != 2
            || span.required_step_instruction_count != 1
            || roles.get(span.first_ordinal) != Some(&FragmentInstructionRole::RandomBody)
            || roles.get(span.first_ordinal + 1) != Some(&FragmentInstructionRole::RequiredStep)
            || roles.get(span.first_ordinal + 2) != Some(&FragmentInstructionRole::RandomBody)
        {
            return Err(failure(format!(
                "S21 h{hart} terminal relation is not one target, conversion and ordinary consumer"
            )));
        }
        harts.push(S21FpHartEvidence {
            seal,
            instructions,
            roles,
            targets,
            terminal_span: (span.first_ordinal, span.end_ordinal),
        });
    }
    let mut accesses = owner
        .accesses
        .iter()
        .map(|access| {
            (
                access.hart_id,
                access.local_order,
                access.object_id.clone(),
                access.byte_offset,
                access.width_bytes,
                access.write,
                access.poll,
                access.invariant,
            )
        })
        .collect::<Vec<_>>();
    accesses.sort();
    let mut restores = owner
        .system
        .as_ref()
        .map(|system| {
            system
                .restoration
                .iter()
                .map(|restore| {
                    (
                        restore.hart_id,
                        restore.operation.clone(),
                        restore.byte_offset,
                        restore.value,
                    )
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    restores.sort();
    Ok(S21FpRoundingEvidence {
        body_length: descriptor.body_length,
        harts,
        accesses,
        restores,
    })
}

fn s21_fragment_identities_match(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
) -> bool {
    original.record.fragments.len() == candidate.record.fragments.len()
        && original
            .record
            .fragments
            .iter()
            .zip(&candidate.record.fragments)
            .all(|(before, after)| {
                before.instance_id == after.instance_id
                    && before.order_index == after.order_index
                    && before.kind == after.kind
                    && before.variant == after.variant
            })
}

fn s21_fp_rounding_relation_preserved(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
    before: &S21FpRoundingEvidence,
    after: &S21FpRoundingEvidence,
) -> bool {
    if after.body_length >= before.body_length
        || before.harts.len() != 2
        || after.harts.len() != 2
        || before.accesses != after.accesses
        || before.restores != after.restores
        || original.record.initial_data != candidate.record.initial_data
        || original.record.objects != candidate.record.objects
        || original.record.boundaries != candidate.record.boundaries
        || original.record.fragments.len() != candidate.record.fragments.len()
        || !original
            .record
            .fragments
            .iter()
            .zip(&candidate.record.fragments)
            .all(|(old, new)| {
                if old.instance_id != new.instance_id {
                    return false;
                }
                if old.instance_id != owner_instance_id {
                    return old == new;
                }
                old.kind == new.kind
                    && old.variant == new.variant
                    && old.order_index == new.order_index
                    && old.seed == new.seed
                    && old.rounds == new.rounds
                    && old.private_bases == new.private_bases
                    && old.shared_rw_base == new.shared_rw_base
                    && old.shared_rw_size == new.shared_rw_size
                    && old.control_words == new.control_words
                    && old.ready_words == new.ready_words
                    && old.done_words == new.done_words
                    && old.memory_reads == new.memory_reads
                    && old.memory_writes == new.memory_writes
            })
    {
        return false;
    }
    for (old, new) in before.harts.iter().zip(&after.harts) {
        if old.targets.len() != before.body_length
            || new.targets.len() != after.body_length
            || new.targets.len() >= old.targets.len()
            || old.targets[..new.targets.len()] != new.targets
            || old.seal.init_end != new.seal.init_end
            || old.seal.body_start != new.seal.body_start
            || old.instructions.get(..old.seal.body_start)
                != new.instructions.get(..new.seal.body_start)
            || old.roles.get(..old.seal.body_start) != new.roles.get(..new.seal.body_start)
            || old.instructions.get(old.seal.body_start..old.targets[0].0)
                != new.instructions.get(new.seal.body_start..new.targets[0].0)
            || old.roles.get(old.seal.body_start..old.targets[0].0)
                != new.roles.get(new.seal.body_start..new.targets[0].0)
            || old.instructions.get(old.terminal_span.1..old.seal.body_end)
                != new.instructions.get(new.terminal_span.1..new.seal.body_end)
            || old.roles.get(old.terminal_span.1..old.seal.body_end)
                != new.roles.get(new.terminal_span.1..new.seal.body_end)
            || old.instructions.get(old.seal.body_end..old.seal.end)
                != new.instructions.get(new.seal.body_end..new.seal.end)
            || old.roles.get(old.seal.body_end..old.seal.end)
                != new.roles.get(new.seal.body_end..new.seal.end)
            || old.terminal_span.1 - old.terminal_span.0 != 3
            || new.terminal_span.1 - new.terminal_span.0 != 3
            || old.terminal_span.0 != old.targets.last().map(|target| target.0).unwrap_or(usize::MAX)
            || new.terminal_span.0 != new.targets.last().map(|target| target.0).unwrap_or(usize::MAX)
        {
            return false;
        }
    }
    true
}

/// Recompose S21 while shortening only the owner's FP target prefix. Every
/// candidate retains a terminal V29 target/conversion/GPR-consumer relation;
/// fixed setup, cleanup, memory accesses and peer instances remain unchanged.
pub fn reduce_s21_fp_rounding_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS21FpRoundingReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2
        || request.hart_count != 2
        || request.randomization != FragmentRandomization::On
        || !request.rng_scheme.uses_isolated_v29_behavior()
        || request.s21_fp_rounding_reduction.is_some()
        || request.s06_false_sharing_reduction.is_some()
        || request.b1_address_late_reduction.is_some()
        || request.s07_known_image_reduction.is_some()
        || request.s05_access_reduction.is_some()
    {
        return Err(FragmentReductionError::Validation(failure(
            "S21 reducer requires an unreduced two-hart V29 randomized FP request",
        )));
    }
    let original = s21_fp_rounding_evidence(program, &request, owner_instance_id)
        .map_err(FragmentReductionError::Validation)?;
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }
    if original.body_length <= 1 || max_candidate_attempts == 0 {
        return Ok(FragmentS21FpRoundingReductionResult {
            program: program.clone(),
            owner_instance_id,
            original_target_count: original.body_length,
            reduced_target_count: original.body_length,
            original_terminal_relation_sites: 6,
            reduced_terminal_relation_sites: 6,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }
    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for body_length in 1..original.body_length {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.s21_fp_rounding_reduction = Some(S21FpRoundingReductionOverride {
            owner_instance_id,
            original_body_length: original.body_length,
            body_length,
        });
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let persisted_request: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(request) => request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if persisted_request != candidate_request
            || !s21_fragment_identities_match(program, &candidate)
        {
            relation_rejections += 1;
            continue;
        }
        let candidate_evidence = match s21_fp_rounding_evidence(
            &candidate,
            &candidate_request,
            owner_instance_id,
        ) {
            Ok(evidence) => evidence,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if candidate_evidence.body_length != body_length
            || !s21_fp_rounding_relation_preserved(
                program,
                &candidate,
                owner_instance_id,
                &original,
                &candidate_evidence,
            )
        {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        return Ok(FragmentS21FpRoundingReductionResult {
            program: candidate,
            owner_instance_id,
            original_target_count: original.body_length,
            reduced_target_count: candidate_evidence.body_length,
            original_terminal_relation_sites: 6,
            reduced_terminal_relation_sites: 6,
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }
    Ok(FragmentS21FpRoundingReductionResult {
        program: program.clone(),
        owner_instance_id,
        original_target_count: original.body_length,
        reduced_target_count: original.body_length,
        original_terminal_relation_sites: 6,
        reduced_terminal_relation_sites: 6,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

/// Independently gate a freshly recomposed S21 FP target-prefix candidate.
pub fn s21_fp_rounding_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest = serde_json::from_str(
        &original.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let Some(reduction) = candidate_request.s21_fp_rounding_reduction else {
        return Ok(false);
    };
    if reduction.owner_instance_id != owner_instance_id
        || reduction.body_length == 0
        || reduction.body_length >= reduction.original_body_length
        || original_request.s21_fp_rounding_reduction.is_some()
        || original_request.s06_false_sharing_reduction.is_some()
        || original_request.b1_address_late_reduction.is_some()
        || original_request.s07_known_image_reduction.is_some()
        || original_request.s05_access_reduction.is_some()
        || original_request.randomization != FragmentRandomization::On
        || !original_request.rng_scheme.uses_isolated_v29_behavior()
        || candidate_request.rng_scheme != original_request.rng_scheme
        || candidate_request.body_length_range != original_request.body_length_range
        || candidate_request.randomization != original_request.randomization
        || candidate_request.hart_count != 2
        || original.harts.len() != 2
        || candidate.harts.len() != 2
    {
        return Ok(false);
    }
    let mut expected_request = original_request.clone();
    expected_request.s21_fp_rounding_reduction = Some(reduction);
    if expected_request != candidate_request || !s21_fragment_identities_match(original, candidate)
    {
        return Ok(false);
    }
    let before = s21_fp_rounding_evidence(original, &original_request, owner_instance_id)?;
    let after = s21_fp_rounding_evidence(candidate, &candidate_request, owner_instance_id)?;
    if reduction.original_body_length != before.body_length
        || reduction.body_length != after.body_length
    {
        return Ok(false);
    }
    Ok(s21_fp_rounding_relation_preserved(
        original,
        candidate,
        owner_instance_id,
        &before,
        &after,
    ))
}

#[derive(Clone, Debug, Deserialize)]
struct B3SceneEvidence {
    scene_ir_schema_version: u32,
    #[serde(default)]
    emitter_spans: Vec<B3EmitterSpanEvidence>,
    #[serde(default)]
    dataflow_sites: Vec<B3DataflowSiteEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct B3EmitterSpanEvidence {
    slot_id: String,
    hart_id: u32,
    first_ordinal: usize,
    end_ordinal: usize,
    traceable_instruction_count: usize,
    body_instruction_count: usize,
    random_body_instruction_count: usize,
    required_step_instruction_count: usize,
}

#[derive(Clone, Debug, Deserialize)]
struct B3DataflowSiteEvidence {
    hart_id: u32,
    ordinal: usize,
    mnemonic: String,
    #[serde(default)]
    roles: Vec<String>,
    #[serde(default)]
    related_sites: Vec<B3InstructionRefEvidence>,
    #[serde(default)]
    stage_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
struct B3InstructionRefEvidence {
    hart_id: u32,
    ordinal: usize,
}

#[derive(Clone, Debug)]
struct B3HartEvidence {
    seal: FragmentHartSealRecord,
    instructions: Vec<String>,
    roles: Vec<FragmentInstructionRole>,
    consumer_chain: Vec<(usize, String)>,
    span: (usize, usize),
}

#[derive(Clone, Debug)]
struct B3RuntimeInitEvidence {
    body_length: usize,
    consumer_budget: usize,
    harts: Vec<B3HartEvidence>,
    accesses: Vec<(u32, u32, String, u64, u8, bool, bool, bool)>,
}

fn b3_runtime_init_evidence(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
    owner_instance_id: u64,
) -> Result<B3RuntimeInitEvidence, FragmentValidationError> {
    let owner = program
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
        .ok_or_else(|| failure("B3 stable-update owner is absent from the sealed program"))?;
    let descriptor: FragmentSpec = serde_json::from_str(&owner.descriptor_json)
        .map_err(|error| failure(format!("B3 owner descriptor is invalid: {error}")))?;
    descriptor
        .validate_for(request)
        .map_err(|error| failure(format!("B3 owner descriptor is invalid: {error}")))?;
    let span_id = match owner.variant.as_str() {
        "runtime-init-invariant" => "b3-runtime-init-result-consumer",
        "invariant-shared-update" | "mixed-width-mirror" | "same-value-echo" => {
            "b3-stable-update-result-consumer"
        }
        _ => return Err(failure("B3 owner has no reducible stable-update consumer slot")),
    };
    if owner.kind != FragmentKind::StableUpdate
        || descriptor.instance_id != owner_instance_id
        || descriptor.kind != FragmentKind::StableUpdate
        || descriptor.variant.as_str() != owner.variant.as_str()
        || descriptor.body_length != owner.body_length
        || descriptor.rng_scheme != request.rng_scheme
        || owner.seals.len() != 2
        || owner.instruction_manifest.len() != 2
        || owner.instruction_roles.len() != 2
        || (owner.variant == "runtime-init-invariant"
            && !request.admits_fp_target_gpr_consumer(&descriptor))
    {
        return Err(failure("B3 owner lacks a valid two-hart stable-update result-consumer slot"));
    }
    let scene_json = owner.scene_ir_json.as_deref().ok_or_else(|| {
        failure(format!("B3 instance {owner_instance_id} has no persisted Scene evidence"))
    })?;
    let scene: B3SceneEvidence = serde_json::from_str(scene_json)
        .map_err(|error| failure(format!("B3 Scene evidence is invalid: {error}")))?;
    if scene.scene_ir_schema_version < 29 {
        return Err(failure("B3 reducer requires schema-29 stable-update consumer evidence"));
    }
    let expected_budget = request
        .b3_runtime_init_invariant_reduction
        .filter(|reduction| reduction.owner_instance_id == owner_instance_id)
        .map_or(descriptor.body_length, |reduction| reduction.consumer_budget);
    if expected_budget == 0 {
        return Err(failure("B3 reducer requires a positive result-consumer chain"));
    }

    let mut harts = Vec::with_capacity(2);
    for hart in 0..2usize {
        let seal = owner.seals[hart].clone();
        let instructions = owner.instruction_manifest[hart].clone();
        let roles = owner.instruction_roles[hart].clone();
        if seal.end != instructions.len()
            || seal.end != roles.len()
            || seal.body_start > seal.body_end
            || seal.body_end > seal.end
        {
            return Err(failure(format!("B3 h{hart} manifest boundaries are malformed")));
        }
        let spans = scene
            .emitter_spans
            .iter()
            .filter(|span| {
                span.slot_id == span_id && span.hart_id == hart as u32
            })
            .collect::<Vec<_>>();
        let [span] = spans.as_slice() else {
            return Err(failure(format!("B3 h{hart} lacks its unique result-consumer span")));
        };
        if span.first_ordinal >= span.end_ordinal
            || span.end_ordinal > seal.body_end
            || span.first_ordinal < seal.body_start
            || span.end_ordinal > instructions.len()
            || span.end_ordinal - span.first_ordinal != expected_budget
            || span.traceable_instruction_count != expected_budget
            || span.body_instruction_count != expected_budget
            || span.random_body_instruction_count != expected_budget
            || span.required_step_instruction_count != 0
            || roles[span.first_ordinal..span.end_ordinal]
                .iter()
                .any(|role| *role != FragmentInstructionRole::RandomBody)
        {
            return Err(failure(format!("B3 h{hart} consumer span/budget is malformed")));
        }

        let mut by_ordinal = BTreeMap::new();
        for site in scene.dataflow_sites.iter().filter(|site| site.hart_id == hart as u32) {
            if site.ordinal >= instructions.len()
                || instructions[site.ordinal].split_whitespace().next()
                    != Some(site.mnemonic.as_str())
                || by_ordinal.insert(site.ordinal, site).is_some()
            {
                return Err(failure(format!("B3 h{hart} has duplicate or unbound dataflow evidence")));
            }
        }
        let mut chain = Vec::with_capacity(expected_budget);
        let mut predecessor = None;
        for ordinal in span.first_ordinal..span.end_ordinal {
            let site = by_ordinal.get(&ordinal).ok_or_else(|| {
                failure(format!("B3 consumer h{hart}:o{ordinal} lacks dataflow evidence"))
            })?;
            if !site.roles.iter().any(|role| role == "Consumer")
                || site.stage_id.as_deref() != Some(span_id)
            {
                return Err(failure(format!("B3 consumer h{hart}:o{ordinal} has the wrong dataflow role")));
            }
            let mut sources = site
                .related_sites
                .iter()
                .filter(|related| related.hart_id == hart as u32)
                .map(|related| related.ordinal)
                .collect::<Vec<_>>();
            sources.sort_unstable();
            sources.dedup();
            if sources.len() != 1 || predecessor.is_some_and(|previous| sources[0] != previous) {
                return Err(failure(format!("B3 consumer h{hart}:o{ordinal} is not linked to its exact predecessor")));
            }
            let source = sources[0];
            if source >= ordinal {
                return Err(failure(format!("B3 consumer h{hart}:o{ordinal} has a non-prior producer")));
            }
            if predecessor.is_none() {
                let target_site = by_ordinal.get(&source).ok_or_else(|| {
                    failure(format!("B3 h{hart} initial consumer has no recorded producer site"))
                })?;
                if source < seal.body_start
                    || source >= span.first_ordinal
                    || roles[source] != FragmentInstructionRole::RequiredStep
                    || !target_site.roles.iter().any(|role| role == "Producer")
                    || target_site.stage_id.as_deref()
                        != Some(span_id)
                {
                    return Err(failure(format!("B3 h{hart} consumer is not linked to its fixed update result")));
                }
                let target_accesses = owner.accesses.iter().filter(|access| {
                    access.hart_id == hart as u32
                        && access.traceable_ordinal == source
                        && !access.poll
                        && access.byte_offset >= owner.shared_rw_base
                        && access
                            .byte_offset
                            .checked_add(u64::from(access.width_bytes))
                            .zip(owner.shared_rw_base.checked_add(owner.shared_rw_size))
                            .is_some_and(|(end, shared_end)| end <= shared_end)
                }).collect::<Vec<_>>();
                if target_accesses.is_empty() {
                    return Err(failure(format!("B3 h{hart} producer is not a recorded invariant load/store update")));
                }
            }
            chain.push((ordinal, instructions[ordinal].clone()));
            predecessor = Some(ordinal);
        }
        harts.push(B3HartEvidence {
            seal,
            instructions,
            roles,
            consumer_chain: chain,
            span: (span.first_ordinal, span.end_ordinal),
        });
    }
    if scene
        .emitter_spans
        .iter()
        .filter(|span| span.slot_id == span_id)
        .count()
        != 2
    {
        return Err(failure("B3 Scene contains missing or foreign result-consumer spans"));
    }
    let mut accesses = owner
        .accesses
        .iter()
        .map(|access| (
            access.hart_id,
            access.local_order,
            access.object_id.clone(),
            access.byte_offset,
            access.width_bytes,
            access.write,
            access.poll,
            access.invariant,
        ))
        .collect::<Vec<_>>();
    accesses.sort();
    Ok(B3RuntimeInitEvidence {
        body_length: descriptor.body_length,
        consumer_budget: expected_budget,
        harts,
        accesses,
    })
}

fn b3_instructions_without_span(instructions: &[String], span: (usize, usize)) -> Option<Vec<String>> {
    if span.0 > span.1 || span.1 > instructions.len() {
        return None;
    }
    let mut kept = Vec::with_capacity(instructions.len() - (span.1 - span.0));
    kept.extend_from_slice(&instructions[..span.0]);
    kept.extend_from_slice(&instructions[span.1..]);
    Some(kept)
}

fn b3_roles_without_span(
    roles: &[FragmentInstructionRole],
    span: (usize, usize),
) -> Option<Vec<FragmentInstructionRole>> {
    if span.0 > span.1 || span.1 > roles.len() {
        return None;
    }
    let mut kept = Vec::with_capacity(roles.len() - (span.1 - span.0));
    kept.extend_from_slice(&roles[..span.0]);
    kept.extend_from_slice(&roles[span.1..]);
    Some(kept)
}

fn b3_runtime_init_relation_preserved(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
    before: &B3RuntimeInitEvidence,
    after: &B3RuntimeInitEvidence,
) -> bool {
    if after.consumer_budget >= before.consumer_budget
        || before.harts.len() != 2
        || after.harts.len() != 2
        || before.body_length != after.body_length
        || before.accesses != after.accesses
        || original.record.initial_data != candidate.record.initial_data
        || original.record.objects != candidate.record.objects
        || original.record.boundaries != candidate.record.boundaries
        || original.record.fragments.len() != candidate.record.fragments.len()
        || !original.record.fragments.iter().zip(&candidate.record.fragments).all(|(old, new)| {
            if old.instance_id != new.instance_id {
                return false;
            }
            if old.instance_id != owner_instance_id {
                let mut old_normalized = old.clone();
                let mut new_normalized = new.clone();
                new_normalized.start_ordinals = old_normalized.start_ordinals.clone();
                return old_normalized == new_normalized;
            }
            old.kind == new.kind
                && old.variant == new.variant
                && old.order_index == new.order_index
                && old.start_ordinals == new.start_ordinals
                && old.seed == new.seed
                && old.body_length == new.body_length
                && old.rounds == new.rounds
                && old.descriptor_json == new.descriptor_json
                && old.private_bases == new.private_bases
                && old.shared_rw_base == new.shared_rw_base
                && old.shared_rw_size == new.shared_rw_size
                && old.shared_access == new.shared_access
                && old.internal_join == new.internal_join
                && old.control_words == new.control_words
                && old.ready_words == new.ready_words
                && old.done_words == new.done_words
                && old.writable_registers == new.writable_registers
                && old.readonly_registers == new.readonly_registers
                && old.temp_registers == new.temp_registers
                && old.address_registers == new.address_registers
                && old.memory_writes == new.memory_writes
                && old.memory_reads == new.memory_reads
                && old.accesses == new.accesses
                && old.dynamic_accesses == new.dynamic_accesses
                && old.system == new.system
        })
    {
        return false;
    }
    for (old, new) in before.harts.iter().zip(&after.harts) {
        if new.consumer_chain.len() >= old.consumer_chain.len()
            || old.consumer_chain.len() != before.consumer_budget
            || new.consumer_chain.len() != after.consumer_budget
            || old.consumer_chain[..new.consumer_chain.len()] != new.consumer_chain
            || old.seal.init_end != new.seal.init_end
            || old.seal.body_start != new.seal.body_start
            || old.instructions.get(..old.span.0) != new.instructions.get(..new.span.0)
            || old.roles.get(..old.span.0) != new.roles.get(..new.span.0)
            || b3_instructions_without_span(&old.instructions, old.span)
                != b3_instructions_without_span(&new.instructions, new.span)
            || b3_roles_without_span(&old.roles, old.span)
                != b3_roles_without_span(&new.roles, new.span)
            || old.instructions.get(old.seal.body_end..old.seal.end)
                != new.instructions.get(new.seal.body_end..new.seal.end)
            || old.roles.get(old.seal.body_end..old.seal.end)
                != new.roles.get(new.seal.body_end..new.seal.end)
        {
            return false;
        }
    }
    true
}

/// Recompose B3 with a shorter owner-local consumer prefix. The stable-update
/// BODY, INIT K image, every shared access/write event and readback remain fixed.
pub fn reduce_b3_runtime_init_invariant_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentB3RuntimeInitInvariantReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2
        || request.hart_count != 2
        || request.randomization != FragmentRandomization::On
        || request.b3_runtime_init_invariant_reduction.is_some()
        || request.s06_false_sharing_reduction.is_some()
        || request.b1_address_late_reduction.is_some()
        || request.s07_known_image_reduction.is_some()
        || request.s05_access_reduction.is_some()
        || request.s21_fp_rounding_reduction.is_some()
    {
        return Err(FragmentReductionError::Validation(failure(
            "B3 reducer requires an unreduced two-hart randomized runtime-init request",
        )));
    }
    let original = b3_runtime_init_evidence(program, &request, owner_instance_id)
        .map_err(FragmentReductionError::Validation)?;
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }
    let original_linked_site_count = original.consumer_budget.saturating_mul(2);
    if original.consumer_budget <= 1 || max_candidate_attempts == 0 {
        return Ok(FragmentB3RuntimeInitInvariantReductionResult {
            program: program.clone(),
            owner_instance_id,
            original_consumer_budget: original.consumer_budget,
            reduced_consumer_budget: original.consumer_budget,
            original_linked_site_count,
            reduced_linked_site_count: original_linked_site_count,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }
    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for consumer_budget in 1..original.consumer_budget {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.b3_runtime_init_invariant_reduction =
            Some(B3RuntimeInitInvariantReductionOverride {
                owner_instance_id,
                original_consumer_budget: original.consumer_budget,
                consumer_budget,
            });
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let persisted_request: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(request) => request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if persisted_request != candidate_request
            || !s21_fragment_identities_match(program, &candidate)
        {
            relation_rejections += 1;
            continue;
        }
        let candidate_evidence = match b3_runtime_init_evidence(
            &candidate,
            &candidate_request,
            owner_instance_id,
        ) {
            Ok(evidence) => evidence,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if candidate_evidence.consumer_budget != consumer_budget
            || !b3_runtime_init_relation_preserved(
                program,
                &candidate,
                owner_instance_id,
                &original,
                &candidate_evidence,
            )
        {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        return Ok(FragmentB3RuntimeInitInvariantReductionResult {
            program: candidate,
            owner_instance_id,
            original_consumer_budget: original.consumer_budget,
            reduced_consumer_budget: candidate_evidence.consumer_budget,
            original_linked_site_count,
            reduced_linked_site_count: candidate_evidence.consumer_budget.saturating_mul(2),
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }
    Ok(FragmentB3RuntimeInitInvariantReductionResult {
        program: program.clone(),
        owner_instance_id,
        original_consumer_budget: original.consumer_budget,
        reduced_consumer_budget: original.consumer_budget,
        original_linked_site_count,
        reduced_linked_site_count: original_linked_site_count,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

/// Independently gate a recomposed B3 candidate and reject any change outside
/// the paired recursive result-consumer prefix.
pub fn b3_runtime_init_invariant_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest = serde_json::from_str(
        &original.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let Some(reduction) = candidate_request.b3_runtime_init_invariant_reduction else {
        return Ok(false);
    };
    if reduction.owner_instance_id != owner_instance_id
        || reduction.consumer_budget == 0
        || reduction.consumer_budget >= reduction.original_consumer_budget
        || original_request.b3_runtime_init_invariant_reduction.is_some()
        || original_request.s06_false_sharing_reduction.is_some()
        || original_request.b1_address_late_reduction.is_some()
        || original_request.s07_known_image_reduction.is_some()
        || original_request.s05_access_reduction.is_some()
        || original_request.s21_fp_rounding_reduction.is_some()
        || original_request.randomization != FragmentRandomization::On
        || candidate_request.rng_scheme != original_request.rng_scheme
        || candidate_request.body_length_range != original_request.body_length_range
        || candidate_request.randomization != original_request.randomization
        || candidate_request.hart_count != 2
        || original.harts.len() != 2
        || candidate.harts.len() != 2
    {
        return Ok(false);
    }
    let mut expected_request = original_request.clone();
    expected_request.b3_runtime_init_invariant_reduction = Some(reduction);
    if expected_request != candidate_request || !s21_fragment_identities_match(original, candidate) {
        return Ok(false);
    }
    let before = b3_runtime_init_evidence(original, &original_request, owner_instance_id)?;
    let after = b3_runtime_init_evidence(candidate, &candidate_request, owner_instance_id)?;
    if reduction.original_consumer_budget != before.consumer_budget
        || reduction.consumer_budget != after.consumer_budget
    {
        return Ok(false);
    }
    Ok(b3_runtime_init_relation_preserved(
        original,
        candidate,
        owner_instance_id,
        &before,
        &after,
    ))
}

/// Reduce the post-update GPR consumer chain for B3 stable-update variants
/// whose invariant memory core is kept byte-for-byte fixed.
pub fn reduce_b3_stable_update_consumer_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    failure_predicate: F,
) -> Result<FragmentB3StableUpdateConsumerReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    reduce_b3_runtime_init_invariant_preserving_failure(
        program,
        owner_instance_id,
        max_candidate_attempts,
        failure_predicate,
    )
}

/// Recheck a B3 stable-update consumer candidate independently before replay.
pub fn b3_stable_update_consumer_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    b3_runtime_init_invariant_candidate_preserves(original, candidate, owner_instance_id)
}

#[derive(Clone, Debug, Deserialize)]
struct S22SceneEvidence {
    scene_ir_schema_version: u32,
    #[serde(default)]
    emitter_spans: Vec<S22EmitterSpanEvidence>,
    #[serde(default)]
    dataflow_sites: Vec<S22DataflowSiteEvidence>,
    #[serde(default)]
    target_slots: Vec<serde_json::Value>,
    #[serde(default)]
    vector_private_memory_round_trip: Option<S22VectorPrivateMemoryRoundTripEvidence>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
struct S22EmitterSpanEvidence {
    slot_id: String,
    hart_id: u32,
    first_ordinal: usize,
    end_ordinal: usize,
    traceable_instruction_count: usize,
    body_instruction_count: usize,
    random_body_instruction_count: usize,
    required_step_instruction_count: usize,
    #[serde(default)]
    poll_instruction_count: usize,
    #[serde(default)]
    expected_trap_instruction_count: usize,
    #[serde(default)]
    retry_instruction_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
struct S22DataflowSiteEvidence {
    hart_id: u32,
    ordinal: usize,
    mnemonic: String,
    #[serde(default)]
    roles: Vec<String>,
    #[serde(default)]
    related_sites: Vec<S22InstructionRefEvidence>,
    #[serde(default)]
    stage_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
struct S22InstructionRefEvidence {
    hart_id: u32,
    ordinal: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
struct S22VectorPrivateMemoryRoundTripEvidence {
    slot_id: String,
    hart_relations: Vec<S22VectorPrivateMemoryHartEvidence>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
struct S22VectorPrivateMemoryHartEvidence {
    hart_id: u32,
    slot_first_ordinal: usize,
    slot_end_ordinal: usize,
    vector_source_producer_ordinal: usize,
    vector_source_register: u8,
    vector_store_ordinal: usize,
    byte_offset: u64,
    width_bytes: u8,
    vector_load_ordinal: usize,
    vector_load_register: u8,
    vector_consumer_ordinal: usize,
    vector_consumer_mnemonic: String,
    vector_consumer_destination_register: u8,
}

#[derive(Clone, Debug)]
struct S22HartEvidence {
    seal: FragmentHartSealRecord,
    instructions: Vec<String>,
    roles: Vec<FragmentInstructionRole>,
    span: (usize, usize),
    recursive_chain: Vec<(usize, String)>,
    loadback_ordinal: usize,
}

#[derive(Clone, Debug)]
struct S22VectorFrozenEvidence {
    body_length: usize,
    consumer_budget: usize,
    harts: Vec<S22HartEvidence>,
    accesses: Vec<FragmentAccessRecord>,
    dynamic_accesses: Vec<FragmentDynamicAccessRecord>,
    polls: Vec<FragmentPollRecord>,
    retries: Vec<riscv_instruction_types::FragmentRetryRecord>,
    vector_target_slots: Vec<serde_json::Value>,
    vector_round_trip: S22VectorPrivateMemoryRoundTripEvidence,
}

const S22_VECTOR_GPR_CONSUMER_SPAN: &str = "vector-post-restore-gpr-consumer";
const S22_VECTOR_GPR_CONSUMER_STAGE: &str = "vector-gpr-consumer-tail";

fn s22_vector_frozen_evidence(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
    owner_instance_id: u64,
) -> Result<S22VectorFrozenEvidence, FragmentValidationError> {
    let owner = program
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
        .ok_or_else(|| failure("S22 vector-frozen owner is absent from the sealed program"))?;
    let descriptor: FragmentSpec = serde_json::from_str(&owner.descriptor_json)
        .map_err(|error| failure(format!("S22 owner descriptor is invalid: {error}")))?;
    descriptor
        .validate_for(request)
        .map_err(|error| failure(format!("S22 owner descriptor is invalid: {error}")))?;
    if owner.kind != FragmentKind::OrderedShared
        || owner.variant != "vector-frozen"
        || descriptor.instance_id != owner_instance_id
        || descriptor.kind != FragmentKind::OrderedShared
        || descriptor.variant != "vector-frozen"
        || descriptor.body_length != owner.body_length
        || descriptor.rng_scheme != request.rng_scheme
        || owner.seals.len() != 2
        || owner.instruction_manifest.len() != 2
        || owner.instruction_roles.len() != 2
        || !request.admits_vector_frozen_gpr_consumer_tail(&descriptor)
    {
        return Err(failure("S22 owner lacks a valid two-hart V30 vector consumer tail"));
    }
    let scene_json = owner.scene_ir_json.as_deref().ok_or_else(|| {
        failure(format!("S22 instance {owner_instance_id} has no persisted Scene evidence"))
    })?;
    let scene: S22SceneEvidence = serde_json::from_str(scene_json)
        .map_err(|error| failure(format!("S22 Scene evidence is invalid: {error}")))?;
    if scene.scene_ir_schema_version < 34 {
        return Err(failure("S22 reducer requires schema-34 V30 vector-tail evidence"));
    }
    let vector_round_trip = scene.vector_private_memory_round_trip.ok_or_else(|| {
        failure("S22 reducer requires the complete V15 vector/private-byte round-trip relation")
    })?;
    if vector_round_trip.slot_id != "vector-private-roundtrip"
        || vector_round_trip.hart_relations.len() != 2
        || vector_round_trip
            .hart_relations
            .iter()
            .enumerate()
            .any(|(hart, relation)| relation.hart_id != hart as u32)
    {
        return Err(failure("S22 Scene has malformed V15 full-register byte-source evidence"));
    }
    let vector_target_slots = scene
        .target_slots
        .iter()
        .filter(|slot| {
            slot.get("family").and_then(serde_json::Value::as_str)
                == Some("VectorArithmetic")
        })
        .cloned()
        .collect::<Vec<_>>();
    if vector_target_slots.is_empty() {
        return Err(failure("S22 Scene has no materialized vector probe target slots"));
    }
    let consumer_budget = descriptor.vector_frozen_gpr_consumer_body_budget;
    if consumer_budget == 0 {
        return Err(failure("S22 reducer requires a positive post-restore GPR consumer tail"));
    }

    let mut harts = Vec::with_capacity(2);
    for hart in 0..2usize {
        let seal = owner.seals[hart].clone();
        let instructions = owner.instruction_manifest[hart].clone();
        let roles = owner.instruction_roles[hart].clone();
        if seal.end != instructions.len()
            || seal.end != roles.len()
            || seal.body_start > seal.body_end
            || seal.body_end > seal.end
        {
            return Err(failure(format!("S22 h{hart} manifest boundaries are malformed")));
        }
        let spans = scene
            .emitter_spans
            .iter()
            .filter(|span| {
                span.slot_id == S22_VECTOR_GPR_CONSUMER_SPAN && span.hart_id == hart as u32
            })
            .collect::<Vec<_>>();
        let [span] = spans.as_slice() else {
            return Err(failure(format!("S22 h{hart} lacks its unique post-restore GPR tail span")));
        };
        if span.first_ordinal >= span.end_ordinal
            || span.end_ordinal > seal.body_end
            || span.first_ordinal < seal.body_start
            || span.end_ordinal > instructions.len()
            || span.end_ordinal - span.first_ordinal != consumer_budget
            || span.traceable_instruction_count != consumer_budget
            || span.body_instruction_count != consumer_budget
            || span.random_body_instruction_count != consumer_budget
            || span.required_step_instruction_count != 0
            || span.poll_instruction_count != 0
            || span.expected_trap_instruction_count != 0
            || span.retry_instruction_count != 0
            || roles[span.first_ordinal..span.end_ordinal]
                .iter()
                .any(|role| *role != FragmentInstructionRole::RandomBody)
        {
            return Err(failure(format!("S22 h{hart} consumer span/budget is malformed")));
        }

        let mut by_ordinal = BTreeMap::new();
        for site in scene.dataflow_sites.iter().filter(|site| site.hart_id == hart as u32) {
            if site.ordinal >= instructions.len()
                || instructions[site.ordinal].split_whitespace().next()
                    != Some(site.mnemonic.as_str())
                || by_ordinal.insert(site.ordinal, site).is_some()
            {
                return Err(failure(format!("S22 h{hart} has duplicate or unbound dataflow evidence")));
            }
        }
        let (private_base, private_size) = request.layout.private_region(hart as u32);
        let private_end = private_base
            .checked_add(private_size)
            .ok_or_else(|| failure("S22 private window overflows"))?;
        let result_offset = private_base
            .checked_add(4)
            .filter(|offset| offset.checked_add(4).is_some_and(|end| end <= private_end))
            .ok_or_else(|| failure("S22 scalar loadback word is outside its private window"))?;
        let loadback_ordinal = owner
            .accesses
            .iter()
            .filter(|access| {
                access.hart_id == hart as u32
                    && !access.write
                    && !access.poll
                    && access.width_bytes == 4
                    && access.byte_offset == result_offset
                    && access.traceable_ordinal < span.first_ordinal
            })
            .map(|access| access.traceable_ordinal)
            .max()
            .ok_or_else(|| failure(format!("S22 h{hart} lacks the scalar result loadback access")))?;
        let loadback_site = by_ordinal.get(&loadback_ordinal).ok_or_else(|| {
            failure(format!("S22 h{hart} scalar loadback has no dataflow-site binding"))
        })?;
        if !loadback_site.roles.iter().any(|role| role == "Producer")
            || loadback_site.stage_id.as_deref() != Some("vector-gpr-dataflow")
        {
            return Err(failure(format!("S22 h{hart} scalar loadback is not the tail producer")));
        }

        let mut recursive_chain = Vec::with_capacity(consumer_budget);
        let mut predecessor = loadback_ordinal;
        for ordinal in span.first_ordinal..span.end_ordinal {
            let site = by_ordinal.get(&ordinal).ok_or_else(|| {
                failure(format!("S22 h{hart}:o{ordinal} lacks dataflow evidence"))
            })?;
            if !site.roles.iter().any(|role| role == "Consumer")
                || site.stage_id.as_deref() != Some(S22_VECTOR_GPR_CONSUMER_STAGE)
            {
                return Err(failure(format!("S22 h{hart}:o{ordinal} has the wrong consumer role")));
            }
            let mut sources = site
                .related_sites
                .iter()
                // Scene links are intentionally bidirectional. An interior
                // tail consumer therefore also names its younger successor;
                // only an earlier same-hart site can be its input version.
                .filter(|related| related.hart_id == hart as u32 && related.ordinal < ordinal)
                .map(|related| related.ordinal)
                .collect::<Vec<_>>();
            sources.sort_unstable();
            sources.dedup();
            if sources.as_slice() != [predecessor] || predecessor >= ordinal {
                return Err(failure(format!("S22 h{hart}:o{ordinal} is not linked to the exact prior GPR version")));
            }
            recursive_chain.push((ordinal, instructions[ordinal].clone()));
            predecessor = ordinal;
        }
        harts.push(S22HartEvidence {
            seal,
            instructions,
            roles,
            span: (span.first_ordinal, span.end_ordinal),
            recursive_chain,
            loadback_ordinal,
        });
    }
    if scene
        .emitter_spans
        .iter()
        .filter(|span| span.slot_id == S22_VECTOR_GPR_CONSUMER_SPAN)
        .count()
        != 2
    {
        return Err(failure("S22 Scene contains missing or foreign consumer-tail spans"));
    }
    let accesses = owner.accesses.clone();
    let dynamic_accesses = owner.dynamic_accesses.clone();
    let polls = owner.polls.clone();
    let retries = owner.retries.clone();
    Ok(S22VectorFrozenEvidence {
        body_length: descriptor.body_length,
        consumer_budget,
        harts,
        accesses,
        dynamic_accesses,
        polls,
        retries,
        vector_target_slots,
        vector_round_trip,
    })
}

fn s22_normalized_dataflow(
    scene: &S22SceneEvidence,
    harts: &[S22HartEvidence],
    retained_budget: usize,
    candidate_to_original_delta: usize,
) -> Option<Vec<S22DataflowSiteEvidence>> {
    let mut normalized = Vec::with_capacity(scene.dataflow_sites.len());
    for site in &scene.dataflow_sites {
        let hart = harts.get(site.hart_id as usize)?;
        let tail_end = hart.span.0.checked_add(retained_budget)?;
        let removed_tail_site = site.hart_id < 2
            && site.ordinal >= tail_end
            && site.ordinal < hart.span.1;
        if removed_tail_site {
            continue;
        }
        let remap = |reference: S22InstructionRefEvidence| -> Option<S22InstructionRefEvidence> {
            let reference_hart = harts.get(reference.hart_id as usize)?;
            let mut mapped = reference;
            if candidate_to_original_delta > 0
                && mapped.ordinal >= reference_hart.span.1
            {
                mapped.ordinal = mapped.ordinal.checked_add(candidate_to_original_delta)?;
            }
            let reference_tail_end = reference_hart.span.0.checked_add(retained_budget)?;
            if candidate_to_original_delta == 0
                && mapped.ordinal >= reference_tail_end
                && mapped.ordinal < reference_hart.span.1
            {
                return None;
            }
            Some(mapped)
        };
        let mapped_ordinal = if candidate_to_original_delta > 0
            && site.ordinal >= hart.span.1
        {
            site.ordinal.checked_add(candidate_to_original_delta)?
        } else {
            site.ordinal
        };
        let mut related_sites = Vec::with_capacity(site.related_sites.len());
        for reference in &site.related_sites {
            if let Some(reference) = remap(*reference) {
                related_sites.push(reference);
            }
        }
        related_sites.sort_unstable();
        related_sites.dedup();
        normalized.push(S22DataflowSiteEvidence {
            hart_id: site.hart_id,
            ordinal: mapped_ordinal,
            mnemonic: site.mnemonic.clone(),
            roles: site.roles.clone(),
            related_sites,
            stage_id: site.stage_id.clone(),
        });
    }
    normalized.sort_by_key(|site| (site.hart_id, site.ordinal));
    Some(normalized)
}

fn s22_span_bindings_preserved(
    original: &S22SceneEvidence,
    candidate: &S22SceneEvidence,
    before: &S22VectorFrozenEvidence,
    after: &S22VectorFrozenEvidence,
) -> bool {
    if original.emitter_spans.len() != candidate.emitter_spans.len()
        || original.emitter_spans.len() < 2
    {
        return false;
    }
    let Some(delta) = before.consumer_budget.checked_sub(after.consumer_budget) else {
        return false;
    };
    let mut before_spans = BTreeMap::new();
    for span in &original.emitter_spans {
        if before_spans.insert((span.hart_id, span.slot_id.as_str()), span).is_some() {
            return false;
        }
    }
    let mut after_spans = BTreeMap::new();
    for span in &candidate.emitter_spans {
        if after_spans
            .insert((span.hart_id, span.slot_id.clone()), span)
            .is_some()
        {
            return false;
        }
    }
    if before_spans.len() != after_spans.len() {
        return false;
    }
    for ((hart, slot_id), old) in before_spans {
        let Some(hart_evidence) = after.harts.get(hart as usize) else {
            return false;
        };
        let Some(new) = after_spans.get(&(hart, slot_id.to_string())) else {
            return false;
        };
        if slot_id == S22_VECTOR_GPR_CONSUMER_SPAN {
            if old.first_ordinal != new.first_ordinal
                || old.end_ordinal.checked_sub(old.first_ordinal) != Some(before.consumer_budget)
                || new.end_ordinal.checked_sub(new.first_ordinal) != Some(after.consumer_budget)
                || old.traceable_instruction_count != before.consumer_budget
                || old.body_instruction_count != before.consumer_budget
                || old.random_body_instruction_count != before.consumer_budget
                || new.traceable_instruction_count != after.consumer_budget
                || new.body_instruction_count != after.consumer_budget
                || new.random_body_instruction_count != after.consumer_budget
                || old.required_step_instruction_count != 0
                || new.required_step_instruction_count != 0
                || old.poll_instruction_count != 0
                || new.poll_instruction_count != 0
                || old.expected_trap_instruction_count != 0
                || new.expected_trap_instruction_count != 0
                || old.retry_instruction_count != 0
                || new.retry_instruction_count != 0
            {
                return false;
            }
        } else {
            let mapped_first = if new.first_ordinal >= hart_evidence.span.1 {
                let Some(mapped) = new.first_ordinal.checked_add(delta) else {
                    return false;
                };
                mapped
            } else {
                new.first_ordinal
            };
            let mapped_end = if new.end_ordinal >= hart_evidence.span.1 {
                let Some(mapped) = new.end_ordinal.checked_add(delta) else {
                    return false;
                };
                mapped
            } else {
                new.end_ordinal
            };
            if old.first_ordinal != mapped_first
                || old.end_ordinal != mapped_end
                || old.traceable_instruction_count != new.traceable_instruction_count
                || old.body_instruction_count != new.body_instruction_count
                || old.random_body_instruction_count != new.random_body_instruction_count
                || old.required_step_instruction_count != new.required_step_instruction_count
                || old.poll_instruction_count != new.poll_instruction_count
                || old.expected_trap_instruction_count != new.expected_trap_instruction_count
                || old.retry_instruction_count != new.retry_instruction_count
            {
                return false;
            }
        }
    }
    true
}

fn s22_vector_frozen_relation_preserved(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
    before: &S22VectorFrozenEvidence,
    after: &S22VectorFrozenEvidence,
) -> bool {
    if after.consumer_budget >= before.consumer_budget
        || before.harts.len() != 2
        || after.harts.len() != 2
        || before.body_length != after.body_length
        || before.accesses.len() != after.accesses.len()
        || before.dynamic_accesses.len() != after.dynamic_accesses.len()
        || before.vector_target_slots != after.vector_target_slots
        || before.vector_round_trip != after.vector_round_trip
        || original.record.initial_data != candidate.record.initial_data
        || original.record.objects != candidate.record.objects
        || original.record.boundaries != candidate.record.boundaries
        || original.record.fragments.len() != candidate.record.fragments.len()
    {
        return false;
    }
    let (Some(old_owner), Some(new_owner)) = (
        original.record.fragments.iter().find(|fragment| fragment.instance_id == owner_instance_id),
        candidate.record.fragments.iter().find(|fragment| fragment.instance_id == owner_instance_id),
    ) else {
        return false;
    };
    if original
        .record
        .fragments
        .iter()
        .zip(&candidate.record.fragments)
        .any(|(old, new)| {
            if old.instance_id != new.instance_id {
                return true;
            }
            if old.instance_id != owner_instance_id {
                return old != new;
            }
            let Ok(mut old_descriptor) = serde_json::from_str::<FragmentSpec>(&old.descriptor_json) else {
                return true;
            };
            let Ok(mut new_descriptor) = serde_json::from_str::<FragmentSpec>(&new.descriptor_json) else {
                return true;
            };
            let new_tail_budget = new_descriptor.vector_frozen_gpr_consumer_body_budget;
            new_descriptor.vector_frozen_gpr_consumer_body_budget =
                old_descriptor.vector_frozen_gpr_consumer_body_budget;
            old_descriptor.vector_frozen_gpr_consumer_body_budget != before.consumer_budget
                || new_tail_budget != after.consumer_budget
                || old_descriptor != new_descriptor
                || old.kind != new.kind
                || old.variant != new.variant
                || old.instance_id != new.instance_id
                || old.order_index != new.order_index
                || old.seed != new.seed
                || old.random_streams != new.random_streams
                || old.body_length != new.body_length
                || old.rounds != new.rounds
                || old.private_bases != new.private_bases
                || old.shared_rw_base != new.shared_rw_base
                || old.shared_rw_size != new.shared_rw_size
                || old.shared_access != new.shared_access
                || old.interleaving != new.interleaving
                || old.internal_join != new.internal_join
                || old.control_words != new.control_words
                || old.ready_words != new.ready_words
                || old.done_words != new.done_words
                || old.writable_registers != new.writable_registers
                || old.readonly_registers != new.readonly_registers
                || old.temp_registers != new.temp_registers
                || old.address_registers != new.address_registers
                || old.memory_writes != new.memory_writes
                || old.memory_reads != new.memory_reads
                || old.system != new.system
        })
    {
        return false;
    }

    let delta = before.consumer_budget - after.consumer_budget;
    let mut normalized_accesses = new_owner.accesses.clone();
    for access in &mut normalized_accesses {
        let Some(hart) = after.harts.get(access.hart_id as usize) else {
            return false;
        };
        if access.traceable_ordinal >= hart.span.1 {
            let Some(mapped) = access.traceable_ordinal.checked_add(delta) else {
                return false;
            };
            access.traceable_ordinal = mapped;
        }
    }
    normalized_accesses.sort_by_key(|access| {
        (access.hart_id, access.local_order, access.traceable_ordinal)
    });
    let mut old_accesses = old_owner.accesses.clone();
    old_accesses.sort_by_key(|access| {
        (access.hart_id, access.local_order, access.traceable_ordinal)
    });
    if old_accesses != normalized_accesses {
        return false;
    }
    let mut normalized_dynamic = new_owner.dynamic_accesses.clone();
    for access in &mut normalized_dynamic {
        let Some(hart) = after.harts.get(access.hart_id as usize) else {
            return false;
        };
        if access.traceable_ordinal >= hart.span.1 {
            let Some(mapped) = access.traceable_ordinal.checked_add(delta) else {
                return false;
            };
            access.traceable_ordinal = mapped;
        }
    }
    normalized_dynamic.sort_by_key(|access| {
        (access.hart_id, access.local_order, access.traceable_ordinal)
    });
    let mut old_dynamic = old_owner.dynamic_accesses.clone();
    old_dynamic.sort_by_key(|access| {
        (access.hart_id, access.local_order, access.traceable_ordinal)
    });
    if old_dynamic != normalized_dynamic {
        return false;
    }
    if old_owner.traceable_instructions.len() != new_owner.traceable_instructions.len()
        || old_owner.start_ordinals != new_owner.start_ordinals
        || old_owner.polls.len() != new_owner.polls.len()
        || old_owner.retries.len() != new_owner.retries.len()
    {
        return false;
    }
    for hart in 0..2 {
        if old_owner.traceable_instructions[hart]
            != new_owner.traceable_instructions[hart].saturating_add(delta)
        {
            return false;
        }
    }
    let mut normalized_polls = new_owner.polls.clone();
    for poll in &mut normalized_polls {
        let Some(hart) = after.harts.get(poll.hart_id as usize) else {
            return false;
        };
        for ordinal in [&mut poll.load_ordinal, &mut poll.branch_ordinal] {
            if *ordinal >= hart.span.1 {
                let Some(mapped) = (*ordinal).checked_add(delta) else {
                    return false;
                };
                *ordinal = mapped;
            }
        }
    }
    let mut old_polls = old_owner.polls.clone();
    normalized_polls.sort_by_key(|poll| (poll.hart_id, poll.load_ordinal, poll.branch_ordinal));
    old_polls.sort_by_key(|poll| (poll.hart_id, poll.load_ordinal, poll.branch_ordinal));
    if old_polls != normalized_polls {
        return false;
    }
    let mut normalized_retries = new_owner.retries.clone();
    for retry in &mut normalized_retries {
        let Some(hart) = after.harts.get(retry.hart_id as usize) else {
            return false;
        };
        for ordinal in [
            &mut retry.lr_ordinal,
            &mut retry.sc_ordinal,
            &mut retry.branch_ordinal,
            &mut retry.exit_ordinal,
        ] {
            if *ordinal >= hart.span.1 {
                let Some(mapped) = (*ordinal).checked_add(delta) else {
                    return false;
                };
                *ordinal = mapped;
            }
        }
    }
    let mut old_retries = old_owner.retries.clone();
    normalized_retries.sort_by_key(|retry| (retry.hart_id, retry.lr_ordinal));
    old_retries.sort_by_key(|retry| (retry.hart_id, retry.lr_ordinal));
    if old_retries != normalized_retries {
        return false;
    }

    for (old, new) in before.harts.iter().zip(&after.harts) {
        if old.recursive_chain.len() != before.consumer_budget
            || new.recursive_chain.len() != after.consumer_budget
            || old.recursive_chain[..new.recursive_chain.len()] != new.recursive_chain
            || old.loadback_ordinal != new.loadback_ordinal
            || old.seal.init_end != new.seal.init_end
            || old.seal.body_start != new.seal.body_start
            || old.seal.body_end != new.seal.body_end.saturating_add(delta)
            || old.seal.end != new.seal.end.saturating_add(delta)
            || old.instructions.get(..old.span.0) != new.instructions.get(..new.span.0)
            || old.roles.get(..old.span.0) != new.roles.get(..new.span.0)
            || old.instructions.get(old.span.0..old.span.1)
                .and_then(|tail| tail.get(..new.recursive_chain.len()))
                != new.instructions.get(new.span.0..new.span.1)
            || old.roles.get(old.span.0..old.span.1)
                .and_then(|tail| tail.get(..new.recursive_chain.len()))
                != new.roles.get(new.span.0..new.span.1)
            || b3_instructions_without_span(&old.instructions, old.span)
                != b3_instructions_without_span(&new.instructions, new.span)
            || b3_roles_without_span(&old.roles, old.span)
                != b3_roles_without_span(&new.roles, new.span)
        {
            return false;
        }
    }

    let (Some(old_scene_json), Some(new_scene_json)) =
        (old_owner.scene_ir_json.as_deref(), new_owner.scene_ir_json.as_deref())
    else {
        return false;
    };
    let (Ok(old_scene), Ok(new_scene)) = (
        serde_json::from_str::<S22SceneEvidence>(old_scene_json),
        serde_json::from_str::<S22SceneEvidence>(new_scene_json),
    ) else {
        return false;
    };
    if old_scene.scene_ir_schema_version < 34
        || new_scene.scene_ir_schema_version < 34
        || old_scene
            .vector_private_memory_round_trip
            .as_ref()
            != new_scene.vector_private_memory_round_trip.as_ref()
        || old_scene
            .target_slots
            .iter()
            .filter(|slot| {
                slot.get("family").and_then(serde_json::Value::as_str)
                    == Some("VectorArithmetic")
            })
            .collect::<Vec<_>>()
            != new_scene
                .target_slots
                .iter()
                .filter(|slot| {
                    slot.get("family").and_then(serde_json::Value::as_str)
                        == Some("VectorArithmetic")
                })
                .collect::<Vec<_>>()
        || !s22_span_bindings_preserved(&old_scene, &new_scene, before, after)
        || s22_normalized_dataflow(&old_scene, &before.harts, after.consumer_budget, 0)
            != s22_normalized_dataflow(
                &new_scene,
                &after.harts,
                after.consumer_budget,
                delta,
            )
    {
        return false;
    }
    true
}

/// Recompose S22 while shortening only the paired post-restore GPR consumer
/// tail. Vector targets, whole-register memory provenance, vector state and
/// CSR restoration remain fixed in every accepted candidate.
pub fn reduce_s22_vector_frozen_consumer_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS22VectorFrozenConsumerReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2
        || request.hart_count != 2
        || request.randomization != FragmentRandomization::On
        || !request.rng_scheme.uses_isolated_v30_behavior()
        || request.s22_vector_frozen_consumer_reduction.is_some()
        || request.s06_false_sharing_reduction.is_some()
        || request.b1_address_late_reduction.is_some()
        || request.s07_known_image_reduction.is_some()
        || request.s05_access_reduction.is_some()
        || request.s21_fp_rounding_reduction.is_some()
        || request.b3_runtime_init_invariant_reduction.is_some()
    {
        return Err(FragmentReductionError::Validation(failure(
            "S22 reducer requires an unreduced two-hart V30 randomized vector request",
        )));
    }
    let original = s22_vector_frozen_evidence(program, &request, owner_instance_id)
        .map_err(FragmentReductionError::Validation)?;
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }
    let original_linked_site_count = original.consumer_budget.saturating_mul(2);
    if original.consumer_budget <= 1 || max_candidate_attempts == 0 {
        return Ok(FragmentS22VectorFrozenConsumerReductionResult {
            program: program.clone(),
            owner_instance_id,
            original_consumer_budget: original.consumer_budget,
            reduced_consumer_budget: original.consumer_budget,
            original_linked_site_count,
            reduced_linked_site_count: original_linked_site_count,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }
    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for consumer_budget in 1..original.consumer_budget {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.s22_vector_frozen_consumer_reduction =
            Some(S22VectorFrozenConsumerReductionOverride {
                owner_instance_id,
                original_consumer_budget: original.consumer_budget,
                consumer_budget,
            });
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let persisted_request: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(request) => request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if persisted_request != candidate_request
            || !s21_fragment_identities_match(program, &candidate)
        {
            relation_rejections += 1;
            continue;
        }
        let candidate_evidence = match s22_vector_frozen_evidence(
            &candidate,
            &candidate_request,
            owner_instance_id,
        ) {
            Ok(evidence) => evidence,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if candidate_evidence.consumer_budget != consumer_budget
            || !s22_vector_frozen_relation_preserved(
                program,
                &candidate,
                owner_instance_id,
                &original,
                &candidate_evidence,
            )
        {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        return Ok(FragmentS22VectorFrozenConsumerReductionResult {
            program: candidate,
            owner_instance_id,
            original_consumer_budget: original.consumer_budget,
            reduced_consumer_budget: candidate_evidence.consumer_budget,
            original_linked_site_count,
            reduced_linked_site_count: candidate_evidence.consumer_budget.saturating_mul(2),
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }
    Ok(FragmentS22VectorFrozenConsumerReductionResult {
        program: program.clone(),
        owner_instance_id,
        original_consumer_budget: original.consumer_budget,
        reduced_consumer_budget: original.consumer_budget,
        original_linked_site_count,
        reduced_linked_site_count: original_linked_site_count,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

/// Independently gate a freshly recomposed S22 tail-budget candidate.
pub fn s22_vector_frozen_consumer_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest = serde_json::from_str(
        &original.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let Some(reduction) = candidate_request.s22_vector_frozen_consumer_reduction else {
        return Ok(false);
    };
    if reduction.owner_instance_id != owner_instance_id
        || reduction.consumer_budget == 0
        || reduction.consumer_budget >= reduction.original_consumer_budget
        || original_request.s22_vector_frozen_consumer_reduction.is_some()
        || original_request.s06_false_sharing_reduction.is_some()
        || original_request.b1_address_late_reduction.is_some()
        || original_request.s07_known_image_reduction.is_some()
        || original_request.s05_access_reduction.is_some()
        || original_request.s21_fp_rounding_reduction.is_some()
        || original_request.b3_runtime_init_invariant_reduction.is_some()
        || original_request.randomization != FragmentRandomization::On
        || !original_request.rng_scheme.uses_isolated_v30_behavior()
        || candidate_request.rng_scheme != original_request.rng_scheme
        || candidate_request.body_length_range != original_request.body_length_range
        || candidate_request.randomization != original_request.randomization
        || candidate_request.hart_count != 2
        || original.harts.len() != 2
        || candidate.harts.len() != 2
    {
        return Ok(false);
    }
    let mut expected_request = original_request.clone();
    expected_request.s22_vector_frozen_consumer_reduction = Some(reduction);
    if expected_request != candidate_request || !s21_fragment_identities_match(original, candidate)
    {
        return Ok(false);
    }
    let before = s22_vector_frozen_evidence(original, &original_request, owner_instance_id)?;
    let after = s22_vector_frozen_evidence(candidate, &candidate_request, owner_instance_id)?;
    if reduction.original_consumer_budget != before.consumer_budget
        || reduction.consumer_budget != after.consumer_budget
    {
        return Ok(false);
    }
    Ok(s22_vector_frozen_relation_preserved(
        original,
        candidate,
        owner_instance_id,
        &before,
        &after,
    ))
}

/// Reduce one S05 private-memory owner by removing only complete paired tail
/// access iterations. The request-wide budget, INIT, other instances and all
/// retained per-iteration events remain fixed.
pub fn reduce_s05_access_iterations_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS05AccessReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2
        || request.hart_count != 2
        || request.randomization != FragmentRandomization::On
        || request.body_length_range.max == 0
        || request.s05_access_reduction.is_some()
        || request.s06_false_sharing_reduction.is_some()
        || request.b1_address_late_reduction.is_some()
        || request.s07_known_image_reduction.is_some()
    {
        return Err(FragmentReductionError::Validation(failure(
            "S05 reducer requires an unreduced two-hart positive-budget request",
        )));
    }
    let original = s05_access_lifecycle_evidence(program, &request, owner_instance_id)
        .map_err(FragmentReductionError::Validation)?;
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }
    let original_random_body_site_count = s05_random_body_site_count(&original);
    if original.body_length <= 1 {
        return Ok(FragmentS05AccessReductionResult {
            program: program.clone(),
            owner_instance_id,
            variant: original.variant,
            original_iteration_count: original.body_length,
            reduced_iteration_count: original.body_length,
            original_random_body_site_count,
            reduced_random_body_site_count: original_random_body_site_count,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }
    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for retained_iterations in 1..original.body_length {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.s05_access_reduction = Some(S05AccessReductionOverride {
            owner_instance_id,
            variant: original.variant,
            original_body_length: original.body_length,
            body_length: retained_iterations,
        });
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        if serde_json::from_str::<FragmentProgramRequest>(
            &candidate.record.generator_request,
        )
        .is_err()
            || candidate.record.generator_request
                != serde_json::to_string(&candidate_request).unwrap_or_default()
            || !s05_access_candidate_preserves(program, &candidate, owner_instance_id)
                .unwrap_or(false)
        {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        let reduced = s05_access_lifecycle_evidence(
            &candidate,
            &candidate_request,
            owner_instance_id,
        )
        .map_err(FragmentReductionError::Validation)?;
        return Ok(FragmentS05AccessReductionResult {
            program: candidate,
            owner_instance_id,
            variant: original.variant,
            original_iteration_count: original.body_length,
            reduced_iteration_count: reduced.body_length,
            original_random_body_site_count,
            reduced_random_body_site_count: s05_random_body_site_count(&reduced),
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }
    Ok(FragmentS05AccessReductionResult {
        program: program.clone(),
        owner_instance_id,
        variant: original.variant,
        original_iteration_count: original.body_length,
        reduced_iteration_count: original.body_length,
        original_random_body_site_count,
        reduced_random_body_site_count: original_random_body_site_count,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

/// Independently gate one recomposed S05 complete-iteration candidate.
pub fn s05_access_candidate_preserves(
    original_program: &ComposedFragmentProgram,
    candidate_program: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest = serde_json::from_str(
        &original_program.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate_program.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original_program, &original_request)?;
    validate_composed_program(candidate_program, &candidate_request)?;
    let Some(reduction) = candidate_request.s05_access_reduction else {
        return Ok(false);
    };
    if reduction.owner_instance_id != owner_instance_id
        || reduction.body_length == 0
        || reduction.body_length >= reduction.original_body_length
        || original_request.s05_access_reduction.is_some()
        || original_request.s06_false_sharing_reduction.is_some()
        || original_request.b1_address_late_reduction.is_some()
        || original_request.s07_known_image_reduction.is_some()
        || original_request.randomization != FragmentRandomization::On
        || original_request.body_length_range.max == 0
        || candidate_request.hart_count != 2
        || original_program.harts.len() != 2
        || candidate_program.harts.len() != 2
        || candidate_request.rng_scheme != original_request.rng_scheme
        || candidate_request.body_length_range != original_request.body_length_range
        || candidate_request.randomization != original_request.randomization
    {
        return Ok(false);
    }
    let mut expected_request = original_request.clone();
    expected_request.s05_access_reduction = Some(reduction);
    if expected_request != candidate_request
        || !s05_fragment_identities_match(original_program, candidate_program)
    {
        return Ok(false);
    }
    let original = s05_access_lifecycle_evidence(original_program, &original_request, owner_instance_id)?;
    let candidate = s05_access_lifecycle_evidence(candidate_program, &candidate_request, owner_instance_id)?;
    if reduction.variant != original.variant
        || reduction.original_body_length != original.body_length
        || reduction.body_length != candidate.body_length
        || candidate.body_length >= original.body_length
        || !s05_other_instances_match(original_program, candidate_program, owner_instance_id)
    {
        return Ok(false);
    }
    Ok(s05_access_relation_contract_preserved(
        original_program,
        candidate_program,
        owner_instance_id,
        &original,
        &candidate,
    ))
}

fn s05_random_body_site_count(evidence: &S05AccessLifecycleEvidence) -> usize {
    evidence
        .instruction_roles
        .iter()
        .flatten()
        .filter(|role| **role == FragmentInstructionRole::RandomBody)
        .count()
}

fn s05_access_lifecycle_evidence(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
    owner_instance_id: u64,
) -> Result<S05AccessLifecycleEvidence, FragmentValidationError> {
    let owner = program
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
        .ok_or_else(|| failure("S05 access owner is absent from the sealed program"))?;
    let descriptor: FragmentSpec = serde_json::from_str(&owner.descriptor_json)
        .map_err(|error| failure(format!("S05 access owner descriptor is invalid: {error}")))?;
    descriptor
        .validate_for(request)
        .map_err(|error| failure(format!("S05 access owner descriptor is invalid: {error}")))?;
    let variant = match owner.variant.as_str() {
        "split-access" => S05AccessReductionVariant::SplitAccess,
        "cross-page-access" => S05AccessReductionVariant::CrossPageAccess,
        _ => return Err(failure("S05 access owner is not a registered split/cross-page shape")),
    };
    if owner.kind != FragmentKind::PrivateMem
        || descriptor.instance_id != owner_instance_id
        || descriptor.kind != FragmentKind::PrivateMem
        || descriptor.variant != owner.variant
        || descriptor.body_length != owner.body_length
        || descriptor.rng_scheme != request.rng_scheme
        || owner.body_length == 0
        || owner.seals.len() != 2
        || owner.instruction_manifest.len() != 2
        || owner.instruction_roles.len() != 2
        || !owner.dynamic_accesses.is_empty()
        || owner.retries.len() != 0
    {
        return Err(failure("S05 access descriptor or sealed instance identity is invalid"));
    }
    let scene_json = owner
        .scene_ir_json
        .as_deref()
        .ok_or_else(|| failure("S05 access owner has no sealed Scene/Slot evidence"))?;
    let scene: S05AccessSceneEvidence = serde_json::from_str(scene_json)
        .map_err(|error| failure(format!("S05 access Scene evidence is invalid: {error}")))?;
    if scene.scene_ir_schema_version < 33 {
        return Err(failure(
            "S05 access reduction requires schema-33 complete paired iteration spans",
        ));
    }
    let memory_plans = scene
        .executable_slot_plans
        .iter()
        .filter(|plan| plan.get("slot_kind").and_then(serde_json::Value::as_str) == Some("PrivateMemory"))
        .collect::<Vec<_>>();
    if memory_plans.len() != 1 {
        return Err(failure("S05 access Scene must contain one typed private-memory plan"));
    }
    let contract = memory_plans[0]
        .get("contract")
        .cloned()
        .ok_or_else(|| failure("S05 access private-memory plan has no contract"))?;
    let memory_plan: S05PrivateMemoryPlanEvidence = serde_json::from_value(contract)
        .map_err(|error| failure(format!("S05 access private-memory plan is invalid: {error}")))?;
    let iterations_by_hart = match variant {
        S05AccessReductionVariant::SplitAccess => {
            if !memory_plan.cross_page_access_iterations.is_empty()
                || memory_plan.split_access_iterations.len() != owner.body_length * 2
            {
                return Err(failure("S05 split-access evidence has missing or unexpected iteration records"));
            }
            let mut per_hart: Vec<Vec<S05AccessIterationEvidence>> = Vec::with_capacity(2);
            for hart in 0..2u32 {
                let mut iterations = memory_plan
                    .split_access_iterations
                    .iter()
                    .filter(|iteration| iteration.hart_id == hart)
                    .cloned()
                    .collect::<Vec<_>>();
                iterations.sort_by_key(|iteration| iteration.iteration);
                if iterations.len() != owner.body_length
                    || iterations.iter().enumerate().any(|(index, iteration)| {
                        iteration.iteration != index
                    })
                {
                    return Err(failure(format!("S05 split-access h{hart} iteration evidence is incomplete")));
                }
                per_hart.push(
                    iterations
                        .into_iter()
                        .map(S05AccessIterationEvidence::Split)
                        .collect(),
                );
            }
            per_hart
        }
        S05AccessReductionVariant::CrossPageAccess => {
            if !memory_plan.split_access_iterations.is_empty()
                || memory_plan.cross_page_access_iterations.len() != owner.body_length * 2
            {
                return Err(failure("S05 cross-page evidence has missing or unexpected iteration records"));
            }
            let mut per_hart: Vec<Vec<S05AccessIterationEvidence>> = Vec::with_capacity(2);
            for hart in 0..2u32 {
                let mut iterations = memory_plan
                    .cross_page_access_iterations
                    .iter()
                    .filter(|iteration| iteration.hart_id == hart)
                    .cloned()
                    .collect::<Vec<_>>();
                iterations.sort_by_key(|iteration| iteration.iteration);
                if iterations.len() != owner.body_length
                    || iterations.iter().enumerate().any(|(index, iteration)| {
                        iteration.iteration != index
                    })
                {
                    return Err(failure(format!("S05 cross-page h{hart} iteration evidence is incomplete")));
                }
                per_hart.push(
                    iterations
                        .into_iter()
                        .map(S05AccessIterationEvidence::CrossPage)
                        .collect(),
                );
            }
            per_hart
        }
    };
    let mut units_by_hart = Vec::with_capacity(2);
    for hart in 0..2usize {
        let seal = &owner.seals[hart];
        let manifest = &owner.instruction_manifest[hart];
        let roles = &owner.instruction_roles[hart];
        if seal.init_end > seal.body_start
            || seal.body_start > seal.body_end
            || seal.body_end > seal.end
            || seal.end != manifest.len()
            || seal.end != roles.len()
        {
            return Err(failure(format!("S05 access h{hart} has malformed sealed instruction bounds")));
        }
        let prefix = match variant {
            S05AccessReductionVariant::SplitAccess => format!("s05-split-access-h{hart}-i"),
            S05AccessReductionVariant::CrossPageAccess => format!("s05-cross-page-h{hart}-i"),
        };
        let mut spans = scene
            .emitter_spans
            .iter()
            .filter(|span| span.hart_id == hart as u32 && span.slot_id.starts_with(&prefix))
            .collect::<Vec<_>>();
        spans.sort_by_key(|span| span.first_ordinal);
        if spans.len() != owner.body_length {
            return Err(failure(format!("S05 access h{hart} has incomplete complete-iteration span evidence")));
        }
        let mut expected_first = seal.body_start;
        let mut unit_ranges = Vec::with_capacity(owner.body_length);
        for (iteration, span) in spans.iter().enumerate() {
            let expected_id = match variant {
                S05AccessReductionVariant::SplitAccess => {
                    format!("s05-split-access-h{hart}-i{iteration}-complete-iteration")
                }
                S05AccessReductionVariant::CrossPageAccess => {
                    format!("s05-cross-page-h{hart}-i{iteration}-complete-iteration")
                }
            };
            if span.slot_id != expected_id
                || span.first_ordinal != expected_first
                || span.first_ordinal >= span.end_ordinal
                || span.end_ordinal > seal.body_end
            {
                return Err(failure(format!("S05 access h{hart} iteration {iteration} is not a contiguous complete span")));
            }
            let iteration_evidence = &iterations_by_hart[hart][iteration];
            let (evidence_first, evidence_end) = match iteration_evidence {
                S05AccessIterationEvidence::Split(evidence) => {
                    (evidence.first_ordinal, evidence.end_ordinal)
                }
                S05AccessIterationEvidence::CrossPage(evidence) => {
                    (evidence.first_ordinal, evidence.end_ordinal)
                }
            };
            if evidence_first != span.first_ordinal || evidence_end != span.end_ordinal {
                return Err(failure(format!("S05 access h{hart} iteration {iteration} span differs from the sealed relation evidence")));
            }
            expected_first = span.end_ordinal;
            unit_ranges.push((span.first_ordinal, span.end_ordinal));
        }
        if expected_first != seal.body_end {
            return Err(failure(format!("S05 access h{hart} iteration spans do not cover BODY")));
        }
        units_by_hart.push(unit_ranges);
    }
    let evidence = S05AccessLifecycleEvidence {
        body_length: owner.body_length,
        variant,
        units_by_hart,
        iterations_by_hart,
        instruction_manifest: owner.instruction_manifest.clone(),
        instruction_roles: owner.instruction_roles.clone(),
        seals: owner.seals.clone(),
        accesses: owner.accesses.clone(),
        polls: owner.polls.clone(),
        dataflow_sites: scene.dataflow_sites,
    };
    s05_validate_iteration_accesses(&evidence, owner)?;
    Ok(evidence)
}

fn s05_validate_iteration_accesses(
    evidence: &S05AccessLifecycleEvidence,
    owner: &FragmentInstanceRecord,
) -> Result<(), FragmentValidationError> {
    for hart in 0..2u32 {
        for iteration in 0..evidence.body_length {
            let (first, end) = evidence.units_by_hart[hart as usize][iteration];
            let mut accesses = owner
                .accesses
                .iter()
                .filter(|access| {
                    access.hart_id == hart
                        && !access.poll
                        && first <= access.traceable_ordinal
                        && access.traceable_ordinal < end
                })
                .collect::<Vec<_>>();
            accesses.sort_by_key(|access| (access.traceable_ordinal, access.local_order));
            let matches = match evidence.variant {
                S05AccessReductionVariant::SplitAccess => {
                    let width = evidence.iterations_by_hart[hart as usize][iteration]
                        .split()
                        .misaligned_load_width_bytes;
                    let half = width / 2;
                    let split = evidence.iterations_by_hart[hart as usize][iteration]
                        .split()
                        .misaligned_load_byte_offset;
                    let base = owner.private_bases.get(hart as usize).copied();
                    let Some(base) = base else {
                        return Err(failure("S05 split-access has no private base"));
                    };
                    let displacement = 8u64 - u64::from(width) / 2;
                    let expected = [
                        (width, true, split),
                        (width, false, split),
                        (half, false, split),
                        (half, false, split + u64::from(half)),
                        (half, false, split - u64::from(half)),
                        (half, false, split + u64::from(width)),
                        (width, false, base + 16),
                    ];
                    let extra = usize::from(iteration % 3 == 2);
                    if accesses.len() != expected.len() + extra
                        || accesses.iter().take(expected.len()).zip(expected).any(
                            |(access, (width, write, address))| {
                                access.width_bytes != width
                                    || access.write != write
                                    || access.byte_offset != address
                                    || access.invariant
                            },
                        )
                    {
                        false
                    } else if extra == 1 {
                        accesses[7].width_bytes == width
                            && !accesses[7].write
                            && accesses[7].byte_offset == split
                            && !accesses[7].invariant
                    } else {
                        let _ = (base, displacement);
                        true
                    }
                }
                S05AccessReductionVariant::CrossPageAccess => {
                    let width = evidence.iterations_by_hart[hart as usize][iteration]
                        .cross_page()
                        .readback_source_byte_count;
                    let page_offset = owner
                        .private_bases
                        .get(hart as usize)
                        .and_then(|base| base.checked_add(4096))
                        .and_then(|boundary| boundary.checked_sub(u64::from(width / 2)));
                    let Some(offset) = page_offset else {
                        return Err(failure("S05 cross-page footprint overflows"));
                    };
                    let expected_count = usize::from(width) + 2;
                    accesses.len() == expected_count
                        && accesses[0].width_bytes == width
                        && accesses[0].write
                        && accesses[0].byte_offset == offset
                        && !accesses[0].invariant
                        && accesses[1..=usize::from(width)]
                            .iter()
                            .enumerate()
                            .all(|(byte, access)| {
                                access.width_bytes == 1
                                    && !access.write
                                    && access.byte_offset == offset + byte as u64
                                    && !access.invariant
                            })
                        && accesses[expected_count - 1].width_bytes == width
                        && !accesses[expected_count - 1].write
                        && accesses[expected_count - 1].byte_offset == offset
                        && !accesses[expected_count - 1].invariant
                }
            };
            if !matches {
                return Err(failure(format!(
                    "S05 {:?} h{hart} iteration {iteration} lost its complete byte-access trajectory",
                    evidence.variant
                )));
            }
        }
    }
    Ok(())
}

impl S05AccessIterationEvidence {
    fn split(&self) -> &S05SplitAccessIterationEvidence {
        match self {
            Self::Split(evidence) => evidence,
            Self::CrossPage(_) => unreachable!("S05 variant evidence was checked"),
        }
    }

    fn cross_page(&self) -> &S05CrossPageAccessIterationEvidence {
        match self {
            Self::CrossPage(evidence) => evidence,
            Self::Split(_) => unreachable!("S05 variant evidence was checked"),
        }
    }
}

fn s05_fragment_identities_match(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
) -> bool {
    original.record.fragments.len() == candidate.record.fragments.len()
        && original
            .record
            .fragments
            .iter()
            .zip(&candidate.record.fragments)
            .all(|(before, after)| {
                before.instance_id == after.instance_id
                    && before.order_index == after.order_index
                    && before.kind == after.kind
                    && before.variant == after.variant
            })
}

fn s05_other_instances_match(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> bool {
    original.record.initial_data == candidate.record.initial_data
        && original.record.fragments.len() == candidate.record.fragments.len()
        && original
            .record
            .fragments
            .iter()
            .zip(&candidate.record.fragments)
            .all(|(before, after)| {
                if before.instance_id != after.instance_id {
                    return false;
                }
                if before.instance_id == owner_instance_id {
                    before.kind == after.kind
                        && before.variant == after.variant
                        && before.order_index == after.order_index
                        && before.body_length > after.body_length
                        && before.seed == after.seed
                        && before.random_streams == after.random_streams
                        && before.private_bases == after.private_bases
                        && before.shared_rw_base == after.shared_rw_base
                        && before.shared_rw_size == after.shared_rw_size
                        && before.control_words == after.control_words
                        && before.ready_words == after.ready_words
                        && before.done_words == after.done_words
                        && before.system == after.system
                } else {
                    before.order_index == after.order_index
                        && before.kind == after.kind
                        && before.variant == after.variant
                        && before.body_length == after.body_length
                        && before.seed == after.seed
                        && before.instruction_manifest == after.instruction_manifest
                        && before.instruction_roles == after.instruction_roles
                        && before.accesses == after.accesses
                        && before.dynamic_accesses == after.dynamic_accesses
                        && before.polls == after.polls
                        && before.seals == after.seals
                        && before.private_bases == after.private_bases
                        && before.shared_rw_base == after.shared_rw_base
                        && before.shared_rw_size == after.shared_rw_size
                        && before.control_words == after.control_words
                }
            })
}

fn s04_static_alias_evidence(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<S04StaticAliasEvidence, FragmentValidationError> {
    let mut owners = program.record.fragments.iter().filter(|fragment| {
        fragment.instance_id == owner_instance_id
            && fragment.kind == FragmentKind::OrderedShared
            && fragment.variant == "static-va-alias"
    });
    let owner = owners
        .next()
        .ok_or_else(|| failure("S04 reducer owner is not an OrderedShared/static-va-alias instance"))?;
    if owners.next().is_some()
        || owner.body_length == 0
        || owner.seals.len() != 2
        || owner.instruction_roles.len() != 2
        || owner.instruction_manifest.len() != 2
    {
        return Err(failure("S04 owner has incomplete or duplicated sealed stream evidence"));
    }
    let scene_json = owner
        .scene_ir_json
        .as_deref()
        .ok_or_else(|| failure("S04 owner has no persisted Scene evidence"))?;
    let scene: S04SceneEvidence = serde_json::from_str(scene_json)
        .map_err(|error| failure(format!("S04 Scene evidence is invalid: {error}")))?;
    if scene.scene_ir_schema_version < 22 {
        return Err(failure("S04 reduction requires schema-22 named emitter spans"));
    }
    let span_prefix = format!("{S04_STATIC_ALIAS_ITERATION_SPAN_PREFIX}.");
    let mut iteration_spans: [Vec<(usize, usize)>; 2] = [Vec::new(), Vec::new()];
    let mut spans_by_hart: [Vec<S04EmitterSpanEvidence>; 2] = [Vec::new(), Vec::new()];
    for span in scene
        .emitter_spans
        .into_iter()
        .filter(|span| span.slot_id.starts_with(&span_prefix))
    {
        let hart = usize::try_from(span.hart_id)
            .map_err(|_| failure("S04 iteration span hart does not fit host index"))?;
        let Some(spans) = spans_by_hart.get_mut(hart) else {
            return Err(failure("S04 iteration span refers to an invalid hart"));
        };
        spans.push(span);
    }
    for spans in &mut spans_by_hart {
        spans.sort_by_key(|span| span.first_ordinal);
    }
    if spans_by_hart[0].len() != owner.body_length || !spans_by_hart[1].is_empty() {
        return Err(failure("S04 evidence must contain one H0 span per body iteration and none on H1"));
    }
    for (iteration, span) in spans_by_hart[0].iter().enumerate() {
        if span.slot_id != format!("{S04_STATIC_ALIAS_ITERATION_SPAN_PREFIX}.{iteration}") {
            return Err(failure("S04 iteration span identities are not a stable ordered prefix"));
        }
        iteration_spans[0].push((span.first_ordinal, span.end_ordinal));
    }

    let mut streams = Vec::with_capacity(2);
    let mut random_body_site_count = 0usize;
    for hart in 0..2usize {
        let instructions = owner.instruction_manifest[hart]
            .iter()
            .filter(|instruction| reducer_source_mnemonic(instruction).is_some())
            .cloned()
            .collect::<Vec<_>>();
        let roles = owner.instruction_roles[hart].clone();
        let seal = owner.seals[hart].clone();
        if instructions.len() != seal.end
            || roles.len() != seal.end
            || seal.init_end > seal.body_start
            || seal.body_start >= seal.body_end
            || seal.body_end > seal.end
        {
            return Err(failure(format!("S04 h{hart} manifest, roles and seal do not align")));
        }
        let random_body_ordinals = (0..roles.len())
            .filter(|ordinal| roles.get(*ordinal) == Some(&FragmentInstructionRole::RandomBody))
            .collect::<Vec<_>>();
        if random_body_ordinals
            .iter()
            .any(|ordinal| *ordinal < seal.body_start || *ordinal >= seal.body_end)
        {
            return Err(failure(format!("S04 h{hart} has RandomBody sites outside its sealed BODY")));
        }
        if hart == 0 {
            let spans = &iteration_spans[hart];
            if spans.iter().enumerate().any(|(index, (start, end))| {
                *start < seal.body_start
                    || *start >= *end
                    || *end > seal.body_end
                    || (index > 0 && spans[index - 1].1 != *start)
            }) {
                return Err(failure("S04 H0 iteration spans overlap, have gaps, or escape BODY"));
            }
            if random_body_ordinals.iter().any(|ordinal| {
                !spans.iter().any(|(start, end)| *ordinal >= *start && *ordinal < *end)
            }) {
                return Err(failure("S04 H0 has RandomBody sites outside complete alias iterations"));
            }
        } else if random_body_ordinals.len() != owner.body_length {
            return Err(failure("S04 H1 must contain exactly one randomized interference site per iteration"));
        }
        random_body_site_count = random_body_site_count
            .checked_add(random_body_ordinals.len())
            .ok_or_else(|| failure("S04 RandomBody site count overflows"))?;
        streams.push(S04HartStreamEvidence {
            instructions,
            roles,
            seal,
            random_body_ordinals,
            iteration_spans: iteration_spans[hart].clone(),
        });
    }
    let [h0, h1] = streams.try_into().map_err(|_| failure("S04 requires two hart streams"))?;
    Ok(S04StaticAliasEvidence {
        body_length: owner.body_length,
        streams: [h0, h1],
        random_body_site_count,
    })
}

fn s04_instruction_role_sites_equal(
    before: &S04HartStreamEvidence,
    before_range: std::ops::Range<usize>,
    after: &S04HartStreamEvidence,
    after_range: std::ops::Range<usize>,
) -> bool {
    before.instructions.get(before_range.clone()) == after.instructions.get(after_range.clone())
        && before.roles.get(before_range) == after.roles.get(after_range)
}

fn s04_fragment_identities_match(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
) -> bool {
    original.record.fragments.len() == candidate.record.fragments.len()
        && original
            .record
            .fragments
            .iter()
            .zip(&candidate.record.fragments)
            .all(|(before, after)| {
                before.instance_id == after.instance_id
                    && before.order_index == after.order_index
                    && before.kind == after.kind
                    && before.variant == after.variant
            })
}

fn s04_spec_descriptors_match_except_body_length(before: &str, after: &str) -> bool {
    match (
        serde_json::from_str::<FragmentSpec>(before),
        serde_json::from_str::<FragmentSpec>(after),
    ) {
        (Ok(mut old), Ok(mut new)) => {
            let old_body_length = old.body_length;
            let new_body_length = new.body_length;
            old.body_length = new.body_length;
            old == new && old_body_length > new_body_length
        }
        _ => false,
    }
}

fn s04_system_metadata_matches(
    before: &Option<riscv_instruction_types::FragmentSystemRecord>,
    after: &Option<riscv_instruction_types::FragmentSystemRecord>,
) -> bool {
    match (before, after) {
        (None, None) => true,
        (Some(before), Some(after)) => {
            let mut before = before.clone();
            let mut after = after.clone();
            let specs_match = s04_spec_descriptors_match_except_body_length(
                &before.descriptor_json,
                &after.descriptor_json,
            );
            before.access_bindings.clear();
            after.access_bindings.clear();
            before.descriptor_json.clear();
            after.descriptor_json.clear();
            specs_match && before == after
        }
        _ => false,
    }
}

fn s04_other_instances_match(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> bool {
    original.record.initial_data == candidate.record.initial_data
        && original.record.objects == candidate.record.objects
        && original.record.fragments.len() == candidate.record.fragments.len()
        && original
            .record
            .fragments
            .iter()
            .zip(&candidate.record.fragments)
            .all(|(before, after)| {
                if before.instance_id != after.instance_id {
                    return false;
                }
                if before.instance_id == owner_instance_id {
                    before.kind == after.kind
                        && before.variant == after.variant
                        && before.order_index == after.order_index
                        && before.body_length > after.body_length
                        && before.seed == after.seed
                        && before.private_bases == after.private_bases
                        && before.shared_rw_base == after.shared_rw_base
                        && before.shared_rw_size == after.shared_rw_size
                        && before.control_words == after.control_words
                        && before.ready_words == after.ready_words
                        && before.done_words == after.done_words
                        && before.writable_registers == after.writable_registers
                        && before.readonly_registers == after.readonly_registers
                        && before.temp_registers == after.temp_registers
                        && before.address_registers == after.address_registers
                        && before.internal_join == after.internal_join
                        && before.interleaving == after.interleaving
                        && s04_spec_descriptors_match_except_body_length(
                            &before.descriptor_json,
                            &after.descriptor_json,
                        )
                        && s04_system_metadata_matches(&before.system, &after.system)
                } else {
                    let mut before = before.clone();
                    let mut after = after.clone();
                    before.start_ordinals.clear();
                    after.start_ordinals.clear();
                    before == after
                }
            })
}

fn s04_static_alias_relation_contract_preserved(
    original: &S04StaticAliasEvidence,
    candidate: &S04StaticAliasEvidence,
) -> bool {
    if candidate.body_length == 0
        || candidate.body_length >= original.body_length
        || original.random_body_site_count <= candidate.random_body_site_count
    {
        return false;
    }
    let old_h0 = &original.streams[0];
    let new_h0 = &candidate.streams[0];
    if old_h0.iteration_spans.len() != original.body_length
        || new_h0.iteration_spans.len() != candidate.body_length
    {
        return false;
    }
    let old_first = old_h0.iteration_spans[0].0;
    let new_first = new_h0.iteration_spans[0].0;
    if !s04_instruction_role_sites_equal(old_h0, 0..old_first, new_h0, 0..new_first) {
        return false;
    }
    for index in 0..candidate.body_length {
        let (old_start, old_end) = old_h0.iteration_spans[index];
        let (new_start, new_end) = new_h0.iteration_spans[index];
        if old_end - old_start != new_end - new_start
            || !s04_instruction_role_sites_equal(
                old_h0,
                old_start..old_end,
                new_h0,
                new_start..new_end,
            )
        {
            return false;
        }
    }
    let old_tail_start = old_h0.iteration_spans.last().map_or(old_h0.seal.body_start, |span| span.1);
    let new_tail_start = new_h0.iteration_spans.last().map_or(new_h0.seal.body_start, |span| span.1);
    if !s04_instruction_role_sites_equal(
        old_h0,
        old_tail_start..old_h0.instructions.len(),
        new_h0,
        new_tail_start..new_h0.instructions.len(),
    ) {
        return false;
    }

    let old_h1 = &original.streams[1];
    let new_h1 = &candidate.streams[1];
    if old_h1.random_body_ordinals.len() != original.body_length
        || new_h1.random_body_ordinals.len() != candidate.body_length
    {
        return false;
    }
    for index in 0..candidate.body_length {
        let old_ordinal = old_h1.random_body_ordinals[index];
        let new_ordinal = new_h1.random_body_ordinals[index];
        if !s04_instruction_role_sites_equal(
            old_h1,
            old_ordinal..old_ordinal + 1,
            new_h1,
            new_ordinal..new_ordinal + 1,
        ) {
            return false;
        }
    }
    let retained_old_random = old_h1
        .random_body_ordinals
        .iter()
        .take(candidate.body_length)
        .copied()
        .collect::<BTreeSet<_>>();
    let old_projected = (0..old_h1.instructions.len())
        .filter(|ordinal| {
            old_h1.roles[*ordinal] != FragmentInstructionRole::RandomBody
                || retained_old_random.contains(ordinal)
        })
        .map(|ordinal| (old_h1.instructions[ordinal].as_str(), old_h1.roles[ordinal]))
        .collect::<Vec<_>>();
    let new_full = (0..new_h1.instructions.len())
        .map(|ordinal| (new_h1.instructions[ordinal].as_str(), new_h1.roles[ordinal]))
        .collect::<Vec<_>>();
    old_projected == new_full
}

/// Check whether an independently rebuilt S04 candidate changes only the
/// owner-local suffix of complete static-alias iterations.
pub fn s04_static_alias_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest = serde_json::from_str(
        &original.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let Some(reduction) = candidate_request.s04_static_alias_reduction else {
        return Ok(false);
    };
    let mut expected_request = original_request.clone();
    expected_request.s04_static_alias_reduction = Some(reduction);
    if reduction.owner_instance_id != owner_instance_id
        || original_request.s04_static_alias_reduction.is_some()
        || original_request.randomization != FragmentRandomization::On
        || candidate_request.randomization != FragmentRandomization::On
        || !original_request.rng_scheme.uses_isolated_v3_behavior()
        || candidate_request.rng_scheme != original_request.rng_scheme
        || candidate_request.body_length_range != original_request.body_length_range
        || candidate_request != expected_request
        || original.harts.len() != 2
        || candidate.harts.len() != 2
        || !s04_fragment_identities_match(original, candidate)
        || !s04_other_instances_match(original, candidate, owner_instance_id)
    {
        return Ok(false);
    }
    let original_evidence = s04_static_alias_evidence(original, owner_instance_id)?;
    let candidate_evidence = s04_static_alias_evidence(candidate, owner_instance_id)?;
    if reduction.original_body_length != original_evidence.body_length
        || reduction.body_length != candidate_evidence.body_length
    {
        return Ok(false);
    }
    Ok(s04_static_alias_relation_contract_preserved(
        &original_evidence,
        &candidate_evidence,
    ))
}

/// Remap a failure ordinal through deletion of complete S04 alias iterations.
/// Retained H0 span sites map by their iteration-relative offset; H1 randomized
/// sites map by retained prefix index, and fixed H1 sites map by fixed-site
/// order. Sites in a deleted tail have no remapping.
pub fn s04_static_alias_remap_ordinal(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
    hart_id: u32,
    original_ordinal: usize,
) -> Result<Option<usize>, FragmentValidationError> {
    if !s04_static_alias_candidate_preserves(original, candidate, owner_instance_id)? {
        return Ok(None);
    }
    let old = s04_static_alias_evidence(original, owner_instance_id)?;
    let new = s04_static_alias_evidence(candidate, owner_instance_id)?;
    let Some(old_stream) = old.streams.get(hart_id as usize) else {
        return Ok(None);
    };
    let Some(new_stream) = new.streams.get(hart_id as usize) else {
        return Ok(None);
    };
    if original_ordinal >= old_stream.instructions.len() {
        return Ok(None);
    }
    if hart_id == 0 {
        let Some((old_first, _)) = old_stream.iteration_spans.first().copied() else {
            return Ok(None);
        };
        if original_ordinal < old_first {
            return Ok(Some(original_ordinal));
        }
        for (old_index, &(old_start, old_end)) in old_stream.iteration_spans.iter().enumerate() {
            if original_ordinal >= old_start && original_ordinal < old_end {
                let Some((new_start, new_end)) = new_stream.iteration_spans.get(old_index).copied()
                else {
                    return Ok(None);
                };
                if old_end - old_start != new_end - new_start {
                    return Ok(None);
                }
                return Ok(new_start.checked_add(original_ordinal - old_start));
            }
        }
        let Some((_, old_tail_end)) = old_stream.iteration_spans.last().copied() else {
            return Ok(None);
        };
        let Some((_, new_tail_end)) = new_stream.iteration_spans.last().copied() else {
            return Ok(None);
        };
        if original_ordinal >= old_tail_end {
            return Ok(new_tail_end.checked_add(original_ordinal - old_tail_end));
        }
        return Ok(None);
    }
    if let Some(random_index) = old_stream
        .random_body_ordinals
        .iter()
        .position(|ordinal| *ordinal == original_ordinal)
    {
        return Ok(new_stream.random_body_ordinals.get(random_index).copied());
    }
    let fixed_index = (0..old_stream.instructions.len())
        .filter(|ordinal| !old_stream.random_body_ordinals.contains(ordinal))
        .position(|ordinal| ordinal == original_ordinal);
    let Some(fixed_index) = fixed_index else {
        return Ok(None);
    };
    Ok((0..new_stream.instructions.len())
        .filter(|ordinal| !new_stream.random_body_ordinals.contains(ordinal))
        .nth(fixed_index))
}

/// Recompose S04 after removing complete owner-local alias iterations from the
/// tail. Every candidate is sealed and must retain the full VA0/VA1/write,
/// reads-from and consumer chain for each kept iteration.
pub fn reduce_s04_static_alias_iterations_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS04StaticAliasReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2
        || request.randomization != FragmentRandomization::On
        || !request.rng_scheme.uses_isolated_v3_behavior()
        || request.body_length_range.max == 0
        || request.s04_static_alias_reduction.is_some()
        || request.s06_false_sharing_reduction.is_some()
        || request.b1_address_late_reduction.is_some()
        || request.s07_known_image_reduction.is_some()
        || request.s02_store_merge_reduction.is_some()
        || request.s05_access_reduction.is_some()
        || request.s21_fp_rounding_reduction.is_some()
        || request.b3_runtime_init_invariant_reduction.is_some()
        || request.s22_vector_frozen_consumer_reduction.is_some()
        || request.s15_lrsc_retry_reduction.is_some()
    {
        return Err(FragmentReductionError::Validation(failure(
            "S04 reducer requires an unreduced two-hart V3+ randomized request",
        )));
    }
    let original = s04_static_alias_evidence(program, owner_instance_id)
        .map_err(FragmentReductionError::Validation)?;
    if original.body_length <= 1 {
        if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
            return Err(FragmentReductionError::OriginalDoesNotMatch);
        }
        return Ok(FragmentS04StaticAliasReductionResult {
            program: program.clone(),
            owner_instance_id,
            original_iteration_count: original.body_length,
            reduced_iteration_count: original.body_length,
            original_random_body_site_count: original.random_body_site_count,
            reduced_random_body_site_count: original.random_body_site_count,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }
    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for retained_iterations in 1..original.body_length {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.s04_static_alias_reduction = Some(S04StaticAliasReductionOverride {
            owner_instance_id,
            original_body_length: original.body_length,
            body_length: retained_iterations,
        });
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let persisted_request: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(request) => request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if persisted_request != candidate_request
            || !s04_static_alias_candidate_preserves(program, &candidate, owner_instance_id)
                .unwrap_or(false)
        {
            relation_rejections += 1;
            continue;
        }
        let candidate_evidence = match s04_static_alias_evidence(&candidate, owner_instance_id) {
            Ok(evidence) => evidence,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        return Ok(FragmentS04StaticAliasReductionResult {
            program: candidate,
            owner_instance_id,
            original_iteration_count: original.body_length,
            reduced_iteration_count: candidate_evidence.body_length,
            original_random_body_site_count: original.random_body_site_count,
            reduced_random_body_site_count: candidate_evidence.random_body_site_count,
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }
    Ok(FragmentS04StaticAliasReductionResult {
        program: program.clone(),
        owner_instance_id,
        original_iteration_count: original.body_length,
        reduced_iteration_count: original.body_length,
        original_random_body_site_count: original.random_body_site_count,
        reduced_random_body_site_count: original.random_body_site_count,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

fn s05_access_relation_contract_preserved(
    original_program: &ComposedFragmentProgram,
    candidate_program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    original: &S05AccessLifecycleEvidence,
    candidate: &S05AccessLifecycleEvidence,
) -> bool {
    if candidate.body_length >= original.body_length
        || original.units_by_hart.len() != 2
        || candidate.units_by_hart.len() != 2
        || original.iterations_by_hart.len() != 2
        || candidate.iterations_by_hart.len() != 2
    {
        return false;
    }
    let mut mapping = B1OrdinalMap::new();
    let mut removed = BTreeSet::new();
    for hart in 0..2usize {
        let old_seal = &original.seals[hart];
        let new_seal = &candidate.seals[hart];
        let old_units = &original.units_by_hart[hart];
        let new_units = &candidate.units_by_hart[hart];
        if old_units.len() != original.body_length
            || new_units.len() != candidate.body_length
            || new_units.len() >= old_units.len()
            || old_seal.init_end != new_seal.init_end
            || old_seal.body_start != new_seal.body_start
            || original.instruction_manifest[hart].get(..old_seal.body_start)
                != candidate.instruction_manifest[hart].get(..new_seal.body_start)
            || original.instruction_roles[hart].get(..old_seal.body_start)
                != candidate.instruction_roles[hart].get(..new_seal.body_start)
        {
            return false;
        }
        let mut old_unit_ordinals = BTreeSet::new();
        let mut new_unit_ordinals = BTreeSet::new();
        for unit in old_units {
            for ordinal in unit.0..unit.1 {
                if !old_unit_ordinals.insert(ordinal) {
                    return false;
                }
            }
        }
        for unit in new_units {
            for ordinal in unit.0..unit.1 {
                if !new_unit_ordinals.insert(ordinal) {
                    return false;
                }
            }
        }
        for iteration in 0..new_units.len() {
            let old = old_units[iteration];
            let new = new_units[iteration];
            if original.instruction_manifest[hart].get(old.0..old.1)
                != candidate.instruction_manifest[hart].get(new.0..new.1)
                || original.instruction_roles[hart].get(old.0..old.1)
                    != candidate.instruction_roles[hart].get(new.0..new.1)
                || !b1_map_span(&mut mapping, hart as u32, old, new)
                || !s05_iteration_preserved(
                    &original.iterations_by_hart[hart][iteration],
                    &candidate.iterations_by_hart[hart][iteration],
                    hart as u32,
                    &mapping,
                )
            {
                return false;
            }
        }
        for unit in old_units.iter().skip(new_units.len()) {
            for ordinal in unit.0..unit.1 {
                removed.insert((hart as u32, ordinal));
            }
        }
        let old_skeleton = (0..old_seal.end)
            .filter(|ordinal| !old_unit_ordinals.contains(ordinal))
            .collect::<Vec<_>>();
        let new_skeleton = (0..new_seal.end)
            .filter(|ordinal| !new_unit_ordinals.contains(ordinal))
            .collect::<Vec<_>>();
        if old_skeleton.len() != new_skeleton.len() {
            return false;
        }
        for (old, new) in old_skeleton.into_iter().zip(new_skeleton) {
            if original.instruction_manifest[hart].get(old)
                != candidate.instruction_manifest[hart].get(new)
                || original.instruction_roles[hart].get(old)
                    != candidate.instruction_roles[hart].get(new)
                || mapping.insert((hart as u32, old), (hart as u32, new)).is_some()
            {
                return false;
            }
        }
        let removed_count = removed
            .iter()
            .filter(|(mapped_hart, _)| *mapped_hart == hart as u32)
            .count();
        if old_seal.body_end.checked_sub(removed_count) != Some(new_seal.body_end)
            || old_seal.end.checked_sub(removed_count) != Some(new_seal.end)
            || mapping
                .keys()
                .filter(|(mapped_hart, _)| *mapped_hart == hart as u32)
                .count()
                + removed_count
                != old_seal.end
            || mapping
                .values()
                .filter(|(mapped_hart, _)| *mapped_hart == hart as u32)
                .map(|(_, ordinal)| *ordinal)
                .collect::<BTreeSet<_>>()
                != (0..new_seal.end).collect::<BTreeSet<_>>()
        {
            return false;
        }
    }
    if b1_access_signature(&original.accesses, &mapping, &removed)
        != b1_access_signature(
            &candidate.accesses,
            &identity_b1_mapping_from_s05(candidate),
            &BTreeSet::new(),
        )
        || b1_poll_signature(&original.polls, &mapping)
            != b1_poll_signature(
                &candidate.polls,
                &identity_b1_mapping_from_s05(candidate),
            )
        || s07_dataflow_signature(&original.dataflow_sites, &mapping, &removed)
            != s07_dataflow_signature(
                &candidate.dataflow_sites,
                &identity_b1_mapping_from_s05(candidate),
                &BTreeSet::new(),
            )
    {
        return false;
    }
    s05_other_instances_match(original_program, candidate_program, owner_instance_id)
}

fn s05_iteration_preserved(
    original: &S05AccessIterationEvidence,
    candidate: &S05AccessIterationEvidence,
    hart: u32,
    mapping: &B1OrdinalMap,
) -> bool {
    let mapped = |ordinal: usize| mapping.get(&(hart, ordinal)).map(|(_, ordinal)| *ordinal);
    match (original, candidate) {
        (S05AccessIterationEvidence::Split(before), S05AccessIterationEvidence::Split(after)) => {
            before.hart_id == after.hart_id
                && before.iteration == after.iteration
                && mapped(before.first_ordinal) == Some(after.first_ordinal)
                && mapped(before.end_ordinal - 1).map(|ordinal| ordinal + 1)
                    == Some(after.end_ordinal)
                && mapped(before.wide_store_ordinal) == Some(after.wide_store_ordinal)
                && before.wide_store_version_id == after.wide_store_version_id
                && before.store_data_register == after.store_data_register
                && mapped(before.store_data_producer_ordinal)
                    == Some(after.store_data_producer_ordinal)
                && mapped(before.misaligned_load_ordinal) == Some(after.misaligned_load_ordinal)
                && before.misaligned_load_byte_offset == after.misaligned_load_byte_offset
                && before.misaligned_load_width_bytes == after.misaligned_load_width_bytes
                && before.misaligned_load_destination_register
                    == after.misaligned_load_destination_register
                && mapped(before.load_consumer_ordinal) == Some(after.load_consumer_ordinal)
                && before.load_consumer_mnemonic == after.load_consumer_mnemonic
                && before.consumer_destination_register == after.consumer_destination_register
        }
        (
            S05AccessIterationEvidence::CrossPage(before),
            S05AccessIterationEvidence::CrossPage(after),
        ) => {
            before.hart_id == after.hart_id
                && before.iteration == after.iteration
                && mapped(before.first_ordinal) == Some(after.first_ordinal)
                && mapped(before.end_ordinal - 1).map(|ordinal| ordinal + 1)
                    == Some(after.end_ordinal)
                && mapped(before.payload_producer_ordinal)
                    == Some(after.payload_producer_ordinal)
                && mapped(before.payload_writer_ordinal) == Some(after.payload_writer_ordinal)
                && before.payload_register == after.payload_register
                && mapped(before.wide_store_ordinal) == Some(after.wide_store_ordinal)
                && before.wide_store_version_id == after.wide_store_version_id
                && mapped(before.wide_readback_ordinal) == Some(after.wide_readback_ordinal)
                && before.readback_store_version == after.readback_store_version
                && before.readback_source_byte_count == after.readback_source_byte_count
                && before.readback_destination_register == after.readback_destination_register
                && mapped(before.consumer_ordinal) == Some(after.consumer_ordinal)
                && before.consumer_mnemonic == after.consumer_mnemonic
                && before.consumer_destination_register == after.consumer_destination_register
        }
        _ => false,
    }
}

fn identity_b1_mapping_from_s05(evidence: &S05AccessLifecycleEvidence) -> B1OrdinalMap {
    let mut mapping = B1OrdinalMap::new();
    for (hart, seal) in evidence.seals.iter().enumerate() {
        for ordinal in 0..seal.end {
            mapping.insert((hart as u32, ordinal), (hart as u32, ordinal));
        }
    }
    mapping
}

fn s07_random_body_site_count(evidence: &S07KnownImageLifecycleEvidence) -> usize {
    evidence
        .instruction_roles
        .iter()
        .flatten()
        .filter(|role| **role == FragmentInstructionRole::RandomBody)
        .count()
}

fn s07_known_image_lifecycle_evidence(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
    owner_instance_id: u64,
) -> Result<S07KnownImageLifecycleEvidence, FragmentValidationError> {
    let owner = program
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
        .ok_or_else(|| failure("S07 known-image owner is absent from the sealed program"))?;
    let descriptor: FragmentSpec = serde_json::from_str(&owner.descriptor_json)
        .map_err(|error| failure(format!("S07 owner descriptor is invalid: {error}")))?;
    descriptor
        .validate_for(request)
        .map_err(|error| failure(format!("S07 owner descriptor is invalid: {error}")))?;
    if owner.kind != FragmentKind::StableUpdate
        || owner.variant != "known-image-mirror"
        || descriptor.instance_id != owner_instance_id
        || descriptor.kind != FragmentKind::StableUpdate
        || descriptor.variant != "known-image-mirror"
        || descriptor.body_length != owner.body_length
        || descriptor.rng_scheme != request.rng_scheme
        || owner.body_length == 0
        || owner.seals.len() != 2
        || owner.instruction_manifest.len() != 2
        || owner.instruction_roles.len() != 2
        || request.randomization != FragmentRandomization::On
        || !request.rng_scheme.uses_isolated_v7_behavior()
        || request.amo_width_bytes_domain.is_empty()
        || !owner.dynamic_accesses.is_empty()
    {
        return Err(failure("S07 owner descriptor or sealed Scene identity is invalid"));
    }
    let scene_json = owner.scene_ir_json.as_deref().ok_or_else(|| {
        failure("S07 known-image owner has no sealed Scene/Slot IR evidence")
    })?;
    let scene: S07KnownImageSceneEvidence = serde_json::from_str(scene_json)
        .map_err(|error| failure(format!("S07 Scene evidence is invalid: {error}")))?;
    if scene.scene_ir_schema_version < 32 {
        return Err(failure(
            "S07 iteration reduction requires schema-32 complete iteration spans",
        ));
    }
    let mut units_by_hart = Vec::with_capacity(2);
    let mut random_flow_by_hart = Vec::with_capacity(2);
    for hart in 0..2usize {
        let seal = &owner.seals[hart];
        let manifest = &owner.instruction_manifest[hart];
        let roles = &owner.instruction_roles[hart];
        if seal.init_end > seal.body_start
            || seal.body_start > seal.body_end
            || seal.body_end > seal.end
            || seal.end != manifest.len()
            || seal.end != roles.len()
        {
            return Err(failure(format!(
                "S07 h{hart} has malformed sealed instruction bounds"
            )));
        }
        let mut unit_spans = scene
            .emitter_spans
            .iter()
            .filter(|span| {
                span.hart_id == hart as u32
                    && span.slot_id.starts_with("s07-known-image-iteration-")
            })
            .collect::<Vec<_>>();
        unit_spans.sort_by_key(|span| span.first_ordinal);
        if unit_spans.len() != owner.body_length {
            return Err(failure(format!(
                "S07 h{hart} has {} iteration spans for body length {}",
                unit_spans.len(), owner.body_length
            )));
        }
        let mut expected_first = seal.body_start;
        let mut unit_ranges = Vec::with_capacity(unit_spans.len());
        for (step, span) in unit_spans.iter().enumerate() {
            if span.slot_id != format!("s07-known-image-iteration-h{hart}-i{step}")
                || span.first_ordinal != expected_first
                || span.first_ordinal >= span.end_ordinal
                || span.end_ordinal > seal.body_end
            {
                return Err(failure(format!(
                    "S07 h{hart} iteration {step} is not a complete contiguous BODY span"
                )));
            }
            expected_first = span.end_ordinal;
            let mut accesses = owner
                .accesses
                .iter()
                .filter(|access| {
                    access.hart_id == hart as u32
                        && !access.poll
                        && span.first_ordinal <= access.traceable_ordinal
                        && access.traceable_ordinal < span.end_ordinal
                })
                .collect::<Vec<_>>();
            accesses.sort_by_key(|access| access.local_order);
            let expected_amo_width = request.amo_width_bytes_domain
                [(step + hart) % request.amo_width_bytes_domain.len()];
            if accesses.len() != 4
                || accesses[0].write
                || accesses[0].invariant
                || accesses[1].traceable_ordinal != accesses[0].traceable_ordinal + 1
                || !accesses[1].write
                || !accesses[1].invariant
                || accesses[0].byte_offset != accesses[1].byte_offset
                || accesses[0].width_bytes != accesses[1].width_bytes
                || descriptor.access_widths.is_empty()
                || accesses[0].width_bytes
                    != descriptor.access_widths[step % descriptor.access_widths.len()]
                || accesses[0].byte_offset < owner.shared_rw_base
                || accesses[0]
                    .byte_offset
                    .checked_add(u64::from(accesses[0].width_bytes))
                    .is_none_or(|end| {
                        end > owner.shared_rw_base + u64::from(request.xlen.bits() / 8)
                    })
                || accesses[2].write
                || accesses[2].invariant
                || accesses[3].traceable_ordinal != accesses[2].traceable_ordinal
                || !accesses[3].write
                || !accesses[3].invariant
                || accesses[2].object_id != accesses[3].object_id
                || accesses[2].byte_offset != owner.shared_rw_base
                || accesses[3].byte_offset != owner.shared_rw_base
                || accesses[2].width_bytes != expected_amo_width
                || accesses[3].width_bytes != expected_amo_width
                || reducer_source_mnemonic(&manifest[accesses[2].traceable_ordinal])
                    .is_none_or(|mnemonic| !mnemonic.starts_with("amo"))
            {
                return Err(failure(format!(
                    "S07 h{hart} iteration {step} lacks its exact mirror and invariant AMO quartet"
                )));
            }
            unit_ranges.push((span.first_ordinal, span.end_ordinal));
        }
        let flow_spans = scene
            .emitter_spans
            .iter()
            .filter(|span| {
                span.hart_id == hart as u32 && span.slot_id == "s07-known-image-random-flow"
            })
            .collect::<Vec<_>>();
        if flow_spans.len() != 1 {
            return Err(failure(format!(
                "S07 h{hart} must retain exactly one random producer/AMOOR/consumer span"
            )));
        }
        let flow = flow_spans[0];
        let Some(unit) = unit_ranges
            .iter()
            .find(|(first, end)| *first <= flow.first_ordinal && flow.end_ordinal <= *end)
            .copied()
        else {
            return Err(failure(format!(
                "S07 h{hart} random producer/AMOOR/consumer escapes its iteration"
            )));
        };
        let random_sites = (flow.first_ordinal..flow.end_ordinal)
            .filter(|ordinal| roles[*ordinal] == FragmentInstructionRole::RandomBody)
            .collect::<Vec<_>>();
        if flow.first_ordinal >= flow.end_ordinal
            || flow.end_ordinal - flow.first_ordinal < 4
            || random_sites.len() != 2
            || random_sites[0] != flow.first_ordinal + 1
            || random_sites[1] + 1 != flow.end_ordinal
            || reducer_source_mnemonic(&manifest[random_sites[0]]).as_deref() != Some("addi")
            || reducer_source_mnemonic(&manifest[random_sites[1]]).as_deref() != Some("addi")
            || reducer_source_mnemonic(&manifest[random_sites[0] + 1]).as_deref() != Some("andi")
            || random_sites[1] == 0
            || !reducer_source_mnemonic(&manifest[random_sites[1] - 1])
                .is_some_and(|mnemonic| mnemonic.starts_with("amoor."))
            || unit.0 > flow.first_ordinal
            || unit.1 < flow.end_ordinal
        {
            return Err(failure(format!(
                "S07 h{hart} random flow is not a retained producer -> AMOOR -> consumer chain"
            )));
        }
        units_by_hart.push(unit_ranges);
        random_flow_by_hart.push((flow.first_ordinal, flow.end_ordinal));
    }
    Ok(S07KnownImageLifecycleEvidence {
        body_length: owner.body_length,
        units_by_hart,
        random_flow_by_hart,
        instruction_manifest: owner.instruction_manifest.clone(),
        instruction_roles: owner.instruction_roles.clone(),
        seals: owner.seals.clone(),
        accesses: owner.accesses.clone(),
        polls: owner.polls.clone(),
        dataflow_sites: scene.dataflow_sites,
    })
}

fn s07_fragment_identities_match(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
) -> bool {
    original.record.fragments.len() == candidate.record.fragments.len()
        && original
            .record
            .fragments
            .iter()
            .zip(&candidate.record.fragments)
            .all(|(before, after)| {
                before.instance_id == after.instance_id
                    && before.order_index == after.order_index
                    && before.kind == after.kind
                    && before.variant == after.variant
            })
}

fn s07_other_instances_match(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> bool {
    original.record.initial_data == candidate.record.initial_data
        && original.record.fragments.len() == candidate.record.fragments.len()
        && original
            .record
            .fragments
            .iter()
            .zip(&candidate.record.fragments)
            .all(|(before, after)| {
                if before.instance_id != after.instance_id {
                    return false;
                }
                if before.instance_id == owner_instance_id {
                    before.kind == after.kind
                        && before.variant == after.variant
                        && before.order_index == after.order_index
                        && before.body_length > after.body_length
                        && before.seed == after.seed
                        && before.private_bases == after.private_bases
                        && before.shared_rw_base == after.shared_rw_base
                        && before.shared_rw_size == after.shared_rw_size
                        && before.control_words == after.control_words
                        && before.ready_words == after.ready_words
                        && before.done_words == after.done_words
                } else {
                    before.order_index == after.order_index
                        && before.kind == after.kind
                        && before.variant == after.variant
                        && before.body_length == after.body_length
                        && before.seed == after.seed
                        && before.instruction_manifest == after.instruction_manifest
                        && before.instruction_roles == after.instruction_roles
                        && before.accesses == after.accesses
                        && before.dynamic_accesses == after.dynamic_accesses
                        && before.polls == after.polls
                        && before.seals == after.seals
                        && before.private_bases == after.private_bases
                        && before.shared_rw_base == after.shared_rw_base
                        && before.shared_rw_size == after.shared_rw_size
                        && before.control_words == after.control_words
                }
            })
}

fn s07_known_image_relation_contract_preserved(
    original_program: &ComposedFragmentProgram,
    candidate_program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    original: &S07KnownImageLifecycleEvidence,
    candidate: &S07KnownImageLifecycleEvidence,
) -> bool {
    if candidate.body_length >= original.body_length
        || original.units_by_hart.len() != 2
        || candidate.units_by_hart.len() != 2
        || original.seals.len() != 2
        || candidate.seals.len() != 2
        || original.random_flow_by_hart.len() != 2
        || candidate.random_flow_by_hart.len() != 2
    {
        return false;
    }
    let mut mapping = B1OrdinalMap::new();
    let mut removed = BTreeSet::new();
    for hart in 0..2usize {
        let old_seal = &original.seals[hart];
        let new_seal = &candidate.seals[hart];
        let old_units = &original.units_by_hart[hart];
        let new_units = &candidate.units_by_hart[hart];
        if old_units.len() != original.body_length
            || new_units.len() != candidate.body_length
            || new_units.len() >= old_units.len()
            || old_seal.init_end != new_seal.init_end
            || old_seal.body_start != new_seal.body_start
            || original.instruction_manifest[hart].get(..old_seal.body_start)
                != candidate.instruction_manifest[hart].get(..new_seal.body_start)
            || original.instruction_roles[hart].get(..old_seal.body_start)
                != candidate.instruction_roles[hart].get(..new_seal.body_start)
        {
            return false;
        }
        let mut old_unit_ordinals = BTreeSet::new();
        let mut new_unit_ordinals = BTreeSet::new();
        for unit in old_units {
            for ordinal in unit.0..unit.1 {
                if !old_unit_ordinals.insert(ordinal) {
                    return false;
                }
            }
        }
        for unit in new_units {
            for ordinal in unit.0..unit.1 {
                if !new_unit_ordinals.insert(ordinal) {
                    return false;
                }
            }
        }
        for step in 0..new_units.len() {
            let before = old_units[step];
            let after = new_units[step];
            if before.1 - before.0 != after.1 - after.0
                || original.instruction_manifest[hart].get(before.0..before.1)
                    != candidate.instruction_manifest[hart].get(after.0..after.1)
                || original.instruction_roles[hart].get(before.0..before.1)
                    != candidate.instruction_roles[hart].get(after.0..after.1)
                || !b1_map_span(&mut mapping, hart as u32, before, after)
            {
                return false;
            }
        }
        for unit in old_units.iter().skip(new_units.len()) {
            for ordinal in unit.0..unit.1 {
                removed.insert((hart as u32, ordinal));
            }
        }
        let old_skeleton = (0..old_seal.end)
            .filter(|ordinal| !old_unit_ordinals.contains(ordinal))
            .collect::<Vec<_>>();
        let new_skeleton = (0..new_seal.end)
            .filter(|ordinal| !new_unit_ordinals.contains(ordinal))
            .collect::<Vec<_>>();
        if old_skeleton.len() != new_skeleton.len() {
            return false;
        }
        for (old, new) in old_skeleton.into_iter().zip(new_skeleton) {
            if original.instruction_manifest[hart].get(old)
                != candidate.instruction_manifest[hart].get(new)
                || original.instruction_roles[hart].get(old)
                    != candidate.instruction_roles[hart].get(new)
                || mapping.insert((hart as u32, old), (hart as u32, new)).is_some()
            {
                return false;
            }
        }
        let removed_count = removed
            .iter()
            .filter(|(mapped_hart, _)| *mapped_hart == hart as u32)
            .count();
        if old_seal.body_end.checked_sub(removed_count) != Some(new_seal.body_end)
            || old_seal.end.checked_sub(removed_count) != Some(new_seal.end)
            || mapping
                .keys()
                .filter(|(mapped_hart, _)| *mapped_hart == hart as u32)
                .count()
                + removed_count
                != old_seal.end
            || mapping
                .values()
                .filter(|(mapped_hart, _)| *mapped_hart == hart as u32)
                .map(|(_, ordinal)| *ordinal)
                .collect::<BTreeSet<_>>()
                != (0..new_seal.end).collect::<BTreeSet<_>>()
        {
            return false;
        }
        let old_flow = original.random_flow_by_hart[hart];
        let new_flow = candidate.random_flow_by_hart[hart];
        if old_flow.1 - old_flow.0 != new_flow.1 - new_flow.0
            || mapping.get(&(hart as u32, old_flow.0)).map(|(_, ordinal)| *ordinal)
                != Some(new_flow.0)
            || mapping.get(&(hart as u32, old_flow.1 - 1)).map(|(_, ordinal)| *ordinal)
                != Some(new_flow.1 - 1)
        {
            return false;
        }
    }
    if b1_access_signature(&original.accesses, &mapping, &removed)
        != b1_access_signature(
            &candidate.accesses,
            &identity_b1_mapping_from_s07(candidate),
            &BTreeSet::new(),
        )
        || b1_poll_signature(&original.polls, &mapping)
            != b1_poll_signature(
                &candidate.polls,
                &identity_b1_mapping_from_s07(candidate),
            )
        || s07_dataflow_signature(&original.dataflow_sites, &mapping, &removed)
            != s07_dataflow_signature(
                &candidate.dataflow_sites,
                &identity_b1_mapping_from_s07(candidate),
                &BTreeSet::new(),
            )
    {
        return false;
    }
    s07_other_instances_match(original_program, candidate_program, owner_instance_id)
}

fn identity_b1_mapping_from_s07(evidence: &S07KnownImageLifecycleEvidence) -> B1OrdinalMap {
    let mut mapping = B1OrdinalMap::new();
    for (hart, seal) in evidence.seals.iter().enumerate() {
        for ordinal in 0..seal.end {
            mapping.insert((hart as u32, ordinal), (hart as u32, ordinal));
        }
    }
    mapping
}

fn s07_dataflow_signature(
    sites: &[S01DataflowSiteEvidence],
    mapping: &B1OrdinalMap,
    removed: &BTreeSet<(u32, usize)>,
) -> Option<BTreeSet<(u32, usize, String, Vec<String>, Vec<(u32, usize)>)>> {
    let mut signature = BTreeSet::new();
    for site in sites {
        let source = (site.hart_id, site.ordinal);
        if removed.contains(&source) {
            continue;
        }
        let (_, ordinal) = *mapping.get(&source)?;
        let mut related = Vec::with_capacity(site.related_sites.len());
        for related_site in &site.related_sites {
            let key = (related_site.hart_id, related_site.ordinal);
            if removed.contains(&key) {
                return None;
            }
            let (hart, mapped_ordinal) = *mapping.get(&key)?;
            related.push((hart, mapped_ordinal));
        }
        related.sort_unstable();
        related.dedup();
        if !signature.insert((
            site.hart_id,
            ordinal,
            site.mnemonic.clone(),
            site.roles.clone(),
            related,
        )) {
            return None;
        }
    }
    Some(signature)
}

fn b1_address_late_lifecycle_evidence(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
    owner_instance_id: u64,
) -> Result<B1AddressLateLifecycleEvidence, FragmentValidationError> {
    let owner = program
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
        .ok_or_else(|| failure("B1 AddressLate owner instance is absent from the sealed program"))?;
    let descriptor: FragmentSpec = serde_json::from_str(&owner.descriptor_json).map_err(|error| {
        failure(format!("B1 AddressLate owner descriptor is invalid: {error}"))
    })?;
    descriptor
        .validate_for(request)
        .map_err(|error| failure(format!("B1 AddressLate owner descriptor is invalid: {error}")))?;
    if owner.kind != FragmentKind::PrivateMem
        || owner.variant != "private-memory-mix"
        || descriptor.instance_id != owner_instance_id
        || descriptor.kind != FragmentKind::PrivateMem
        || descriptor.variant != "private-memory-mix"
        || descriptor.body_length != owner.body_length
        || descriptor.rng_scheme != request.rng_scheme
        || descriptor.focused_memory_opcode != request.focus_memory_opcode
        || request.focus_dataflow_relation != Some(DataflowRelationGoal::AddressLate)
        || owner.body_length == 0
        || owner.seals.len() != 2
        || owner.instruction_manifest.len() != 2
        || owner.instruction_roles.len() != 2
    {
        return Err(failure("B1 AddressLate owner descriptor or sealed scene identity is invalid"));
    }
    let scene_json = owner.scene_ir_json.as_deref().ok_or_else(|| {
        failure("B1 AddressLate owner has no sealed Scene/Slot IR evidence")
    })?;
    let scene: B1AddressLateSceneEvidence = serde_json::from_str(scene_json).map_err(|error| {
        failure(format!("B1 AddressLate Scene evidence is invalid: {error}"))
    })?;
    if scene.scene_ir_schema_version < 31 {
        return Err(failure(
            "B1 AddressLate reduction requires schema-31 paired access-unit spans",
        ));
    }
    let relation = scene
        .memory_dataflow_relation
        .filter(|relation| {
            relation.goal == DataflowRelationGoal::AddressLate
                && Some(relation.target_mnemonic.as_str()) == request.focus_memory_opcode.as_deref()
                && relation.hart_relations.len() == 2
        })
        .ok_or_else(|| failure("B1 AddressLate Scene lacks its focused selector/address relation"))?;
    let target_mnemonic = relation.target_mnemonic.clone();
    let mut units_by_hart = Vec::with_capacity(2);
    for hart in 0..2usize {
        let seal = &owner.seals[hart];
        let manifest = &owner.instruction_manifest[hart];
        let roles = &owner.instruction_roles[hart];
        if seal.init_end > seal.body_start
            || seal.body_start > seal.body_end
            || seal.body_end > seal.end
            || seal.end != manifest.len()
            || seal.end != roles.len()
        {
            return Err(failure(format!(
                "B1 AddressLate h{hart} has malformed sealed instruction bounds"
            )));
        }
        let mut spans = scene
            .emitter_spans
            .iter()
            .filter(|span| {
                span.hart_id == hart as u32
                    && span.slot_id.starts_with("b1-address-late-access-unit-")
            })
            .collect::<Vec<_>>();
        spans.sort_by_key(|span| span.first_ordinal);
        if spans.len() != owner.body_length {
            return Err(failure(format!(
                "B1 AddressLate h{hart} has {} sealed access units for body length {}",
                spans.len(), owner.body_length
            )));
        }
        let mut expected_first = seal.body_start;
        let mut units = Vec::with_capacity(spans.len());
        for (step, span) in spans.iter().enumerate() {
            if span.slot_id != format!("b1-address-late-access-unit-h{hart}-i{step}")
                || span.first_ordinal != expected_first
                || span.first_ordinal >= span.end_ordinal
                || span.end_ordinal > seal.body_end
            {
                return Err(failure(format!(
                    "B1 AddressLate h{hart} access unit {step} is not a contiguous sealed BODY unit"
                )));
            }
            expected_first = span.end_ordinal;
            units.push(B1AddressLateUnitEvidence {
                span: (span.first_ordinal, span.end_ordinal),
            });
        }
        if units.is_empty() || expected_first > seal.body_end {
            return Err(failure(format!(
                "B1 AddressLate h{hart} has no complete access-unit prefix"
            )));
        }
        units_by_hart.push(units);
    }
    if relation.hart_relations[0].hart_id != 0 || relation.hart_relations[1].hart_id != 1 {
        return Err(failure("B1 AddressLate relation hart ordering is invalid"));
    }

    for (hart, relation) in relation.hart_relations.iter().enumerate() {
        if relation.target_ordinal < units_by_hart[hart][0].span.0
            || relation.target_ordinal >= units_by_hart[hart][0].span.1
            || relation.producer_ordinals.is_empty()
            || relation.producer_ordinals.iter().any(|ordinal| {
                *ordinal < units_by_hart[hart][0].span.0
                    || *ordinal >= units_by_hart[hart][0].span.1
            })
            || relation.producer_ordinals.last().copied().and_then(|ordinal| ordinal.checked_add(1))
                != Some(relation.target_ordinal)
        {
            return Err(failure(format!(
                "B1 AddressLate h{hart} selector/address target escapes its first complete access unit"
            )));
        }
        let target_dynamic = owner
            .dynamic_accesses
            .iter()
            .filter(|access| {
                access.hart_id == hart as u32
                    && access.traceable_ordinal == relation.target_ordinal
            })
            .collect::<Vec<_>>();
        if target_dynamic.len() != 1 {
            return Err(failure(format!(
                "B1 AddressLate h{hart} target lacks one typed bounded-address record"
            )));
        }
        let dynamic = target_dynamic[0];
        let width = u64::from(relation.target_width_bytes);
        let private = descriptor.resources.private_mem.get(hart).ok_or_else(|| {
            failure(format!("B1 AddressLate h{hart} has no physical private permission"))
        })?;
        let envelope = super::resource::ByteRange::new(
            dynamic.ownership_start,
            dynamic.ownership_end.checked_sub(dynamic.ownership_start).ok_or_else(|| {
                failure("B1 AddressLate dynamic ownership envelope is inverted")
            })?,
        );
        let domain_width = dynamic
            .address_maximum_offset
            .checked_sub(dynamic.address_minimum_offset);
        let target_end = relation.target_byte_offset.checked_add(width);
        if dynamic.record_version != riscv_instruction_types::FRAGMENT_DYNAMIC_ACCESS_RECORD_VERSION
            || dynamic.base_register != relation.address_register
            || dynamic.displacement != 0
            || dynamic.width_bytes != relation.target_width_bytes
            || dynamic.write != request
                .focus_memory_opcode
                .as_deref()
                .and_then(|opcode| request.scalar_memory_operation(opcode))
                .is_some_and(|(_, write, _)| write)
            || dynamic.poll
            || dynamic.address_step_bytes != width
            || dynamic.address_minimum_offset % width != 0
            || dynamic.address_maximum_offset % width != 0
            || domain_width.is_none_or(|span| span % width != 0)
            || dynamic.ownership_start != dynamic.address_minimum_offset
            || dynamic.address_maximum_offset.checked_add(width) != Some(dynamic.ownership_end)
            || target_end.is_none_or(|end| {
                relation.target_byte_offset < dynamic.ownership_start || end > dynamic.ownership_end
            })
            || !private.ranges.contains_range(envelope)
        {
            return Err(failure(format!(
                "B1 AddressLate h{hart} bounded target width, PA, alignment, or private permission is invalid"
            )));
        }
        let manifest = &owner.instruction_manifest[hart];
        let roles = &owner.instruction_roles[hart];
        let producer_mnemonics = relation
            .producer_ordinals
            .iter()
            .map(|ordinal| {
                manifest
                    .get(*ordinal)
                    .and_then(|instruction| reducer_source_mnemonic(instruction))
                    .ok_or_else(|| failure("B1 AddressLate producer has no decoded mnemonic"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let expected_chain_length = if relation.target_width_bytes == 1 { 3 } else { 4 };
        if producer_mnemonics.len() != expected_chain_length
            || producer_mnemonics.get(1).map(String::as_str) != Some("andi")
            || (relation.target_width_bytes > 1
                && producer_mnemonics.get(2).map(String::as_str) != Some("slli"))
            || producer_mnemonics.last().map(String::as_str) != Some("add")
            || roles.get(relation.producer_ordinals[0])
                != Some(&FragmentInstructionRole::RandomBody)
            || relation.producer_ordinals[1..]
                .iter()
                .any(|ordinal| roles.get(*ordinal) != Some(&FragmentInstructionRole::RequiredStep))
            || roles.get(relation.target_ordinal) != Some(&FragmentInstructionRole::RequiredStep)
        {
            return Err(failure(format!(
                "B1 AddressLate h{hart} selector ALU/mask/scale/address/target GPR chain is malformed"
            )));
        }
        let target_instruction = manifest
            .get(relation.target_ordinal)
            .and_then(|instruction| reducer_source_mnemonic(instruction));
        if target_instruction.as_deref() != Some(target_mnemonic.as_str()) {
            return Err(failure(format!(
                "B1 AddressLate h{hart} target instruction does not match the focused opcode"
            )));
        }
        let target_is_store = request
            .focus_memory_opcode
            .as_deref()
            .and_then(|opcode| request.scalar_memory_operation(opcode))
            .map(|(_, is_store, _)| is_store)
            .ok_or_else(|| failure("B1 AddressLate target has no admitted scalar memory form"))?;
        if !target_is_store {
            let consumer_ordinal = relation.consumer_ordinal.ok_or_else(|| {
                failure(format!("B1 AddressLate h{hart} load has no protected consumer"))
            })?;
            let target_end = relation.target_ordinal.checked_add(1);
            let consumer_unit = &units_by_hart[hart][0].span;
            let consumer_site = scene.dataflow_sites.iter().find(|site| {
                site.hart_id == hart as u32 && site.ordinal == consumer_ordinal
            });
            if target_end != Some(consumer_ordinal)
                || consumer_ordinal < consumer_unit.0
                || consumer_ordinal >= consumer_unit.1
                || roles.get(consumer_ordinal) != Some(&FragmentInstructionRole::RandomBody)
                || !consumer_site.is_some_and(|site| {
                    site.roles
                        .iter()
                        .any(|role| role.eq_ignore_ascii_case("consumer"))
                        && site.related_sites.iter().any(|related| {
                            related.hart_id == hart as u32
                                && related.ordinal == relation.target_ordinal
                        })
                })
            {
                return Err(failure(format!(
                    "B1 AddressLate h{hart} load result is not consumed by the protected next RandomBody instruction"
                )));
            }
        } else if relation.consumer_ordinal.is_some() {
            return Err(failure(format!(
                "B1 AddressLate h{hart} store unexpectedly carries a load-result consumer"
            )));
        }
        let in_access_unit = |ordinal: usize| {
            units_by_hart[hart]
                .iter()
                .any(|unit| unit.span.0 <= ordinal && ordinal < unit.span.1)
        };
        for access in owner
            .accesses
            .iter()
            .filter(|access| {
                access.hart_id == hart as u32
                    && !access.poll
                    && in_access_unit(access.traceable_ordinal)
            })
        {
            let access_end = access.byte_offset.checked_add(u64::from(access.width_bytes));
            if access.width_bytes == 0
                || access_end.is_none_or(|end| {
                    !private.ranges.contains_range(super::resource::ByteRange {
                        start: access.byte_offset,
                        end,
                    })
                })
            {
                return Err(failure(format!(
                    "B1 AddressLate h{hart} static PA access escapes its private permission"
                )));
            }
        }
        for access in owner
            .dynamic_accesses
            .iter()
            .filter(|access| {
                access.hart_id == hart as u32
                    && !access.poll
                    && in_access_unit(access.traceable_ordinal)
            })
        {
            let access_end = access.ownership_end;
            if access.width_bytes == 0
                || access.address_step_bytes == 0
                || access.ownership_start >= access.ownership_end
                || !private.ranges.contains_range(super::resource::ByteRange {
                    start: access.ownership_start,
                    end: access_end,
                })
            {
                return Err(failure(format!(
                    "B1 AddressLate h{hart} dynamic PA envelope escapes its private permission"
                )));
            }
        }
    }
    Ok(B1AddressLateLifecycleEvidence {
        body_length: owner.body_length,
        units_by_hart,
        instruction_manifest: owner.instruction_manifest.clone(),
        instruction_roles: owner.instruction_roles.clone(),
        seals: owner.seals.clone(),
        relation,
        dataflow_sites: scene.dataflow_sites,
        accesses: owner.accesses.clone(),
        dynamic_accesses: owner.dynamic_accesses.clone(),
        polls: owner.polls.clone(),
    })
}

fn b1_other_instances_match(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> bool {
    if original.record.fragments.len() != candidate.record.fragments.len()
        || original.record.initial_data != candidate.record.initial_data
    {
        return false;
    }
    original
        .record
        .fragments
        .iter()
        .zip(&candidate.record.fragments)
        .all(|(before, after)| {
            if before.instance_id != after.instance_id {
                return false;
            }
            if before.instance_id == owner_instance_id {
                return before.kind == after.kind
                    && before.variant == after.variant
                    && before.order_index == after.order_index
                    && before.body_length > after.body_length
                    && before.seed == after.seed
                    && before.private_bases == after.private_bases
                    && before.shared_rw_base == after.shared_rw_base
                    && before.shared_rw_size == after.shared_rw_size
                    && before.control_words == after.control_words
                    && before.ready_words == after.ready_words
                    && before.done_words == after.done_words
                    && before.instruction_manifest.len() == after.instruction_manifest.len();
            }
            before.order_index == after.order_index
                && before.kind == after.kind
                && before.variant == after.variant
                && before.body_length == after.body_length
                && before.seed == after.seed
                && before.instruction_manifest == after.instruction_manifest
                && before.instruction_roles == after.instruction_roles
                && before.accesses == after.accesses
                && before.dynamic_accesses == after.dynamic_accesses
                && before.polls == after.polls
                && before.seals == after.seals
                && before.private_bases == after.private_bases
                && before.shared_rw_base == after.shared_rw_base
                && before.shared_rw_size == after.shared_rw_size
                && before.control_words == after.control_words
        })
}

type B1OrdinalMap = BTreeMap<(u32, usize), (u32, usize)>;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct B1DynamicAccessSignature {
    hart_id: u32,
    ordinal: usize,
    fragment_index: usize,
    local_order: u32,
    object_id: String,
    base_register: u8,
    displacement: i64,
    width_bytes: u8,
    write: bool,
    poll: bool,
    invariant: bool,
    address_minimum_offset: u64,
    address_maximum_offset: u64,
    address_step_bytes: u64,
    ownership_start: u64,
    ownership_end: u64,
}

fn b1_address_late_relation_contract_preserved(
    original_program: &ComposedFragmentProgram,
    candidate_program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    original: &B1AddressLateLifecycleEvidence,
    candidate: &B1AddressLateLifecycleEvidence,
) -> bool {
    if candidate.body_length >= original.body_length
        || original.units_by_hart.len() != 2
        || candidate.units_by_hart.len() != 2
        || original.seals.len() != 2
        || candidate.seals.len() != 2
        || original.relation.target_mnemonic != candidate.relation.target_mnemonic
        || original.relation.goal != DataflowRelationGoal::AddressLate
        || candidate.relation.goal != DataflowRelationGoal::AddressLate
    {
        return false;
    }
    let mut mapping = B1OrdinalMap::new();
    let mut removed = BTreeSet::new();
    for hart in 0..2usize {
        let old_seal = &original.seals[hart];
        let new_seal = &candidate.seals[hart];
        let old_units = &original.units_by_hart[hart];
        let new_units = &candidate.units_by_hart[hart];
        if new_units.len() != candidate.body_length
            || old_units.len() != original.body_length
            || new_units.len() >= old_units.len()
            || old_seal.init_end != new_seal.init_end
            || old_seal.body_start != new_seal.body_start
        {
            return false;
        }
        let mut old_unit_ordinals = BTreeSet::new();
        let mut new_unit_ordinals = BTreeSet::new();
        for unit in old_units {
            for ordinal in unit.span.0..unit.span.1 {
                if !old_unit_ordinals.insert(ordinal) {
                    return false;
                }
            }
        }
        for unit in new_units {
            for ordinal in unit.span.0..unit.span.1 {
                if !new_unit_ordinals.insert(ordinal) {
                    return false;
                }
            }
        }
        for step in 0..new_units.len() {
            let before = &old_units[step];
            let after = &new_units[step];
            if before.span.1 - before.span.0 != after.span.1 - after.span.0
                || original.instruction_manifest[hart].get(before.span.0..before.span.1)
                    != candidate.instruction_manifest[hart].get(after.span.0..after.span.1)
                || original.instruction_roles[hart].get(before.span.0..before.span.1)
                    != candidate.instruction_roles[hart].get(after.span.0..after.span.1)
                || !b1_map_span(
                    &mut mapping,
                    hart as u32,
                    before.span,
                    after.span,
                )
            {
                return false;
            }
        }
        for unit in old_units.iter().skip(new_units.len()) {
            for ordinal in unit.span.0..unit.span.1 {
                removed.insert((hart as u32, ordinal));
            }
        }
        let old_skeleton = (0..old_seal.end)
            .filter(|ordinal| !old_unit_ordinals.contains(ordinal))
            .collect::<Vec<_>>();
        let new_skeleton = (0..new_seal.end)
            .filter(|ordinal| !new_unit_ordinals.contains(ordinal))
            .collect::<Vec<_>>();
        if old_skeleton.len() != new_skeleton.len() {
            return false;
        }
        for (old, new) in old_skeleton.into_iter().zip(new_skeleton) {
            if original.instruction_manifest[hart].get(old)
                != candidate.instruction_manifest[hart].get(new)
                || original.instruction_roles[hart].get(old)
                    != candidate.instruction_roles[hart].get(new)
                || mapping.insert((hart as u32, old), (hart as u32, new)).is_some()
            {
                return false;
            }
        }
        let removed_before_body_end = removed
            .iter()
            .filter(|(mapped_hart, ordinal)| {
                *mapped_hart == hart as u32 && *ordinal < old_seal.body_end
            })
            .count();
        if old_seal.body_end.checked_sub(removed_before_body_end) != Some(new_seal.body_end)
            || old_seal.end.checked_sub(
                removed
                    .iter()
                    .filter(|(mapped_hart, _)| *mapped_hart == hart as u32)
                    .count(),
            ) != Some(new_seal.end)
            || mapping
                .keys()
                .filter(|(mapped_hart, _)| *mapped_hart == hart as u32)
                .count()
                + removed
                    .iter()
                    .filter(|(mapped_hart, _)| *mapped_hart == hart as u32)
                    .count()
                != old_seal.end
            || mapping
                .values()
                .filter(|(mapped_hart, _)| *mapped_hart == hart as u32)
                .map(|(_, ordinal)| *ordinal)
                .collect::<BTreeSet<_>>()
                != (0..new_seal.end).collect::<BTreeSet<_>>()
        {
            return false;
        }
    }
    if !b1_memory_relation_signature(&original.relation, &mapping)
        .is_some_and(|mapped| mapped == candidate.relation)
        || b1_access_signature(&original.accesses, &mapping, &removed)
            != b1_access_signature(&candidate.accesses, &identity_b1_mapping(candidate), &BTreeSet::new())
        || b1_dynamic_access_signature(&original.dynamic_accesses, &mapping, &removed)
            != b1_dynamic_access_signature(
                &candidate.dynamic_accesses,
                &identity_b1_mapping(candidate),
                &BTreeSet::new(),
            )
        || b1_poll_signature(&original.polls, &mapping)
            != b1_poll_signature(&candidate.polls, &identity_b1_mapping(candidate))
        || b1_retained_dataflow_signature(original, &mapping, &removed)
            != b1_retained_dataflow_signature(candidate, &identity_b1_mapping(candidate), &BTreeSet::new())
    {
        return false;
    }
    let old_owner = original_program
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id);
    let new_owner = candidate_program.record.fragments.iter().find(|fragment| {
        fragment.instance_id == owner_instance_id
    });
    let (Some(old_owner), Some(new_owner)) = (old_owner, new_owner) else {
        return false;
    };
    new_owner.body_length < old_owner.body_length
}

fn b1_map_span(
    mapping: &mut B1OrdinalMap,
    hart: u32,
    old: (usize, usize),
    new: (usize, usize),
) -> bool {
    if old.1 - old.0 != new.1 - new.0 {
        return false;
    }
    for delta in 0..old.1 - old.0 {
        if mapping
            .insert((hart, old.0 + delta), (hart, new.0 + delta))
            .is_some()
        {
            return false;
        }
    }
    true
}

fn identity_b1_mapping(evidence: &B1AddressLateLifecycleEvidence) -> B1OrdinalMap {
    let mut mapping = B1OrdinalMap::new();
    for (hart, seal) in evidence.seals.iter().enumerate() {
        for ordinal in 0..seal.end {
            mapping.insert((hart as u32, ordinal), (hart as u32, ordinal));
        }
    }
    mapping
}

fn b1_memory_relation_signature(
    relation: &B1AddressLateRelationEvidence,
    mapping: &B1OrdinalMap,
) -> Option<B1AddressLateRelationEvidence> {
    let mut mapped = relation.clone();
    for hart in &mut mapped.hart_relations {
        hart.target_ordinal = mapping.get(&(hart.hart_id, hart.target_ordinal))?.1;
        hart.producer_ordinals = hart
            .producer_ordinals
            .iter()
            .map(|ordinal| mapping.get(&(hart.hart_id, *ordinal)).map(|(_, mapped)| *mapped))
            .collect::<Option<Vec<_>>>()?;
        if let Some(ordinal) = hart.readback_ordinal {
            hart.readback_ordinal = Some(mapping.get(&(hart.hart_id, ordinal))?.1);
        }
        if let Some(ordinal) = hart.consumer_ordinal {
            hart.consumer_ordinal = Some(mapping.get(&(hart.hart_id, ordinal))?.1);
        }
    }
    Some(mapped)
}

fn b1_access_signature(
    accesses: &[FragmentAccessRecord],
    mapping: &B1OrdinalMap,
    removed: &BTreeSet<(u32, usize)>,
) -> Option<Vec<(u32, usize, usize, u32, String, u64, u8, bool, bool, bool)>> {
    let mut signature = Vec::new();
    for access in accesses {
        if removed.contains(&(access.hart_id, access.traceable_ordinal)) {
            continue;
        }
        let (_, ordinal) = *mapping.get(&(access.hart_id, access.traceable_ordinal))?;
        signature.push((
            access.hart_id,
            ordinal,
            access.fragment_index,
            access.local_order,
            access.object_id.clone(),
            access.byte_offset,
            access.width_bytes,
            access.write,
            access.poll,
            access.invariant,
        ));
    }
    signature.sort();
    Some(signature)
}

fn b1_dynamic_access_signature(
    accesses: &[FragmentDynamicAccessRecord],
    mapping: &B1OrdinalMap,
    removed: &BTreeSet<(u32, usize)>,
) -> Option<Vec<B1DynamicAccessSignature>> {
    let mut signature = Vec::new();
    for access in accesses {
        if removed.contains(&(access.hart_id, access.traceable_ordinal)) {
            continue;
        }
        let (_, ordinal) = *mapping.get(&(access.hart_id, access.traceable_ordinal))?;
        signature.push(B1DynamicAccessSignature {
            hart_id: access.hart_id,
            ordinal,
            fragment_index: access.fragment_index,
            local_order: access.local_order,
            object_id: access.object_id.clone(),
            base_register: access.base_register,
            displacement: access.displacement,
            width_bytes: access.width_bytes,
            write: access.write,
            poll: access.poll,
            invariant: access.invariant,
            address_minimum_offset: access.address_minimum_offset,
            address_maximum_offset: access.address_maximum_offset,
            address_step_bytes: access.address_step_bytes,
            ownership_start: access.ownership_start,
            ownership_end: access.ownership_end,
        });
    }
    signature.sort();
    Some(signature)
}

fn b1_poll_signature(
    polls: &[FragmentPollRecord],
    mapping: &B1OrdinalMap,
) -> Option<Vec<(u32, usize, usize, u64, u8, u8, u64)>> {
    let mut signature = Vec::new();
    for poll in polls {
        let load = mapping.get(&(poll.hart_id, poll.load_ordinal))?.1;
        let branch = mapping.get(&(poll.hart_id, poll.branch_ordinal))?.1;
        signature.push((
            poll.hart_id,
            load,
            branch,
            poll.byte_offset,
            poll.width_bytes,
            poll.destination_register,
            poll.published_value,
        ));
    }
    signature.sort();
    Some(signature)
}

fn b1_retained_dataflow_signature(
    evidence: &B1AddressLateLifecycleEvidence,
    mapping: &B1OrdinalMap,
    removed: &BTreeSet<(u32, usize)>,
) -> Option<BTreeSet<(u32, usize, String, Vec<String>, Vec<(u32, usize)>)>> {
    let mut signature = BTreeSet::new();
    for site in &evidence.dataflow_sites {
        let source_key = (site.hart_id, site.ordinal);
        if removed.contains(&source_key) {
            continue;
        }
        let retained_unit_site = evidence
            .units_by_hart
            .get(site.hart_id as usize)
            .is_some_and(|units| {
                units
                    .iter()
                    .any(|unit| unit.span.0 <= site.ordinal && site.ordinal < unit.span.1)
            });
        if !retained_unit_site {
            continue;
        }
        let (_, ordinal) = *mapping.get(&source_key)?;
        let mut related = Vec::new();
        for related_site in &site.related_sites {
            let related_key = (related_site.hart_id, related_site.ordinal);
            if removed.contains(&related_key) {
                return None;
            }
            let (hart, mapped_ordinal) = *mapping.get(&related_key)?;
            related.push((hart, mapped_ordinal));
        }
        related.sort_unstable();
        related.dedup();
        if !signature.insert((
            site.hart_id,
            ordinal,
            site.mnemonic.clone(),
            site.roles.clone(),
            related,
        )) {
            return None;
        }
    }
    Some(signature)
}

fn s02_store_merge_relations(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
) -> Result<BTreeMap<u64, S02LifecycleEvidence>, FragmentValidationError> {
    let mut relations = BTreeMap::new();
    for fragment in &program.record.fragments {
        if fragment.kind != FragmentKind::PrivateMem || fragment.variant != "store-merge" {
            continue;
        }
        let descriptor: FragmentSpec = serde_json::from_str(&fragment.descriptor_json).map_err(
            |error| failure(format!("S02 instance {} descriptor is invalid: {error}", fragment.instance_id)),
        )?;
        if descriptor.instance_id != fragment.instance_id
            || descriptor.kind != fragment.kind
            || descriptor.variant != fragment.variant
            || descriptor.body_length != fragment.body_length
            || descriptor.rng_scheme != request.rng_scheme
            || fragment.body_length == 0
            || fragment.seals.len() != 2
            || fragment.instruction_roles.len() != 2
            || fragment.instruction_manifest.len() != 2
        {
            return Err(failure(format!(
                "S02 instance {} descriptor differs from its selected sealed instance",
                fragment.instance_id
            )));
        }
        let scene_json = fragment.scene_ir_json.as_deref().ok_or_else(|| {
            failure(format!("S02 instance {} has no persisted Scene evidence", fragment.instance_id))
        })?;
        let scene: S02SceneEvidence = serde_json::from_str(scene_json).map_err(|error| {
            failure(format!("S02 instance {} Scene evidence is invalid: {error}", fragment.instance_id))
        })?;
        if scene.scene_ir_schema_version < 22 {
            return Err(failure(format!(
                "S02 instance {} predates schema-22 emitter-span evidence",
                fragment.instance_id
            )));
        }
        let mut merge_plans = Vec::new();
        for plan in &scene.executable_slot_plans {
            if plan.get("slot_kind").and_then(serde_json::Value::as_str) != Some("PrivateMemory") {
                continue;
            }
            let Some(iterations) = plan
                .get("contract")
                .and_then(|contract| contract.get("store_merge_iterations"))
            else {
                continue;
            };
            let iterations: Vec<S02StoreMergeIterationEvidence> = serde_json::from_value(
                iterations.clone(),
            )
            .map_err(|error| failure(format!("S02 iteration evidence is invalid: {error}")))?;
            merge_plans.push(iterations);
        }
        let [iterations] = merge_plans.as_slice() else {
            return Err(failure(format!(
                "S02 instance {} does not have one unique typed PrivateMemory iteration plan",
                fragment.instance_id
            )));
        };
        let mut iterations_by_hart = [Vec::new(), Vec::new()];
        for iteration in iterations {
            let hart = usize::try_from(iteration.hart_id)
                .map_err(|_| failure("S02 iteration hart does not fit host index"))?;
            let Some(hart_iterations) = iterations_by_hart.get_mut(hart) else {
                return Err(failure("S02 iteration refers to an invalid hart"));
            };
            hart_iterations.push(iteration.clone());
        }
        for hart in 0..2usize {
            iterations_by_hart[hart].sort_by_key(|iteration| iteration.iteration);
            if iterations_by_hart[hart].len() != fragment.body_length
                || iterations_by_hart[hart]
                    .iter()
                    .enumerate()
                    .any(|(index, iteration)| {
                        iteration.hart_id != hart as u32 || iteration.iteration != index
                    })
            {
                return Err(failure(format!(
                    "S02 instance {} h{hart} does not have one ordered complete merge per body iteration",
                    fragment.instance_id
                )));
            }
        }
        if iterations_by_hart[0].len() != iterations_by_hart[1].len() {
            return Err(failure("S02 paired harts have asymmetric merge iteration counts"));
        }

        let mut instruction_manifest: [Vec<String>; 2] = [Vec::new(), Vec::new()];
        let mut instruction_roles: [Vec<FragmentInstructionRole>; 2] = [Vec::new(), Vec::new()];
        let mut seals = [
            riscv_instruction_types::FragmentHartSealRecord::default(),
            riscv_instruction_types::FragmentHartSealRecord::default(),
        ];
        let mut accesses = [Vec::new(), Vec::new()];
        let mut init_accesses = [Vec::new(), Vec::new()];
        for hart in 0..2usize {
            let traceable_manifest = fragment.instruction_manifest[hart]
                .iter()
                .filter(|instruction| reducer_source_mnemonic(instruction).is_some())
                .cloned()
                .collect::<Vec<_>>();
            if traceable_manifest.len() != fragment.seals[hart].end
                || fragment.instruction_roles[hart].len() != fragment.seals[hart].end
            {
                return Err(failure(format!(
                    "S02 instance {} h{hart} manifest, role and seal lengths differ",
                    fragment.instance_id
                )));
            }
            seals[hart] = fragment.seals[hart].clone();
            instruction_manifest[hart] = traceable_manifest;
            instruction_roles[hart] = fragment.instruction_roles[hart].clone();
            if seals[hart].init_end > seals[hart].body_start
                || seals[hart].body_start > seals[hart].body_end
                || seals[hart].body_end > seals[hart].end
            {
                return Err(failure(format!("S02 instance {} h{hart} has invalid sealed bounds", fragment.instance_id)));
            }
            for access in fragment.accesses.iter().filter(|access| access.hart_id == hart as u32) {
                let evidence = S02AccessFootprintEvidence::Static {
                    ordinal: access.traceable_ordinal,
                    local_order: access.local_order,
                    object_id: access.object_id.clone(),
                    byte_offset: access.byte_offset,
                    width_bytes: access.width_bytes,
                    write: access.write,
                    poll: access.poll,
                    invariant: access.invariant,
                };
                if access.traceable_ordinal >= seals[hart].end {
                    return Err(failure("S02 static access lies outside its hart seal"));
                }
                if access.traceable_ordinal < seals[hart].body_start {
                    init_accesses[hart].push(evidence.clone());
                }
                accesses[hart].push(evidence);
            }
            for access in fragment.dynamic_accesses.iter().filter(|access| access.hart_id == hart as u32) {
                if access.traceable_ordinal >= seals[hart].end {
                    return Err(failure("S02 dynamic access lies outside its hart seal"));
                }
                accesses[hart].push(S02AccessFootprintEvidence::Dynamic {
                    ordinal: access.traceable_ordinal,
                    local_order: access.local_order,
                    object_id: access.object_id.clone(),
                    base_register: access.base_register,
                    displacement: access.displacement,
                    width_bytes: access.width_bytes,
                    write: access.write,
                    poll: access.poll,
                    invariant: access.invariant,
                    address_minimum_offset: access.address_minimum_offset,
                    address_maximum_offset: access.address_maximum_offset,
                    address_step_bytes: access.address_step_bytes,
                    ownership_start: access.ownership_start,
                    ownership_end: access.ownership_end,
                });
            }
            accesses[hart].sort_by_key(s02_access_ordinal);
            init_accesses[hart].sort_by_key(s02_access_ordinal);
        }
        let sites = scene
            .dataflow_sites
            .iter()
            .map(|site| ((site.hart_id, site.ordinal), site))
            .collect::<BTreeMap<_, _>>();
        if sites.len() != scene.dataflow_sites.len() {
            return Err(failure("S02 Scene repeats a typed dataflow site"));
        }
        let wide = u8::try_from(request.xlen.bits() / 8)
            .map_err(|_| failure("S02 XLEN width overflows host representation"))?;
        let mut accounted_random_body = [BTreeSet::new(), BTreeSet::new()];
        for hart in 0..2usize {
            let mut previous_iteration_end = seals[hart].body_start;
            for iteration in &iterations_by_hart[hart] {
                s02_validate_iteration(
                    fragment.instance_id,
                    hart,
                    iteration,
                    wide,
                    request,
                    &instruction_manifest[hart],
                    &instruction_roles[hart],
                    &scene.emitter_spans,
                    &sites,
                    &accesses[hart],
                    previous_iteration_end,
                    seals[hart].body_end,
                    &mut accounted_random_body[hart],
                )?;
                previous_iteration_end = iteration.accumulator_writer_ordinal + 1;
            }
            if accounted_random_body[hart].iter().any(|ordinal| {
                *ordinal < seals[hart].body_start || *ordinal >= seals[hart].body_end
            }) {
                return Err(failure("S02 RandomBody span escapes the sealed BODY"));
            }
            for ordinal in seals[hart].body_start..seals[hart].body_end {
                if instruction_roles[hart][ordinal] == FragmentInstructionRole::RandomBody
                    && !accounted_random_body[hart].contains(&ordinal)
                {
                    return Err(failure(format!(
                        "S02 instance {} h{hart} has RandomBody work outside its checked merge slots",
                        fragment.instance_id
                    )));
                }
            }
        }
        let random_body_instruction_count = instruction_roles
            .iter()
            .zip(&seals)
            .map(|(roles, seal)| {
                roles[seal.body_start..seal.body_end]
                    .iter()
                    .filter(|role| **role == FragmentInstructionRole::RandomBody)
                    .count()
            })
            .sum();
        let evidence = S02LifecycleEvidence {
            iterations_by_hart,
            random_body_instruction_count,
            instruction_manifest,
            instruction_roles,
            seals,
            accesses,
            init_accesses,
        };
        if relations.insert(fragment.instance_id, evidence).is_some() {
            return Err(failure(format!("S02 relation repeats instance id {}", fragment.instance_id)));
        }
    }
    if relations.is_empty() {
        return Err(failure("request has no active schema-22 S02 store-merge relation"));
    }
    Ok(relations)
}

fn s02_access_ordinal(access: &S02AccessFootprintEvidence) -> usize {
    match access {
        S02AccessFootprintEvidence::Static { ordinal, .. }
        | S02AccessFootprintEvidence::Dynamic { ordinal, .. } => *ordinal,
    }
}

fn s02_validate_iteration(
    instance_id: u64,
    hart: usize,
    iteration: &S02StoreMergeIterationEvidence,
    wide: u8,
    request: &FragmentProgramRequest,
    instruction_manifest: &[String],
    instruction_roles: &[FragmentInstructionRole],
    spans: &[S02EmitterSpanEvidence],
    sites: &BTreeMap<(u32, usize), &S01DataflowSiteEvidence>,
    accesses: &[S02AccessFootprintEvidence],
    previous_iteration_end: usize,
    body_end: usize,
    accounted_random_body: &mut BTreeSet<usize>,
) -> Result<(), FragmentValidationError> {
    let iteration_id = iteration.iteration;
    if iteration.hart_id != hart as u32
        || wide < 4
        || iteration.load_width_bytes != wide
        || iteration.store_ordinals.len() != 3
        || iteration.store_version_ids.len() != 3
        || iteration.store_data_registers.len() != 3
        || iteration.store_data_producer_ordinals.len() != 3
        || iteration.store_data_producer_ordinals[0].first().is_none()
        || iteration.read_byte_sources.len() != wide as usize
        || iteration.load_destination_register != request.registers.result
        || iteration.accumulator_writer_ordinal < iteration.load_consumer_ordinal
    {
        return Err(failure(format!(
            "S02 instance {instance_id} h{hart} iteration {iteration_id} has incomplete typed merge evidence"
        )));
    }
    let [wide_store, half_store, byte_store] = iteration.store_ordinals.as_slice() else {
        return Err(failure("S02 store ordinal vector is malformed"));
    };
    if !(*wide_store < *half_store
        && *half_store < *byte_store
        && *byte_store < iteration.load_ordinal
        && iteration.load_ordinal < iteration.load_consumer_ordinal
        && iteration.load_consumer_ordinal <= iteration.accumulator_writer_ordinal
        && iteration.accumulator_writer_ordinal < body_end
        && previous_iteration_end <= iteration.store_data_producer_ordinals[0][0])
    {
        return Err(failure(format!(
            "S02 instance {instance_id} h{hart} iteration {iteration_id} changed producer/store/load/consumer order"
        )));
    }
    if iteration.store_version_ids.iter().any(String::is_empty)
        || iteration.store_version_ids.iter().collect::<BTreeSet<_>>().len() != 3
        || iteration.store_data_registers.iter().any(|register| *register == 0)
        || [*wide_store, *half_store, *byte_store]
            .into_iter()
            .any(|ordinal| {
                instruction_roles.get(ordinal) != Some(&FragmentInstructionRole::RequiredStep)
            })
    {
        return Err(failure(format!(
            "S02 instance {instance_id} h{hart} iteration {iteration_id} has invalid store versions or fixed store roles"
        )));
    }
    for (store_index, producer_pair) in iteration.store_data_producer_ordinals.iter().enumerate() {
        let [first, last] = producer_pair.as_slice() else {
            return Err(failure("S02 store lacks a complete two-step RandomBody payload chain"));
        };
        let store = iteration.store_ordinals[store_index];
        if !(*first < *last && *last < store && *first >= previous_iteration_end)
            || instruction_roles.get(*first) != Some(&FragmentInstructionRole::RandomBody)
            || instruction_roles.get(*last) != Some(&FragmentInstructionRole::RandomBody)
        {
            return Err(failure(format!(
                "S02 instance {instance_id} h{hart} iteration {iteration_id} has an invalid payload producer pair"
            )));
        }
        let span_id = format!("s02-store-merge-h{hart}-i{iteration_id}-payload-{store_index}");
        s02_require_random_span(
            instance_id,
            hart,
            &span_id,
            &[*first, *last],
            spans,
            instruction_roles,
            accounted_random_body,
        )?;
        s02_require_reciprocal_edge(sites, hart as u32, *first, hart as u32, *last)?;
        s02_require_reciprocal_edge(sites, hart as u32, *last, hart as u32, store)?;
        let instruction = instruction_manifest
            .get(*last)
            .and_then(|text| reducer_source_mnemonic(text));
        if instruction.is_none() {
            return Err(failure("S02 payload producer is absent from the source manifest"));
        }
    }
    if iteration.dynamic_address_register.is_some()
        != iteration.dynamic_address_index_producer_ordinal.is_some()
        || iteration.dynamic_address_register.is_some()
            != iteration.dynamic_address_writer_ordinal.is_some()
    {
        return Err(failure("S02 dynamic-address evidence is partial"));
    }
    if let (Some(index), Some(writer), Some(base_register)) = (
        iteration.dynamic_address_index_producer_ordinal,
        iteration.dynamic_address_writer_ordinal,
        iteration.dynamic_address_register,
    ) {
        if base_register != request.registers.address
            || index >= writer
            || writer >= *wide_store
        {
            return Err(failure("S02 dynamic address producer is out of order or uses the wrong register"));
        }
        let span_id = format!("s02-store-merge-h{hart}-i{iteration_id}-address-producer");
        s02_require_random_span(
            instance_id,
            hart,
            &span_id,
            &[index],
            spans,
            instruction_roles,
            accounted_random_body,
        )?;
        if let (Some(mask), Some(shift)) = (
            iteration.dynamic_address_mask_ordinal,
            iteration.dynamic_address_shift_ordinal,
        ) {
            if !(index < mask && mask < shift && shift < writer) {
                return Err(failure("S02 dynamic address selector chain was reordered"));
            }
            s02_require_reciprocal_edge(sites, hart as u32, index, hart as u32, mask)?;
            s02_require_reciprocal_edge(sites, hart as u32, mask, hart as u32, shift)?;
            s02_require_reciprocal_edge(sites, hart as u32, shift, hart as u32, writer)?;
        } else {
            return Err(failure("S02 dynamic address selector is missing its mask or shift"));
        }
        for access in iteration
            .store_ordinals
            .iter()
            .copied()
            .chain(std::iter::once(iteration.load_ordinal))
        {
            s02_require_reciprocal_edge(sites, hart as u32, writer, hart as u32, access)?;
        }
    } else if iteration.dynamic_address_mask_ordinal.is_some()
        || iteration.dynamic_address_shift_ordinal.is_some()
    {
        return Err(failure("S02 static-address iteration carries dynamic selector ordinals"));
    }
    let consumer_span = format!("s02-store-merge-h{hart}-i{iteration_id}-readback-consumer");
    s02_require_random_span(
        instance_id,
        hart,
        &consumer_span,
        &[iteration.load_consumer_ordinal, iteration.accumulator_writer_ordinal],
        spans,
        instruction_roles,
        accounted_random_body,
    )?;
    s02_require_reciprocal_edge(
        sites,
        hart as u32,
        iteration.load_ordinal,
        hart as u32,
        iteration.load_consumer_ordinal,
    )?;
    if iteration.accumulator_writer_ordinal != iteration.load_consumer_ordinal {
        s02_require_reciprocal_edge(
            sites,
            hart as u32,
            iteration.load_consumer_ordinal,
            hart as u32,
            iteration.accumulator_writer_ordinal,
        )?;
    }
    if instruction_roles.get(iteration.load_ordinal) != Some(&FragmentInstructionRole::RequiredStep)
        || instruction_roles.get(iteration.load_consumer_ordinal)
            != Some(&FragmentInstructionRole::RandomBody)
        || !request.supports_instruction(&iteration.load_consumer_mnemonic)
        || reducer_source_mnemonic(
            instruction_manifest
                .get(iteration.load_consumer_ordinal)
                .ok_or_else(|| failure("S02 consumer is outside the instruction manifest"))?,
        )
        .as_deref()
            != Some(iteration.load_consumer_mnemonic.as_str())
    {
        return Err(failure(format!(
            "S02 instance {instance_id} h{hart} iteration {iteration_id} changed its merged load or ordinary consumer"
        )));
    }

    let access_at = |ordinal: usize| -> Result<&S02AccessFootprintEvidence, FragmentValidationError> {
        let matches = accesses
            .iter()
            .filter(|access| s02_access_ordinal(access) == ordinal)
            .collect::<Vec<_>>();
        let [access] = matches.as_slice() else {
            return Err(failure(format!("S02 access ordinal {ordinal} is absent or duplicated")));
        };
        Ok(*access)
    };
    let expected = [
        (*wide_store, true, wide, 0i64),
        (*half_store, true, 2, 2i64),
        (*byte_store, true, 1, 3i64),
        (iteration.load_ordinal, false, wide, 0i64),
    ];
    let mut static_base = None;
    let mut dynamic_domain = None;
    for (ordinal, write, width, displacement) in expected {
        let access = access_at(ordinal)?;
        match access {
            S02AccessFootprintEvidence::Static {
                object_id,
                byte_offset,
                width_bytes,
                write: actual_write,
                poll,
                invariant,
                ..
            } => {
                if iteration.dynamic_address_register.is_some()
                    || object_id.as_str()
                        != riscv_instruction_types::fragments::FRAGMENT_DATA_SYMBOL
                    || *width_bytes != width
                    || *actual_write != write
                    || *poll
                    || *invariant
                {
                    return Err(failure("S02 static store-merge footprint differs from the typed access"));
                }
                let displacement = u64::try_from(displacement)
                    .map_err(|_| failure("S02 expected displacement is negative"))?;
                let base = byte_offset.checked_sub(displacement)
                    .ok_or_else(|| failure("S02 static access underflows its merge base"))?;
                if static_base.replace(base).is_some_and(|previous| previous != base) {
                    return Err(failure("S02 static accesses do not share one merge base"));
                }
            }
            S02AccessFootprintEvidence::Dynamic {
                object_id,
                base_register,
                displacement: actual_displacement,
                width_bytes,
                write: actual_write,
                poll,
                invariant,
                address_minimum_offset,
                address_maximum_offset,
                address_step_bytes,
                ownership_start,
                ownership_end,
                ..
            } => {
                if iteration.dynamic_address_register != Some(*base_register)
                    || object_id.as_str()
                        != riscv_instruction_types::fragments::FRAGMENT_DATA_SYMBOL
                    || *actual_displacement != displacement
                    || *width_bytes != width
                    || *actual_write != write
                    || *poll
                    || *invariant
                    || *address_minimum_offset > *address_maximum_offset
                    || *address_step_bytes != 16
                    || *ownership_start
                        != address_minimum_offset.checked_add(displacement as u64)
                            .ok_or_else(|| failure("S02 dynamic ownership start overflows"))?
                    || *ownership_end
                        != address_maximum_offset
                            .checked_add(displacement as u64)
                            .and_then(|start| start.checked_add(u64::from(width)))
                            .ok_or_else(|| failure("S02 dynamic ownership end overflows"))?
                {
                    return Err(failure("S02 dynamic store-merge footprint differs from its address contract"));
                }
                let domain = (*base_register, *address_minimum_offset, *address_maximum_offset, *address_step_bytes);
                if dynamic_domain.replace(domain).is_some_and(|previous| previous != domain) {
                    return Err(failure("S02 dynamic merge accesses use different address domains"));
                }
            }
        }
    }
    if static_base.is_some() == dynamic_domain.is_some() {
        return Err(failure("S02 merge iteration mixes or omits its address footprint"));
    }
    let mut expected_sources = Vec::with_capacity(wide as usize);
    for load_byte_index in 0..wide {
        let source = [(0u8, wide), (2u8, 2), (3u8, 1)]
            .into_iter()
            .enumerate()
            .filter(|(_, (start, width))| {
                load_byte_index >= *start && load_byte_index < start.saturating_add(*width)
            })
            .last()
            .ok_or_else(|| failure("S02 readback byte has no preceding store source"))?;
        let (store_index, (store_byte_start, _)) = source;
        expected_sources.push(S02ByteSourceEvidence {
            load_byte_index,
            store_ordinal: iteration.store_ordinals[store_index],
            store_version_id: iteration.store_version_ids[store_index].clone(),
            store_byte_index: load_byte_index - store_byte_start,
        });
    }
    if iteration.read_byte_sources != expected_sources {
        return Err(failure(format!(
            "S02 instance {instance_id} h{hart} iteration {iteration_id} changed the youngest-store byte-source map"
        )));
    }
    Ok(())
}

fn s02_require_random_span(
    instance_id: u64,
    hart: usize,
    slot_id: &str,
    required_ordinals: &[usize],
    spans: &[S02EmitterSpanEvidence],
    roles: &[FragmentInstructionRole],
    accounted_random_body: &mut BTreeSet<usize>,
) -> Result<(), FragmentValidationError> {
    let matches = spans
        .iter()
        .filter(|span| span.hart_id == hart as u32 && span.slot_id == slot_id)
        .collect::<Vec<_>>();
    let [span] = matches.as_slice() else {
        return Err(failure(format!(
            "S02 instance {instance_id} h{hart} lacks unique emitter span `{slot_id}`"
        )));
    };
    if span.first_ordinal >= span.end_ordinal
        || span.random_body_instruction_count != span.end_ordinal - span.first_ordinal
        || span.end_ordinal > roles.len()
        || (span.first_ordinal..span.end_ordinal)
            .any(|ordinal| roles[ordinal] != FragmentInstructionRole::RandomBody)
        || required_ordinals
            .iter()
            .any(|ordinal| *ordinal < span.first_ordinal || *ordinal >= span.end_ordinal)
    {
        return Err(failure(format!(
            "S02 instance {instance_id} h{hart} emitter span `{slot_id}` is malformed"
        )));
    }
    for ordinal in span.first_ordinal..span.end_ordinal {
        if !accounted_random_body.insert(ordinal) {
            return Err(failure("S02 RandomBody instruction belongs to overlapping merge spans"));
        }
    }
    Ok(())
}

fn s02_require_reciprocal_edge(
    sites: &BTreeMap<(u32, usize), &S01DataflowSiteEvidence>,
    from_hart: u32,
    from_ordinal: usize,
    to_hart: u32,
    to_ordinal: usize,
) -> Result<(), FragmentValidationError> {
    let edge = |from: (u32, usize), to: (u32, usize)| {
        sites.get(&from).is_some_and(|site| {
            site.related_sites
                .iter()
                .any(|related| (related.hart_id, related.ordinal) == to)
        })
    };
    if !edge((from_hart, from_ordinal), (to_hart, to_ordinal))
        || !edge((to_hart, to_ordinal), (from_hart, from_ordinal))
    {
        return Err(failure(format!(
            "S02 dataflow edge h{from_hart}:o{from_ordinal} -> h{to_hart}:o{to_ordinal} is absent or non-reciprocal"
        )));
    }
    Ok(())
}

fn s02_store_merge_relation_contract_preserved(
    original_program: &ComposedFragmentProgram,
    candidate_program: &ComposedFragmentProgram,
    original: &BTreeMap<u64, S02LifecycleEvidence>,
    candidate: &BTreeMap<u64, S02LifecycleEvidence>,
    owner_instance_id: u64,
) -> bool {
    if original.keys().ne(candidate.keys())
        || original_program.harts.len() != 2
        || candidate_program.harts.len() != 2
        || original_program.record.initial_data != candidate_program.record.initial_data
        || original_program.record.objects != candidate_program.record.objects
        || original_program.record.control_base != candidate_program.record.control_base
        || original_program.record.control_word_stride != candidate_program.record.control_word_stride
        || original_program.record.control_word_count != candidate_program.record.control_word_count
    {
        return false;
    }
    let (Some(before), Some(after)) = (
        original.get(&owner_instance_id),
        candidate.get(&owner_instance_id),
    ) else {
        return false;
    };
    for (instance_id, original_relation) in original {
        let Some(candidate_relation) = candidate.get(instance_id) else {
            return false;
        };
        let before_iterations = original_relation.iterations_by_hart[0].len();
        let after_iterations = candidate_relation.iterations_by_hart[0].len();
        if before_iterations == 0
            || after_iterations == 0
            || after_iterations > before_iterations
            || original_relation.iterations_by_hart[1].len() != before_iterations
            || candidate_relation.iterations_by_hart[1].len() != after_iterations
        {
            return false;
        }
        let Some(original_fragment) = original_program
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == *instance_id)
        else {
            return false;
        };
        let Some(candidate_fragment) = candidate_program
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == *instance_id)
        else {
            return false;
        };
        if original_fragment.seed != candidate_fragment.seed
            || original_fragment.random_streams != candidate_fragment.random_streams
            || original_fragment.private_bases != candidate_fragment.private_bases
            || original_fragment.shared_rw_base != candidate_fragment.shared_rw_base
            || original_fragment.shared_rw_size != candidate_fragment.shared_rw_size
            || original_fragment.shared_access != candidate_fragment.shared_access
            || original_fragment.interleaving != candidate_fragment.interleaving
            || original_fragment.internal_join != candidate_fragment.internal_join
            || original_fragment.control_words != candidate_fragment.control_words
            || original_fragment.ready_words != candidate_fragment.ready_words
            || original_fragment.done_words != candidate_fragment.done_words
            || original_fragment.writable_registers != candidate_fragment.writable_registers
            || original_fragment.readonly_registers != candidate_fragment.readonly_registers
            || original_fragment.temp_registers != candidate_fragment.temp_registers
            || original_fragment.address_registers != candidate_fragment.address_registers
            || original_fragment.polls != candidate_fragment.polls
            || original_fragment.retries != candidate_fragment.retries
            || original_fragment.system != candidate_fragment.system
        {
            return false;
        }
        if *instance_id != owner_instance_id && original_fragment != candidate_fragment {
            // This reducer changes exactly one selected S02 instance. Exact
            // record equality prevents a deterministic recompose from
            // silently perturbing another scenario's source, access, or
            // lifecycle evidence.
            return false;
        }
        for hart in 0..2usize {
            let old_seal = &original_relation.seals[hart];
            let new_seal = &candidate_relation.seals[hart];
            if old_seal.init_end != new_seal.init_end
                || old_seal.body_start != new_seal.body_start
                || old_seal.end - old_seal.body_end != new_seal.end - new_seal.body_end
                || after_iterations >= before_iterations && new_seal.body_end != old_seal.body_end
                || original_relation.iterations_by_hart[hart]
                    .last()
                    .is_none_or(|iteration| iteration.accumulator_writer_ordinal + 1 != old_seal.body_end)
                || after_iterations < before_iterations
                    && candidate_relation.iterations_by_hart[hart]
                        .last()
                        .is_none_or(|iteration| iteration.accumulator_writer_ordinal + 1 != new_seal.body_end)
            {
                return false;
            }
            let prefix_end = new_seal.body_end;
            if original_relation.instruction_manifest[hart].get(..prefix_end)
                    != candidate_relation.instruction_manifest[hart].get(..prefix_end)
                || original_relation.instruction_roles[hart].get(..prefix_end)
                    != candidate_relation.instruction_roles[hart].get(..prefix_end)
                || original_relation.instruction_manifest[hart].get(old_seal.body_end..old_seal.end)
                    != candidate_relation.instruction_manifest[hart].get(new_seal.body_end..new_seal.end)
                || original_relation.instruction_roles[hart].get(old_seal.body_end..old_seal.end)
                    != candidate_relation.instruction_roles[hart].get(new_seal.body_end..new_seal.end)
                || original_relation.init_accesses[hart] != candidate_relation.init_accesses[hart]
            {
                return false;
            }
            for iteration in 0..after_iterations {
                if original_relation.iterations_by_hart[hart][iteration]
                    != candidate_relation.iterations_by_hart[hart][iteration]
                {
                    return false;
                }
                let retained_end = candidate_relation.iterations_by_hart[hart][iteration]
                    .accumulator_writer_ordinal + 1;
                if original_relation.accesses[hart]
                    .iter()
                    .filter(|access| s02_access_ordinal(access) <= retained_end)
                    .ne(candidate_relation.accesses[hart]
                        .iter()
                        .filter(|access| s02_access_ordinal(access) <= retained_end))
                {
                    return false;
                }
            }
            let old_suffix = original_relation.accesses[hart]
                .iter()
                .filter(|access| s02_access_ordinal(access) >= old_seal.body_end)
                .map(s02_access_suffix_signature)
                .collect::<Vec<_>>();
            let new_suffix = candidate_relation.accesses[hart]
                .iter()
                .filter(|access| s02_access_ordinal(access) >= new_seal.body_end)
                .map(s02_access_suffix_signature)
                .collect::<Vec<_>>();
            if old_suffix != new_suffix {
                return false;
            }
        }
    }
    after.iterations_by_hart[0].len() < before.iterations_by_hart[0].len()
        && after.random_body_instruction_count < before.random_body_instruction_count
        && after.iterations_by_hart.iter().all(|hart| !hart.is_empty())
}

fn s02_access_suffix_signature(
    access: &S02AccessFootprintEvidence,
) -> (String, u64, u64, u8, bool, bool, bool) {
    match access {
        S02AccessFootprintEvidence::Static {
            object_id,
            byte_offset,
            width_bytes,
            write,
            poll,
            invariant,
            ..
        } => (
            object_id.clone(),
            *byte_offset,
            *byte_offset,
            *width_bytes,
            *write,
            *poll,
            *invariant,
        ),
        S02AccessFootprintEvidence::Dynamic {
            object_id,
            ownership_start,
            ownership_end,
            width_bytes,
            write,
            poll,
            invariant,
            ..
        } => (
            object_id.clone(),
            *ownership_start,
            *ownership_end,
            *width_bytes,
            *write,
            *poll,
            *invariant,
        ),
    }
}

fn s02_fragment_identities_match(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
) -> bool {
    let identities = |program: &ComposedFragmentProgram| {
        program.record.fragments.iter().map(|fragment| {
            (
                fragment.instance_id,
                fragment.order_index,
                fragment.kind,
                fragment.variant.clone(),
            )
        }).collect::<Vec<_>>()
    };
    identities(original) == identities(candidate)
}

fn s06_fragment_identities_match(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
) -> bool {
    let identities = |program: &ComposedFragmentProgram| {
        program
            .record
            .fragments
            .iter()
            .map(|fragment| {
                (
                    fragment.instance_id,
                    fragment.order_index,
                    fragment.kind,
                    fragment.variant.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    identities(original) == identities(candidate)
}

fn s06_false_sharing_relations(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
) -> Result<BTreeMap<u64, S06LifecycleEvidence>, FragmentValidationError> {
    let mut relations = BTreeMap::new();
    let word_width = u8::try_from(request.xlen.bits() / 8)
        .map_err(|_| failure("S06 XLEN width does not fit byte-width evidence"))?;
    let shared_end = request
        .layout
        .shared_rw_base
        .checked_add(request.layout.shared_rw_size)
        .ok_or_else(|| failure("S06 shared data range overflows"))?;

    for fragment in &program.record.fragments {
        if fragment.kind != FragmentKind::OrderedShared || fragment.variant != "false-sharing" {
            continue;
        }
        let descriptor: FragmentSpec = serde_json::from_str(&fragment.descriptor_json)
            .map_err(|error| failure(format!("S06 instance {} descriptor is invalid: {error}", fragment.instance_id)))?;
        if descriptor.instance_id != fragment.instance_id
            || descriptor.kind != fragment.kind
            || descriptor.variant != fragment.variant
            || descriptor.body_length != fragment.body_length
            || descriptor.rng_scheme != request.rng_scheme
            || descriptor.body_length == 0
            || fragment.seals.len() != 2
            || fragment.instruction_roles.len() != 2
            || fragment.instruction_manifest.len() != 2
            || !fragment.dynamic_accesses.is_empty()
        {
            return Err(failure(format!(
                "S06 instance {} descriptor/access evidence is not a complete two-hart shape",
                fragment.instance_id
            )));
        }
        if request
            .s06_false_sharing_reduction
            .is_some_and(|override_| {
                override_.owner_instance_id == fragment.instance_id
                    && override_.body_length != fragment.body_length
            })
        {
            return Err(failure("S06 per-instance override differs from its sealed descriptor"));
        }
        let scene_json = fragment.scene_ir_json.as_deref().ok_or_else(|| {
            failure(format!("S06 instance {} has no persisted Scene evidence", fragment.instance_id))
        })?;
        let scene: S06SceneEvidence = serde_json::from_str(scene_json).map_err(|error| {
            failure(format!("S06 instance {} Scene evidence is invalid: {error}", fragment.instance_id))
        })?;
        if scene.scene_ir_schema_version < 22 {
            return Err(failure(format!(
                "S06 instance {} predates schema-22 emitter spans",
                fragment.instance_id
            )));
        }

        let manifests: [Vec<String>; 2] = std::array::from_fn(|hart| {
            fragment.instruction_manifest[hart]
                .iter()
                .filter(|instruction| reducer_source_mnemonic(instruction).is_some())
                .cloned()
                .collect()
        });
        let roles: [Vec<FragmentInstructionRole>; 2] = std::array::from_fn(|hart| {
            fragment.instruction_roles[hart].clone()
        });
        let seals: [riscv_instruction_types::FragmentHartSealRecord; 2] =
            std::array::from_fn(|hart| fragment.seals[hart].clone());
        for hart in 0..2usize {
            let seal = &seals[hart];
            if manifests[hart].len() != seal.end
                || roles[hart].len() != seal.end
                || seal.init_end > seal.body_start
                || seal.body_start > seal.body_end
                || seal.body_end > seal.end
            {
                return Err(failure(format!("S06 instance {} h{hart} has invalid sealed stream bounds", fragment.instance_id)));
            }
        }

        let mut owner_iterations: [Vec<S06PressureIteration>; 2] = [Vec::new(), Vec::new()];
        let mut consumer_spans: [Vec<(usize, usize)>; 2] = [Vec::new(), Vec::new()];
        let mut accesses_by_hart: [Vec<riscv_instruction_types::FragmentAccessRecord>; 2] =
            [Vec::new(), Vec::new()];
        for hart in 0..2usize {
            accesses_by_hart[hart] = fragment
                .accesses
                .iter()
                .filter(|access| access.hart_id == hart as u32)
                .cloned()
                .collect();
            accesses_by_hart[hart].sort_by_key(|access| {
                (access.traceable_ordinal, access.local_order)
            });
        }
        let polls_by_hart: [Vec<riscv_instruction_types::FragmentPollRecord>; 2] =
            std::array::from_fn(|hart| {
                let mut polls = fragment
                    .polls
                    .iter()
                    .filter(|poll| poll.hart_id == hart as u32)
                    .cloned()
                    .collect::<Vec<_>>();
                polls.sort_by_key(|poll| poll.load_ordinal);
                polls
            });
        let scene_sites_by_hart: [Vec<S01DataflowSiteEvidence>; 2] =
            std::array::from_fn(|hart| {
                scene
                    .dataflow_sites
                    .iter()
                    .filter(|site| site.hart_id == hart as u32)
                    .cloned()
                    .collect()
            });

        let owner_words = [
            (request.layout.shared_rw_base, word_width),
            (
                request
                    .layout
                    .shared_rw_base
                    .checked_add(u64::from(word_width).max(8))
                    .ok_or_else(|| failure("S06 second owner word overflows"))?,
                word_width,
            ),
        ];
        for (hart, (word, width)) in owner_words.iter().enumerate() {
            let end = word
                .checked_add(u64::from(*width))
                .ok_or_else(|| failure("S06 owner word range overflows"))?;
            if end > shared_end {
                return Err(failure(format!("S06 h{hart} owner word escapes shared data")));
            }
        }
        let mut final_shared_store_ordinals = [0usize; 2];
        let mut private_carry_addresses = [0u64; 2];
        let mut peer_load_ordinals = [0usize; 2];

        for hart in 0..2usize {
            let seal = &seals[hart];
            let poll_list = &polls_by_hart[hart];
            let [join] = poll_list.as_slice() else {
                return Err(failure(format!("S06 h{hart} does not have exactly one internal JOIN poll")));
            };
            if join.load_ordinal < seal.body_start
                || join.branch_ordinal <= join.load_ordinal
                || join.branch_ordinal >= seal.body_end
                || join.byte_offset < request.layout.control_base
                || join.byte_offset.checked_add(u64::from(join.width_bytes)).is_none_or(|end| {
                    end > request.layout.control_base.saturating_add(request.layout.control_size)
                })
            {
                return Err(failure(format!("S06 h{hart} JOIN poll escapes its fixed BODY/control range")));
            }
            if !accesses_by_hart[hart].iter().any(|access| {
                access.traceable_ordinal == join.load_ordinal
                    && access.poll
                    && !access.write
                    && access.byte_offset == join.byte_offset
                    && access.width_bytes == join.width_bytes
            }) {
                return Err(failure(format!("S06 h{hart} JOIN poll has no matching load effect")));
            }

            let owner_prefix = format!("s06-false-sharing-owner-step-h{hart}-step");
            let mut owner_spans = scene
                .emitter_spans
                .iter()
                .filter(|span| span.hart_id == hart as u32 && span.slot_id.starts_with(&owner_prefix))
                .collect::<Vec<_>>();
            owner_spans.sort_by_key(|span| span.first_ordinal);
            if owner_spans.len() != fragment.body_length {
                return Err(failure(format!("S06 h{hart} owner pressure spans do not match the sealed iteration count")));
            }
            let (private_start, private_size) = request.layout.private_region(hart as u32);
            let private_end = private_start
                .checked_add(private_size)
                .ok_or_else(|| failure("S06 private memory range overflows"))?;
            let second_line_start = private_start
                .checked_add(64)
                .ok_or_else(|| failure("S06 private pressure line overflows"))?;
            let second_line_end = private_start
                .checked_add(128)
                .ok_or_else(|| failure("S06 private pressure line overflows"))?
                .min(private_end);
            let mut previous_span_end = seal.body_start;
            for (step, span) in owner_spans.iter().enumerate() {
                let expected_id = format!("{owner_prefix}{step}");
                if span.slot_id != expected_id
                    || span.first_ordinal < previous_span_end
                    || span.first_ordinal >= span.end_ordinal
                    || span.end_ordinal > join.load_ordinal
                    || span.end_ordinal > seal.body_end
                {
                    return Err(failure(format!("S06 h{hart} owner iteration {step} has an invalid span or crosses JOIN")));
                }
                previous_span_end = span.end_ordinal;
                let step_accesses = accesses_by_hart[hart]
                    .iter()
                    .filter(|access| {
                        span.first_ordinal <= access.traceable_ordinal
                            && access.traceable_ordinal < span.end_ordinal
                    })
                    .collect::<Vec<_>>();
                let expected_accesses = if step % 2 == 1 { 6 } else { 4 };
                if step_accesses.len() != expected_accesses
                    || step_accesses.iter().any(|access| {
                        access.poll
                            || access.width_bytes != word_width
                            || roles[hart].get(access.traceable_ordinal)
                                != Some(&FragmentInstructionRole::RequiredStep)
                    })
                {
                    return Err(failure(format!("S06 h{hart} iteration {step} has an invalid access count, width, poll or role")));
                }
                let own_word = owner_words[hart].0;
                let own_word_peer = owner_words[1 - hart].0;
                let shared_store = step_accesses[0];
                let shared_load = step_accesses[1];
                let far_store = step_accesses[2];
                let far_load = step_accesses[3];
                if !shared_store.write
                    || shared_load.write
                    || shared_store.byte_offset != own_word
                    || shared_load.byte_offset != own_word
                    || !far_store.write
                    || far_load.write
                    || far_store.byte_offset != far_load.byte_offset
                    || far_store.byte_offset < second_line_start
                    || far_store.byte_offset.checked_add(u64::from(word_width)).is_none_or(|end| end > second_line_end)
                    || far_store.byte_offset % u64::from(word_width) != 0
                {
                    return Err(failure(format!("S06 h{hart} iteration {step} changed owner-word or private-carry access order")));
                }
                if step == 0 {
                    private_carry_addresses[hart] = far_store.byte_offset;
                } else if private_carry_addresses[hart] != far_store.byte_offset {
                    return Err(failure(format!("S06 h{hart} changes private carry address between iterations")));
                }
                if step % 2 == 1 {
                    let reset_store = step_accesses[4];
                    let reset_load = step_accesses[5];
                    if !reset_store.write
                        || reset_load.write
                        || reset_store.byte_offset != private_start
                        || reset_load.byte_offset != private_start
                    {
                        return Err(failure(format!("S06 h{hart} iteration {step} changed its private-base carry reset")));
                    }
                }
                let mut access_shapes = Vec::with_capacity(step_accesses.len());
                for access in step_accesses {
                    access_shapes.push(S06AccessShape {
                        relative_ordinal: access.traceable_ordinal - span.first_ordinal,
                        local_order: access.local_order,
                        byte_offset: access.byte_offset,
                        width_bytes: access.width_bytes,
                        write: access.write,
                        poll: access.poll,
                        invariant: access.invariant,
                    });
                }
                let step_roles = roles[hart][span.first_ordinal..span.end_ordinal].to_vec();
                if span.random_body_instruction_count
                    != step_roles
                        .iter()
                        .filter(|role| **role == FragmentInstructionRole::RandomBody)
                        .count()
                    || span.random_body_instruction_count == 0
                {
                    return Err(failure(format!("S06 h{hart} owner iteration {step} has no exact RandomBody accounting")));
                }
                let step_text = manifests[hart][span.first_ordinal..span.end_ordinal].to_vec();
                let owner_shared_site = scene_sites_by_hart[hart]
                    .iter()
                    .find(|site| site.ordinal == shared_store.traceable_ordinal);
                if owner_shared_site.is_none_or(|site| {
                    site.stage_id.as_deref() != Some("s06-false-sharing-owner-dataflow")
                }) {
                    return Err(failure(format!("S06 h{hart} iteration {step} lacks its owner dataflow site")));
                }
                owner_iterations[hart].push(S06PressureIteration {
                    span: (span.first_ordinal, span.end_ordinal),
                    instruction_text: step_text,
                    roles: step_roles,
                    accesses: access_shapes,
                });
                let _ = own_word_peer;
            }
            let body_shared_writes = accesses_by_hart[hart]
                .iter()
                .filter(|access| {
                    access.write
                        && !access.poll
                        && access.traceable_ordinal >= seal.body_start
                        && access.traceable_ordinal < seal.body_end
                        && access.byte_offset < shared_end
                        && access.byte_offset.checked_add(u64::from(access.width_bytes))
                            .is_some_and(|end| end > request.layout.shared_rw_base)
                })
                .collect::<Vec<_>>();
            if body_shared_writes.is_empty()
                || body_shared_writes.iter().any(|access| {
                    access.traceable_ordinal >= join.load_ordinal
                        || access.byte_offset != owner_words[hart].0
                        || access.width_bytes != word_width
                })
            {
                return Err(failure(format!("S06 h{hart} shared writes escape its one pre-JOIN owner word")));
            }
            final_shared_store_ordinals[hart] = body_shared_writes
                .last()
                .expect("nonempty S06 shared owner writes")
                .traceable_ordinal;

            let peer_consumer_prefix = "s06-false-sharing-peer-consumer-step-";
            let mut peer_spans = scene
                .emitter_spans
                .iter()
                .filter(|span| span.hart_id == hart as u32 && span.slot_id.starts_with(peer_consumer_prefix))
                .collect::<Vec<_>>();
            peer_spans.sort_by_key(|span| span.first_ordinal);
            if peer_spans.len() != fragment.body_length {
                return Err(failure(format!("S06 h{hart} lacks a complete post-JOIN ordinary consumer chain")));
            }
            let peer_word = owner_words[1 - hart].0;
            let peer_reads = accesses_by_hart[hart]
                .iter()
                .filter(|access| {
                    !access.write
                        && !access.poll
                        && access.traceable_ordinal > join.branch_ordinal
                        && access.traceable_ordinal < seal.body_end
                        && access.byte_offset == peer_word
                        && access.width_bytes == word_width
                })
                .collect::<Vec<_>>();
            let [peer_read] = peer_reads.as_slice() else {
                return Err(failure(format!("S06 h{hart} must have one complete peer-word load after JOIN")));
            };
            peer_load_ordinals[hart] = peer_read.traceable_ordinal;
            if roles[hart].get(peer_read.traceable_ordinal)
                != Some(&FragmentInstructionRole::RequiredStep)
                || !scene_sites_by_hart[hart].iter().any(|site| {
                    site.ordinal == peer_read.traceable_ordinal
                        && site.stage_id.as_deref() == Some("s06-false-sharing-peer-word-after-join")
                        && site.related_sites.iter().any(|related| {
                            related.hart_id == (1 - hart) as u32
                                && related.ordinal == final_shared_store_ordinals[1 - hart]
                        })
                })
            {
                return Err(failure(format!("S06 h{hart} peer load is not tied to the peer's final owner store")));
            }
            let mut previous_output = peer_read.traceable_ordinal;
            for (step, span) in peer_spans.iter().enumerate() {
                let expected_id = format!("{peer_consumer_prefix}{step}");
                if span.slot_id != expected_id
                    || span.first_ordinal <= previous_output
                    || span.first_ordinal >= span.end_ordinal
                    || span.end_ordinal > seal.body_end
                    || span.random_body_instruction_count != span.end_ordinal - span.first_ordinal
                    || (span.first_ordinal..span.end_ordinal).any(|ordinal| {
                        roles[hart].get(ordinal) != Some(&FragmentInstructionRole::RandomBody)
                            || accesses_by_hart[hart]
                                .iter()
                                .any(|access| access.traceable_ordinal == ordinal)
                    })
                {
                    return Err(failure(format!("S06 h{hart} consumer iteration {step} has an invalid span or effect")));
                }
                let output = span.end_ordinal - 1;
                let consumer_site = scene_sites_by_hart[hart]
                    .iter()
                    .find(|site| site.ordinal == output);
                if consumer_site.is_none_or(|site| {
                    site.stage_id.as_deref() != Some("s06-false-sharing-peer-word-consumer")
                        || !site.roles.iter().any(|role| role == "Consumer")
                        || !site.related_sites.iter().any(|related| {
                            related.hart_id == hart as u32 && related.ordinal == previous_output
                        })
                }) {
                    return Err(failure(format!("S06 h{hart} consumer iteration {step} loses its live peer-load/dataflow input")));
                }
                consumer_spans[hart].push((span.first_ordinal, span.end_ordinal));
                previous_output = output;
            }
        }

        let mut random_body_instruction_count = 0usize;
        for hart in 0..2usize {
            if owner_iterations[hart].len() != fragment.body_length
                || consumer_spans[hart].len() != fragment.body_length
                || owner_words[0].1 != owner_words[1].1
                || owner_words[0].0 == owner_words[1].0
            {
                return Err(failure("S06 paired pressure/consumer iteration counts or owner ranges differ"));
            }
            random_body_instruction_count = random_body_instruction_count
                .checked_add(
                    roles[hart][seals[hart].body_start..seals[hart].body_end]
                        .iter()
                        .filter(|role| **role == FragmentInstructionRole::RandomBody)
                        .count(),
                )
                .ok_or_else(|| failure("S06 RandomBody site count overflows"))?;
        }
        if relations
            .insert(
                fragment.instance_id,
                S06LifecycleEvidence {
                    body_length: fragment.body_length,
                    owner_iterations,
                    consumer_spans,
                    instruction_manifest: manifests,
                    instruction_roles: roles,
                    seals,
                    dataflow_sites: scene_sites_by_hart,
                    accesses: accesses_by_hart,
                    polls: polls_by_hart,
                    owner_words,
                    peer_load_ordinals,
                    random_body_instruction_count,
                },
            )
            .is_some()
        {
            return Err(failure("S06 instance IDs are duplicated in typed relation evidence"));
        }
    }
    Ok(relations)
}

type S06OrdinalMap = BTreeMap<(u32, usize), (u32, usize)>;
type S06DataflowSignature = (u32, usize, String, Vec<String>, Vec<(u32, usize)>, Option<String>);

fn s06_map_ranges(
    map: &mut S06OrdinalMap,
    hart: u32,
    original: (usize, usize),
    candidate: (usize, usize),
) -> bool {
    if original.1 - original.0 != candidate.1 - candidate.0 {
        return false;
    }
    for delta in 0..original.1 - original.0 {
        if map
            .insert((hart, original.0 + delta), (hart, candidate.0 + delta))
            .is_some()
        {
            return false;
        }
    }
    true
}

fn s06_build_ordinal_mapping(
    original: &S06LifecycleEvidence,
    candidate: &S06LifecycleEvidence,
) -> Option<(S06OrdinalMap, BTreeSet<(u32, usize)>)> {
    let mut mapping = S06OrdinalMap::new();
    let mut removed = BTreeSet::new();
    for hart in 0..2usize {
        let old_seal = &original.seals[hart];
        let new_seal = &candidate.seals[hart];
        let retained = candidate.owner_iterations[hart].len();
        if retained == 0
            || retained > original.owner_iterations[hart].len()
            || candidate.consumer_spans[hart].len() != retained
            || original.consumer_spans[hart].len() != original.owner_iterations[hart].len()
            || old_seal.init_end != new_seal.init_end
            || old_seal.body_start != new_seal.body_start
        {
            return None;
        }

        let mut old_slots = BTreeSet::new();
        let mut new_slots = BTreeSet::new();
        for iteration in &original.owner_iterations[hart] {
            for ordinal in iteration.span.0..iteration.span.1 {
                if !old_slots.insert(ordinal) {
                    return None;
                }
            }
        }
        for span in &original.consumer_spans[hart] {
            for ordinal in span.0..span.1 {
                if !old_slots.insert(ordinal) {
                    return None;
                }
            }
        }
        for iteration in &candidate.owner_iterations[hart] {
            for ordinal in iteration.span.0..iteration.span.1 {
                if !new_slots.insert(ordinal) {
                    return None;
                }
            }
        }
        for span in &candidate.consumer_spans[hart] {
            for ordinal in span.0..span.1 {
                if !new_slots.insert(ordinal) {
                    return None;
                }
            }
        }

        for step in 0..retained {
            let old = &original.owner_iterations[hart][step];
            let new = &candidate.owner_iterations[hart][step];
            if old.instruction_text != new.instruction_text
                || old.roles != new.roles
                || old.accesses != new.accesses
                || !s06_map_ranges(&mut mapping, hart as u32, old.span, new.span)
            {
                return None;
            }
            let old_consumer = original.consumer_spans[hart][step];
            let new_consumer = candidate.consumer_spans[hart][step];
            if old_consumer.1 - old_consumer.0 != new_consumer.1 - new_consumer.0
                || original.instruction_manifest[hart]
                    .get(old_consumer.0..old_consumer.1)
                    != candidate.instruction_manifest[hart]
                        .get(new_consumer.0..new_consumer.1)
                || original.instruction_roles[hart]
                    .get(old_consumer.0..old_consumer.1)
                    != candidate.instruction_roles[hart]
                        .get(new_consumer.0..new_consumer.1)
                || !s06_map_ranges(&mut mapping, hart as u32, old_consumer, new_consumer)
            {
                return None;
            }
        }
        for step in retained..original.owner_iterations[hart].len() {
            for ordinal in original.owner_iterations[hart][step].span.0
                ..original.owner_iterations[hart][step].span.1
            {
                removed.insert((hart as u32, ordinal));
            }
            let span = original.consumer_spans[hart][step];
            for ordinal in span.0..span.1 {
                removed.insert((hart as u32, ordinal));
            }
        }

        let old_skeleton = (0..old_seal.end)
            .filter(|ordinal| !old_slots.contains(ordinal))
            .collect::<Vec<_>>();
        let new_skeleton = (0..new_seal.end)
            .filter(|ordinal| !new_slots.contains(ordinal))
            .collect::<Vec<_>>();
        if old_skeleton.len() != new_skeleton.len() {
            return None;
        }
        for (old, new) in old_skeleton.into_iter().zip(new_skeleton) {
            if original.instruction_manifest[hart].get(old)
                != candidate.instruction_manifest[hart].get(new)
                || original.instruction_roles[hart].get(old)
                    != candidate.instruction_roles[hart].get(new)
                || mapping
                    .insert((hart as u32, old), (hart as u32, new))
                    .is_some()
            {
                return None;
            }
        }
        if mapping
            .keys()
            .filter(|(mapped_hart, _)| *mapped_hart == hart as u32)
            .count()
            + removed
                .iter()
                .filter(|(mapped_hart, _)| *mapped_hart == hart as u32)
                .count()
            != old_seal.end
            || mapping
                .values()
                .filter(|(mapped_hart, _)| *mapped_hart == hart as u32)
                .map(|(_, ordinal)| *ordinal)
                .collect::<BTreeSet<_>>()
                != (0..new_seal.end).collect::<BTreeSet<_>>()
        {
            return None;
        }
        let removed_before_body_end = removed
            .iter()
            .filter(|(removed_hart, ordinal)| {
                *removed_hart == hart as u32 && *ordinal < old_seal.body_end
            })
            .count();
        if old_seal.body_end.checked_sub(removed_before_body_end) != Some(new_seal.body_end)
            || old_seal.end.checked_sub(
                removed.iter().filter(|(removed_hart, _)| *removed_hart == hart as u32).count(),
            ) != Some(new_seal.end)
        {
            return None;
        }
    }
    Some((mapping, removed))
}

fn s06_dataflow_signature(
    relation: &S06LifecycleEvidence,
    mapping: &S06OrdinalMap,
    removed: &BTreeSet<(u32, usize)>,
) -> Option<BTreeSet<S06DataflowSignature>> {
    let mut signature = BTreeSet::new();
    for sites in &relation.dataflow_sites {
        for site in sites {
            if removed.contains(&(site.hart_id, site.ordinal)) {
                continue;
            }
            let (_, ordinal) = *mapping.get(&(site.hart_id, site.ordinal))?;
            let mut related = Vec::new();
            for related_site in &site.related_sites {
                if removed.contains(&(related_site.hart_id, related_site.ordinal)) {
                    continue;
                }
                let (hart, related_ordinal) =
                    *mapping.get(&(related_site.hart_id, related_site.ordinal))?;
                related.push((hart, related_ordinal));
            }
            related.sort_unstable();
            related.dedup();
            if !signature.insert((
                site.hart_id,
                ordinal,
                site.mnemonic.clone(),
                site.roles.clone(),
                related,
                site.stage_id.clone(),
            )) {
                return None;
            }
        }
    }
    Some(signature)
}

fn s06_access_signature(
    relation: &S06LifecycleEvidence,
    mapping: &S06OrdinalMap,
    removed: &BTreeSet<(u32, usize)>,
) -> Option<Vec<(u32, usize, u32, String, u64, u8, bool, bool, bool)>> {
    let mut signature = Vec::new();
    for accesses in &relation.accesses {
        for access in accesses {
            if removed.contains(&(access.hart_id, access.traceable_ordinal)) {
                continue;
            }
            let (_, ordinal) = *mapping.get(&(access.hart_id, access.traceable_ordinal))?;
            signature.push((
                access.hart_id,
                ordinal,
                access.local_order,
                access.object_id.clone(),
                access.byte_offset,
                access.width_bytes,
                access.write,
                access.poll,
                access.invariant,
            ));
        }
    }
    signature.sort();
    Some(signature)
}

fn s06_poll_signature(
    relation: &S06LifecycleEvidence,
    mapping: &S06OrdinalMap,
) -> Option<Vec<(u32, usize, usize, u64, u8, u8, u64)>> {
    let mut signature = Vec::new();
    for polls in &relation.polls {
        for poll in polls {
            let (_, load) = *mapping.get(&(poll.hart_id, poll.load_ordinal))?;
            let (_, branch) = *mapping.get(&(poll.hart_id, poll.branch_ordinal))?;
            signature.push((
                poll.hart_id,
                load,
                branch,
                poll.byte_offset,
                poll.width_bytes,
                poll.destination_register,
                poll.published_value,
            ));
        }
    }
    signature.sort();
    Some(signature)
}

fn s06_instance_static_fields_match(
    original: &riscv_instruction_types::FragmentInstanceRecord,
    candidate: &riscv_instruction_types::FragmentInstanceRecord,
    owner_instance_id: u64,
) -> bool {
    let Ok(mut original_descriptor) = serde_json::from_str::<FragmentSpec>(&original.descriptor_json)
    else {
        return false;
    };
    let Ok(candidate_descriptor) = serde_json::from_str::<FragmentSpec>(&candidate.descriptor_json)
    else {
        return false;
    };
    let expected_body_length = candidate_descriptor.body_length;
    original_descriptor.body_length = expected_body_length;
    if original_descriptor != candidate_descriptor
        || (original.instance_id != owner_instance_id
            && original.body_length != candidate.body_length)
    {
        return false;
    }
    original.instance_id == candidate.instance_id
        && original.order_index == candidate.order_index
        && original.kind == candidate.kind
        && original.variant == candidate.variant
        && original.seed == candidate.seed
        && original.random_streams == candidate.random_streams
        && original.private_bases == candidate.private_bases
        && original.shared_rw_base == candidate.shared_rw_base
        && original.shared_rw_size == candidate.shared_rw_size
        && original.shared_access == candidate.shared_access
        && original.interleaving == candidate.interleaving
        && original.internal_join == candidate.internal_join
        && original.control_words == candidate.control_words
        && original.ready_words == candidate.ready_words
        && original.done_words == candidate.done_words
        && original.writable_registers == candidate.writable_registers
        && original.readonly_registers == candidate.readonly_registers
        && original.temp_registers == candidate.temp_registers
        && original.address_registers == candidate.address_registers
        && original.retries == candidate.retries
        && original.system == candidate.system
}

fn s06_false_sharing_relation_contract_preserved(
    original_program: &ComposedFragmentProgram,
    candidate_program: &ComposedFragmentProgram,
    original: &BTreeMap<u64, S06LifecycleEvidence>,
    candidate: &BTreeMap<u64, S06LifecycleEvidence>,
    owner_instance_id: u64,
) -> bool {
    if original_program.record.initial_data != candidate_program.record.initial_data
        || original.keys().ne(candidate.keys())
        || original_program.record.fragments.len() != candidate_program.record.fragments.len()
    {
        return false;
    }
    for old_fragment in &original_program.record.fragments {
        let Some(new_fragment) = candidate_program
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == old_fragment.instance_id)
        else {
            return false;
        };
        if old_fragment.kind != FragmentKind::OrderedShared
            || old_fragment.variant != "false-sharing"
        {
            if old_fragment != new_fragment {
                return false;
            }
        }
    }
    let Some(before_owner) = original.get(&owner_instance_id) else {
        return false;
    };
    let Some(after_owner) = candidate.get(&owner_instance_id) else {
        return false;
    };
    for (instance_id, before) in original {
        let Some(after) = candidate.get(instance_id) else {
            return false;
        };
        let before_iterations = before.owner_iterations[0].len();
        let after_iterations = after.owner_iterations[0].len();
        if before.body_length != before_iterations
            || after.body_length != after_iterations
            || before_iterations == 0
            || after_iterations == 0
            || after_iterations > before_iterations
            || before.owner_iterations[1].len() != before_iterations
            || after.owner_iterations[1].len() != after_iterations
            || before.consumer_spans.iter().any(|spans| spans.len() != before_iterations)
            || after.consumer_spans.iter().any(|spans| spans.len() != after_iterations)
            || before.owner_words != after.owner_words
            || (instance_id == &owner_instance_id && after_iterations >= before_iterations)
        {
            return false;
        }
        let Some(old_fragment) = original_program
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == *instance_id)
        else {
            return false;
        };
        let Some(new_fragment) = candidate_program
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == *instance_id)
        else {
            return false;
        };
        if !s06_instance_static_fields_match(old_fragment, new_fragment, owner_instance_id) {
            return false;
        }
        let Some((mapping, removed)) = s06_build_ordinal_mapping(before, after) else {
            return false;
        };
        if s06_access_signature(before, &mapping, &removed)
            != s06_access_signature(after, &identity_s06_mapping(after), &BTreeSet::new())
            || s06_poll_signature(before, &mapping)
                != s06_poll_signature(after, &identity_s06_mapping(after))
            || s06_dataflow_signature(before, &mapping, &removed)
                != s06_dataflow_signature(after, &identity_s06_mapping(after), &BTreeSet::new())
        {
            return false;
        }
    }
    after_owner.owner_iterations[0].len() < before_owner.owner_iterations[0].len()
        && after_owner.random_body_instruction_count < before_owner.random_body_instruction_count
}

fn identity_s06_mapping(relation: &S06LifecycleEvidence) -> S06OrdinalMap {
    let mut mapping = S06OrdinalMap::new();
    for hart in 0..2usize {
        for ordinal in 0..relation.seals[hart].end {
            mapping.insert((hart as u32, ordinal), (hart as u32, ordinal));
        }
    }
    mapping
}

fn s01_byte_lane_relations(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
) -> Result<BTreeMap<u64, S01LifecycleEvidence>, FragmentValidationError> {
    let mut relations = BTreeMap::new();
    for fragment in &program.record.fragments {
        if fragment.kind != FragmentKind::SharedRead || fragment.variant != "byte-lane-split" {
            continue;
        }
        let descriptor: FragmentSpec = serde_json::from_str(&fragment.descriptor_json).map_err(
            |error| failure(format!("S01 instance {} descriptor is invalid: {error}", fragment.instance_id)),
        )?;
        if descriptor.instance_id != fragment.instance_id
            || descriptor.kind != fragment.kind
            || descriptor.variant != fragment.variant
            || descriptor.body_length != fragment.body_length
            || descriptor.rng_scheme != request.rng_scheme
            || descriptor.body_length == 0
            || fragment.seals.len() != 2
            || fragment.instruction_roles.len() != 2
            || fragment.instruction_manifest.len() != 2
        {
            return Err(failure(format!(
                "S01 instance {} descriptor differs from its selected sealed instance",
                fragment.instance_id
            )));
        }
        let scene_json = fragment.scene_ir_json.as_deref().ok_or_else(|| {
            failure(format!("S01 instance {} has no persisted Scene evidence", fragment.instance_id))
        })?;
        let scene: S01SceneEvidence = serde_json::from_str(scene_json).map_err(|error| {
            failure(format!("S01 instance {} Scene evidence is invalid: {error}", fragment.instance_id))
        })?;
        if scene.scene_ir_schema_version < 22 {
            return Err(failure(format!(
                "S01 instance {} predates schema-22 emitter-span evidence",
                fragment.instance_id
            )));
        }

        let word_bytes = usize::try_from(request.xlen.bits() / 8)
            .map_err(|_| failure("S01 XLEN width overflows host representation"))?;
        if word_bytes < 2 || word_bytes % 2 != 0 {
            return Err(failure("S01 requires an even XLEN byte width of at least two"));
        }
        let lanes_per_hart = word_bytes / 2;
        let shared_base = fragment.shared_rw_base;
        let shared_end = shared_base
            .checked_add(word_bytes as u64)
            .ok_or_else(|| failure("S01 shared byte-lane word range overflows"))?;
        let control_end = request.layout.control_base
            .checked_add(request.layout.control_size)
            .ok_or_else(|| failure("S01 control range overflows"))?;

        let traceable_manifest = fragment.instruction_manifest.iter().map(|instructions| {
            instructions.iter()
                .filter(|instruction| reducer_source_mnemonic(instruction).is_some())
                .collect::<Vec<_>>()
        }).collect::<Vec<_>>();
        let mut sites = BTreeMap::<(u32, usize), &S01DataflowSiteEvidence>::new();
        for site in &scene.dataflow_sites {
            let Some(instruction) = traceable_manifest
                .get(site.hart_id as usize)
                .and_then(|hart| hart.get(site.ordinal)) else {
                return Err(failure(format!(
                    "S01 instance {} dataflow site is outside its instruction manifest",
                    fragment.instance_id
                )));
            };
            if site.hart_id >= 2
                || sites.insert((site.hart_id, site.ordinal), site).is_some()
                || reducer_source_mnemonic(instruction).as_deref()
                    != Some(site.mnemonic.to_ascii_lowercase().as_str())
            {
                return Err(failure(format!(
                    "S01 instance {} has invalid or duplicate dataflow-site evidence",
                    fragment.instance_id
                )));
            }
        }
        for site in sites.values() {
            for related in &site.related_sites {
                let peer = sites.get(&(related.hart_id, related.ordinal)).ok_or_else(|| {
                    failure(format!("S01 instance {} has a dangling dataflow edge", fragment.instance_id))
                })?;
                if !peer.related_sites.iter().any(|reference| {
                    reference.hart_id == site.hart_id && reference.ordinal == site.ordinal
                }) {
                    return Err(failure(format!(
                        "S01 instance {} has a non-reciprocal dataflow edge",
                        fragment.instance_id
                    )));
                }
            }
        }

        let mut random_body_sites = BTreeSet::<(u32, usize)>::new();
        let mut linked_random_sites = BTreeSet::<(u32, usize)>::new();
        let mut lane_iteration_count = None;
        let mut final_lane_stores = Vec::<BTreeMap<u64, usize>>::with_capacity(2);
        let mut wide_loads = Vec::with_capacity(2);
        let mut publish_offsets = Vec::with_capacity(2);
        let mut poll_offsets = Vec::with_capacity(2);

        for hart in 0..2usize {
            let seal = &fragment.seals[hart];
            let roles = &fragment.instruction_roles[hart];
            let manifest = &traceable_manifest[hart];
            if manifest.len() != seal.end
                || roles.len() != seal.end
                || seal.init_end > seal.body_start
                || seal.body_start >= seal.body_end
                || seal.body_end > seal.end
            {
                return Err(failure(format!(
                    "S01 instance {} h{hart} has invalid sealed instruction bounds",
                    fragment.instance_id
                )));
            }
            random_body_sites.extend((seal.body_start..seal.body_end)
                .filter(|ordinal| roles[*ordinal] == FragmentInstructionRole::RandomBody)
                .map(|ordinal| (hart as u32, ordinal)));

            let mut shared_accesses = fragment.accesses.iter().filter(|access| {
                access.hart_id == hart as u32
                    && access.traceable_ordinal >= seal.body_start
                    && access.traceable_ordinal < seal.body_end
                    && access.byte_offset >= shared_base
                    && access.byte_offset.checked_add(u64::from(access.width_bytes))
                        .is_some_and(|end| end <= shared_end)
                    && !access.poll
            }).collect::<Vec<_>>();
            shared_accesses.sort_by_key(|access| (access.traceable_ordinal, access.local_order));
            let wide_reads = shared_accesses.iter().filter(|access| {
                !access.write && usize::from(access.width_bytes) == word_bytes
                    && access.byte_offset == shared_base
            }).collect::<Vec<_>>();
            let [wide_read] = wide_reads.as_slice() else {
                return Err(failure(format!(
                    "S01 instance {} h{hart} lacks exactly one post-JOIN full-word read",
                    fragment.instance_id
                )));
            };
            let wide_ordinal = wide_read.traceable_ordinal;
            if roles.get(wide_ordinal) != Some(&FragmentInstructionRole::RequiredStep)
                || shared_accesses.iter().any(|access| {
                    access.traceable_ordinal != wide_ordinal && access.width_bytes != 1
                })
            {
                return Err(failure(format!(
                    "S01 instance {} h{hart} has a non-byte or malformed wide shared access",
                    fragment.instance_id
                )));
            }
            let lane_accesses = shared_accesses.iter()
                .filter(|access| access.traceable_ordinal != wide_ordinal)
                .copied().collect::<Vec<_>>();
            if lane_accesses.len() % 2 != 0 {
                return Err(failure(format!(
                    "S01 instance {} h{hart} has an incomplete byte store/load pair",
                    fragment.instance_id
                )));
            }
            let iterations = lane_accesses.len() / 2;
            if iterations < lanes_per_hart
                || lane_iteration_count.is_some_and(|count| count != iterations)
            {
                return Err(failure(format!(
                    "S01 instance {} has incomplete or asymmetric byte-lane iterations",
                    fragment.instance_id
                )));
            }
            lane_iteration_count = Some(iterations);
            let mut seen_lanes = BTreeSet::new();
            let mut last_stores = BTreeMap::<u64, usize>::new();
            for (iteration, pair) in lane_accesses.chunks_exact(2).enumerate() {
                let [store, load] = pair else {
                    return Err(failure("S01 byte-lane store/load pair is malformed"));
                };
                let store_ordinal = store.traceable_ordinal;
                let load_ordinal = load.traceable_ordinal;
                if !store.write || load.write || store.width_bytes != 1 || load.width_bytes != 1
                    || store.byte_offset != load.byte_offset || store_ordinal >= load_ordinal
                    || (store.byte_offset - shared_base) % 2 != hart as u64
                    || roles.get(store_ordinal) != Some(&FragmentInstructionRole::RequiredStep)
                    || roles.get(load_ordinal) != Some(&FragmentInstructionRole::RequiredStep)
                {
                    return Err(failure(format!(
                        "S01 instance {} h{hart} byte iteration {iteration} violates lane ownership",
                        fragment.instance_id
                    )));
                }
                seen_lanes.insert(store.byte_offset);
                last_stores.insert(store.byte_offset, store_ordinal);

                let store_site = sites.get(&(hart as u32, store_ordinal)).ok_or_else(|| {
                    failure("S01 byte store has no typed dataflow site")
                })?;
                if !store_site.roles.iter().any(|role| role == "Consumer") {
                    return Err(failure("S01 byte store is not typed as a producer-dependent consumer"));
                }
                let producers = store_site.related_sites.iter().filter(|related| {
                    related.hart_id == hart as u32
                        && roles.get(related.ordinal) == Some(&FragmentInstructionRole::RandomBody)
                        && related.ordinal < store_ordinal
                        && sites.get(&(related.hart_id, related.ordinal))
                            .is_some_and(|site| site.roles.iter().any(|role| role == "Producer"))
                }).map(|related| related.ordinal).collect::<BTreeSet<_>>();
                let producer_ordinals = producers.iter().copied().collect::<Vec<_>>();
                let [producer_ordinal] = producer_ordinals.as_slice() else {
                    return Err(failure(format!(
                        "S01 instance {} h{hart} byte store lacks one exact RandomBody producer",
                        fragment.instance_id
                    )));
                };
                let load_site = sites.get(&(hart as u32, load_ordinal)).ok_or_else(|| {
                    failure("S01 byte load has no typed dataflow site")
                })?;
                if !load_site.roles.iter().any(|role| role == "Producer") {
                    return Err(failure("S01 byte load is not typed as a consumer-chain producer"));
                }
                let consumers = load_site.related_sites.iter().filter(|related| {
                    related.hart_id == hart as u32
                        && roles.get(related.ordinal) == Some(&FragmentInstructionRole::RandomBody)
                        && related.ordinal > load_ordinal
                        && sites.get(&(related.hart_id, related.ordinal))
                            .is_some_and(|site| site.roles.iter().any(|role| role == "Consumer"))
                }).map(|related| related.ordinal).collect::<BTreeSet<_>>();
                let consumer_ordinals = consumers.iter().copied().collect::<Vec<_>>();
                let [consumer_ordinal] = consumer_ordinals.as_slice() else {
                    return Err(failure(format!(
                        "S01 instance {} h{hart} byte load lacks one exact RandomBody consumer",
                        fragment.instance_id
                    )));
                };
                let next_store = lane_accesses.get((iteration + 1) * 2)
                    .map(|access| access.traceable_ordinal).unwrap_or(seal.body_end);
                if *consumer_ordinal >= next_store {
                    return Err(failure(format!(
                        "S01 instance {} h{hart} byte consumer escapes its lane iteration",
                        fragment.instance_id
                    )));
                }
                linked_random_sites.insert((hart as u32, *producer_ordinal));
                linked_random_sites.insert((hart as u32, *consumer_ordinal));
            }
            for lane in (hart..word_bytes).step_by(2) {
                let offset = shared_base + lane as u64;
                if !seen_lanes.contains(&offset) {
                    return Err(failure(format!(
                        "S01 instance {} h{hart} omits owned byte lane {offset:#x}",
                        fragment.instance_id
                    )));
                }
            }

            let spans = scene.emitter_spans.iter().filter(|span| {
                span.slot_id == "byte-lane-wide-read-consumer" && span.hart_id == hart as u32
            }).collect::<Vec<_>>();
            let [span] = spans.as_slice() else {
                return Err(failure(format!(
                    "S01 instance {} h{hart} lacks its unique schema-22 post-JOIN consumer span",
                    fragment.instance_id
                )));
            };
            if span.first_ordinal != wide_ordinal + 1
                || span.first_ordinal >= span.end_ordinal
                || span.end_ordinal > seal.body_end
                || span.end_ordinal - span.first_ordinal > 4
                || span.random_body_instruction_count != span.end_ordinal - span.first_ordinal
                || (span.first_ordinal..span.end_ordinal).any(|ordinal| {
                    roles.get(ordinal) != Some(&FragmentInstructionRole::RandomBody)
                })
            {
                return Err(failure(format!(
                    "S01 instance {} h{hart} post-JOIN consumer span is malformed",
                    fragment.instance_id
                )));
            }
            let wide_site = sites.get(&(hart as u32, wide_ordinal)).ok_or_else(|| {
                failure("S01 joined-word load has no typed dataflow site")
            })?;
            if !wide_site.roles.iter().any(|role| role == "Producer")
                || !wide_site.roles.iter().any(|role| role == "Consumer")
            {
                return Err(failure(format!(
                    "S01 instance {} h{hart} joined-word load lacks both source and consumer roles",
                    fragment.instance_id
                )));
            }
            let mut reached = BTreeSet::from([(hart as u32, wide_ordinal)]);
            let mut pending = vec![(hart as u32, wide_ordinal)];
            while let Some(current) = pending.pop() {
                if let Some(site) = sites.get(&current) {
                    for related in &site.related_sites {
                        let reference = (related.hart_id, related.ordinal);
                        if reference.0 == hart as u32
                            && span.first_ordinal <= reference.1 && reference.1 < span.end_ordinal
                            && reached.insert(reference)
                        {
                            pending.push(reference);
                        }
                    }
                }
            }
            for ordinal in span.first_ordinal..span.end_ordinal {
                if !reached.contains(&(hart as u32, ordinal)) {
                    return Err(failure(format!(
                        "S01 instance {} h{hart} joined consumer is disconnected from the wide read",
                        fragment.instance_id
                    )));
                }
                linked_random_sites.insert((hart as u32, ordinal));
            }

            let last_lane_access = lane_accesses.iter()
                .map(|access| access.traceable_ordinal).max()
                .ok_or_else(|| failure("S01 has no byte-lane access before JOIN"))?;
            let control_accesses = fragment.accesses.iter().filter(|access| {
                access.hart_id == hart as u32
                    && access.traceable_ordinal >= last_lane_access
                    && access.traceable_ordinal < wide_ordinal
                    && access.byte_offset >= request.layout.control_base
                    && access.byte_offset.checked_add(u64::from(access.width_bytes))
                        .is_some_and(|end| end <= control_end)
            }).collect::<Vec<_>>();
            let publishers = control_accesses.iter()
                .filter(|access| access.write && !access.poll).collect::<Vec<_>>();
            let waits = control_accesses.iter()
                .filter(|access| !access.write && access.poll).collect::<Vec<_>>();
            let ([publisher], [wait]) = (publishers.as_slice(), waits.as_slice()) else {
                return Err(failure(format!(
                    "S01 instance {} h{hart} lacks one JOIN publication/poll pair",
                    fragment.instance_id
                )));
            };
            let poll_record = fragment.polls.iter().find(|poll| {
                poll.hart_id == hart as u32
                    && poll.load_ordinal == wait.traceable_ordinal
                    && poll.byte_offset == wait.byte_offset
                    && poll.width_bytes == wait.width_bytes
            }).ok_or_else(|| failure("S01 JOIN poll has no matching sealed poll record"))?;
            if publisher.traceable_ordinal <= last_lane_access
                || wait.traceable_ordinal <= publisher.traceable_ordinal
                || wait.traceable_ordinal >= wide_ordinal
                || publisher.byte_offset == wait.byte_offset
                || roles.get(poll_record.load_ordinal) != Some(&FragmentInstructionRole::Poll)
            {
                return Err(failure(format!(
                    "S01 instance {} h{hart} violates publish/poll/wide-read order",
                    fragment.instance_id
                )));
            }
            publish_offsets.push(publisher.byte_offset);
            poll_offsets.push(wait.byte_offset);
            wide_loads.push(wide_ordinal);
            final_lane_stores.push(last_stores);
        }

        for hart in 0..2usize {
            if poll_offsets[hart] != publish_offsets[1 - hart] {
                return Err(failure(format!(
                    "S01 instance {} h{hart} JOIN poll does not read the peer publication",
                    fragment.instance_id
                )));
            }
            for (offset, store_ordinal) in &final_lane_stores[1 - hart] {
                if !s01_has_reciprocal_link(
                    &sites,
                    ((1 - hart) as u32, *store_ordinal),
                    (hart as u32, wide_loads[hart]),
                ) {
                    return Err(failure(format!(
                        "S01 instance {} h{hart} joined read lacks peer lane source {offset:#x}",
                        fragment.instance_id
                    )));
                }
            }
        }
        if linked_random_sites != random_body_sites {
            return Err(failure(format!(
                "S01 instance {} has RandomBody work outside its checked lane/JOIN chains",
                fragment.instance_id
            )));
        }
        let evidence = S01LifecycleEvidence {
            lane_iteration_count: lane_iteration_count
                .ok_or_else(|| failure("S01 has no reconstructed lane iterations"))?,
            lanes_per_hart,
            random_body_site_count: linked_random_sites.len(),
        };
        if relations.insert(fragment.instance_id, evidence).is_some() {
            return Err(failure(format!("S01 relation repeats instance id {}", fragment.instance_id)));
        }
    }
    if relations.is_empty() {
        return Err(failure("request has no active S01 schema-22 lane/JOIN relation"));
    }
    Ok(relations)
}

fn s01_has_reciprocal_link(
    sites: &BTreeMap<(u32, usize), &S01DataflowSiteEvidence>,
    left: (u32, usize),
    right: (u32, usize),
) -> bool {
    sites.get(&left).is_some_and(|site| {
        site.related_sites.iter().any(|related| (related.hart_id, related.ordinal) == right)
    }) && sites.get(&right).is_some_and(|site| {
        site.related_sites.iter().any(|related| (related.hart_id, related.ordinal) == left)
    })
}

fn s01_byte_lane_relation_contract_preserved(
    original: &BTreeMap<u64, S01LifecycleEvidence>,
    candidate: &BTreeMap<u64, S01LifecycleEvidence>,
    owner_instance_id: u64,
) -> bool {
    if original.keys().ne(candidate.keys()) {
        return false;
    }
    let (Some(before), Some(after)) = (original.get(&owner_instance_id), candidate.get(&owner_instance_id)) else {
        return false;
    };
    after.lanes_per_hart == before.lanes_per_hart
        && after.lane_iteration_count < before.lane_iteration_count
        && after.random_body_site_count < before.random_body_site_count
        && candidate.values().all(|relation| {
            relation.lane_iteration_count >= relation.lanes_per_hart
                && relation.random_body_site_count > 0
        })
}

fn s01_fragment_identities_match(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
) -> bool {
    let identities = |program: &ComposedFragmentProgram| {
        program.record.fragments.iter().map(|fragment| {
            (
                fragment.instance_id,
                fragment.order_index,
                fragment.kind,
                fragment.variant.clone(),
            )
        }).collect::<Vec<_>>()
    };
    identities(original) == identities(candidate)
}

/// Independently recheck a recomposed S01 candidate. Only the persisted BODY
/// range may change; identities, request settings and schema-22 relation
/// evidence must remain intact.
pub fn s01_byte_lane_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest =
        serde_json::from_str(&original.record.generator_request).map_err(|error| {
            failure(format!("persisted original fragment request is invalid: {error}"))
        })?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    ).map_err(|error| failure(format!("persisted candidate fragment request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let mut expected = original_request.clone();
    expected.body_length_range = candidate_request.body_length_range;
    if expected != candidate_request
        || candidate_request.rng_scheme != original_request.rng_scheme
        || !candidate_request.rng_scheme.uses_isolated_v13_behavior()
        || candidate_request.randomization != FragmentRandomization::On
        || candidate_request.body_length_range.max >= original_request.body_length_range.max
        || original.harts.len() != 2
        || candidate.harts.len() != 2
        || !s01_fragment_identities_match(original, candidate)
    {
        return Ok(false);
    }
    let original_relations = s01_byte_lane_relations(original, &original_request)?;
    let candidate_relations = s01_byte_lane_relations(candidate, &candidate_request)?;
    Ok(s01_byte_lane_relation_contract_preserved(
        &original_relations,
        &candidate_relations,
        owner_instance_id,
    ))
}

/// Recompose smaller request BODY budgets while retaining S03's guard image
/// and exact producer/store/readback/consumer prefixes. The failure owner must
/// strictly lose forwarding iterations and RandomBody sites, and every
/// retained randomized instruction remains an exact per-hart prefix.
pub fn reduce_s03_forwarding_guard_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS03ForwardingGuardReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2
        || request.randomization != FragmentRandomization::On
        || !request.rng_scheme.uses_isolated_v6_behavior()
        || request.body_length_range.max == 0
    {
        return Err(FragmentReductionError::Validation(failure(
            "S03 reducer requires two harts and active V6+ positive-budget randomization",
        )));
    }
    let original_relations = s03_forwarding_guard_relations(program, &request)
        .map_err(FragmentReductionError::Validation)?;
    let Some(owner_relation) = original_relations.get(&owner_instance_id) else {
        return Err(FragmentReductionError::Validation(failure(
            "S03 owner lacks active schema-15 forwarding-guard evidence",
        )));
    };
    if owner_relation.iteration_count <= 1
        || owner_relation.random_body_instructions.iter().any(Vec::is_empty)
    {
        return Err(FragmentReductionError::Validation(failure(
            "S03 owner has no reducible exact-prefix forwarding work",
        )));
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let original_range = request.body_length_range;
    let effective_original_budget = original_range.max;
    if max_candidate_attempts == 0 || effective_original_budget <= 1 {
        let site_count = owner_relation.random_body_instructions.iter().map(Vec::len).sum::<usize>();
        return Ok(FragmentS03ForwardingGuardReductionResult {
            program: program.clone(),
            owner_instance_id,
            body_length_range: original_range,
            reduced_budget: effective_original_budget,
            original_linked_site_count: site_count,
            reduced_linked_site_count: site_count,
            original_iteration_count: owner_relation.iteration_count,
            reduced_iteration_count: owner_relation.iteration_count,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }

    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for budget in 1..original_range.max {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.body_length_range =
            InclusiveRange::new(original_range.min.min(budget), budget);
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let candidate_request_record: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(candidate_request) => candidate_request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if candidate_request_record != candidate_request
            || !s03_fragment_identities_match(program, &candidate)
        {
            relation_rejections += 1;
            continue;
        }
        let candidate_relations = match s03_forwarding_guard_relations(&candidate, &candidate_request) {
            Ok(relations) => relations,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if !s03_forwarding_guard_contract_preserved(
            &original_relations,
            &candidate_relations,
            owner_instance_id,
        ) {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        let reduced_owner = candidate_relations
            .get(&owner_instance_id)
            .expect("the S03 relation contract checked the failure owner");
        return Ok(FragmentS03ForwardingGuardReductionResult {
            program: candidate,
            owner_instance_id,
            body_length_range: candidate_request_record.body_length_range,
            reduced_budget: budget,
            original_linked_site_count: owner_relation.random_body_instructions.iter().map(Vec::len).sum::<usize>(),
            reduced_linked_site_count: reduced_owner.random_body_instructions.iter().map(Vec::len).sum::<usize>(),
            original_iteration_count: owner_relation.iteration_count,
            reduced_iteration_count: reduced_owner.iteration_count,
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }

    let site_count = owner_relation.random_body_instructions.iter().map(Vec::len).sum::<usize>();
    Ok(FragmentS03ForwardingGuardReductionResult {
        program: program.clone(),
        owner_instance_id,
        body_length_range: original_range,
        reduced_budget: effective_original_budget,
        original_linked_site_count: site_count,
        reduced_linked_site_count: site_count,
        original_iteration_count: owner_relation.iteration_count,
        reduced_iteration_count: owner_relation.iteration_count,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

fn s03_forwarding_guard_relations(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
) -> Result<BTreeMap<u64, S03LifecycleEvidence>, FragmentValidationError> {
    let mut relations = BTreeMap::new();
    for fragment in &program.record.fragments {
        if fragment.kind != FragmentKind::PrivateMem || fragment.variant != "forwarding-guard" {
            continue;
        }
        if fragment.body_length == 0 {
            continue;
        }
        let descriptor: FragmentSpec = serde_json::from_str(&fragment.descriptor_json).map_err(
            |error| failure(format!("S03 instance {} descriptor is invalid: {error}", fragment.instance_id)),
        )?;
        if descriptor.instance_id != fragment.instance_id
            || descriptor.kind != fragment.kind
            || descriptor.variant != fragment.variant
            || descriptor.body_length != fragment.body_length
            || descriptor.rng_scheme != request.rng_scheme
            || !descriptor.rng_scheme.uses_isolated_v6_behavior()
            || fragment.seals.len() != 2
            || fragment.instruction_roles.len() != 2
            || fragment.instruction_manifest.len() != 2
        {
            return Err(failure(format!(
                "S03 instance {} descriptor differs from its sealed V6 forwarding-guard shape",
                fragment.instance_id
            )));
        }
        let scene_json = fragment.scene_ir_json.as_deref().ok_or_else(|| {
            failure(format!("S03 instance {} has no persisted Scene evidence", fragment.instance_id))
        })?;
        let scene: S03SceneEvidence = serde_json::from_str(scene_json).map_err(|error| {
            failure(format!("S03 instance {} Scene evidence is invalid: {error}", fragment.instance_id))
        })?;
        if scene.scene_ir_schema_version < 15 {
            return Err(failure(format!(
                "S03 instance {} predates schema-15 write-area readback evidence",
                fragment.instance_id
            )));
        }
        let private_plans = scene.executable_slot_plans.iter().filter(|plan| {
            plan.get("slot_kind").and_then(serde_json::Value::as_str) == Some("PrivateMemory")
        }).collect::<Vec<_>>();
        let [private_plan] = private_plans.as_slice() else {
            return Err(failure(format!(
                "S03 instance {} has no unique typed private-memory slot plan",
                fragment.instance_id
            )));
        };
        let contract = private_plan.get("contract").ok_or_else(|| {
            failure("S03 private-memory slot plan has no contract payload")
        })?;
        if contract.get("id").and_then(serde_json::Value::as_str)
            != Some("scene.private-memory.scalar-and-amo")
            || contract.get("operation_budget").and_then(serde_json::Value::as_u64)
                != Some(fragment.body_length as u64)
        {
            return Err(failure(format!(
                "S03 instance {} private-memory plan does not bind its body budget",
                fragment.instance_id
            )));
        }
        let iteration_value = contract.get("forwarding_guard_iterations").ok_or_else(|| {
            failure(format!("S03 instance {} lacks typed forwarding iterations", fragment.instance_id))
        })?;
        let iterations: Vec<S03IterationEvidence> = serde_json::from_value(iteration_value.clone())
            .map_err(|error| failure(format!("S03 iteration evidence is invalid: {error}")))?;
        if iterations.len() != fragment.body_length.saturating_mul(2) {
            return Err(failure(format!(
                "S03 instance {} does not have one typed forwarding relation per hart iteration",
                fragment.instance_id
            )));
        }

        let mut random_body_instructions = Vec::with_capacity(2);
        let mut init_instructions = Vec::with_capacity(2);
        let mut iterations_by_hart = vec![Vec::new(), Vec::new()];
        for hart in 0..2usize {
            let seal = &fragment.seals[hart];
            let roles = &fragment.instruction_roles[hart];
            let traceable = fragment.instruction_manifest[hart].iter()
                .filter(|instruction| reducer_source_mnemonic(instruction).is_some())
                .cloned().collect::<Vec<_>>();
            if traceable.len() != seal.end
                || roles.len() != seal.end
                || seal.init_end > seal.body_start
                || seal.body_start >= seal.body_end
                || seal.body_end > seal.end
            {
                return Err(failure(format!(
                    "S03 instance {} h{hart} has invalid sealed instruction bounds",
                    fragment.instance_id
                )));
            }
            init_instructions.push(traceable[..seal.init_end].to_vec());
            random_body_instructions.push((seal.body_start..seal.body_end)
                .filter(|ordinal| roles[*ordinal] == FragmentInstructionRole::RandomBody)
                .map(|ordinal| traceable[ordinal].clone())
                .collect::<Vec<_>>());
        }

        for relation in iterations {
            let hart = relation.hart_id as usize;
            let Some(seal) = fragment.seals.get(hart) else {
                return Err(failure(format!("S03 instance {} has an invalid iteration hart", fragment.instance_id)));
            };
            let roles = &fragment.instruction_roles[hart];
            let is_random = |ordinal: usize| {
                ordinal >= seal.body_start && ordinal < seal.body_end
                    && roles.get(ordinal) == Some(&FragmentInstructionRole::RandomBody)
            };
            let is_required = |ordinal: usize| {
                ordinal >= seal.body_start && ordinal < seal.body_end
                    && roles.get(ordinal) == Some(&FragmentInstructionRole::RequiredStep)
            };
            let (Some(writeback_load), Some(writeback_source), Some(source_bytes),
                 Some(writeback_destination), Some(writeback_consumer),
                 Some(writeback_mnemonic), Some(accumulator_writer)) = (
                relation.writeback_load_ordinal,
                relation.writeback_load_source_store_version_id.as_deref(),
                relation.writeback_load_source_byte_count,
                relation.writeback_load_destination_register,
                relation.writeback_load_consumer_ordinal,
                relation.writeback_load_consumer_mnemonic.as_deref(),
                relation.writeback_load_accumulator_writer_ordinal,
            ) else {
                return Err(failure(format!(
                    "S03 instance {} iteration lacks its write-area store/readback/consumer chain",
                    fragment.instance_id
                )));
            };
            let ordinals_are_valid = relation.write_store_data_register != 0
                && relation.guard_load_destination_register != 0
                && writeback_destination != 0
                && !relation.write_store_version_id.is_empty()
                && source_bytes > 0;
            let chain_is_ordered = relation.write_store_data_producer_ordinal
                    < relation.write_store_ordinal
                && relation.write_store_ordinal < writeback_load
                && writeback_load < writeback_consumer
                && writeback_consumer < relation.guard_load_ordinal
                && relation.guard_load_ordinal < relation.guard_load_consumer_ordinal
                && relation.write_store_ordinal < seal.body_end
                && relation.guard_load_consumer_ordinal < seal.body_end;
            if !ordinals_are_valid
                || !chain_is_ordered
                || !is_random(relation.write_store_data_producer_ordinal)
                || !is_required(relation.write_store_ordinal)
                || !is_required(writeback_load)
                || !is_random(writeback_consumer)
                || !is_random(accumulator_writer)
                || !is_required(relation.guard_load_ordinal)
                || !is_random(relation.guard_load_consumer_ordinal)
                || writeback_source != relation.write_store_version_id
                || relation.consumer_requires_both_inputs
                    != relation.accumulator_input_writer_ordinal.is_some()
                || relation.accumulator_input_writer_ordinal.is_some_and(|ordinal| !is_random(ordinal))
                || writeback_mnemonic.is_empty()
                || relation.guard_load_consumer_mnemonic.is_empty()
            {
                return Err(failure(format!(
                    "S03 instance {} has malformed typed iteration dependencies",
                    fragment.instance_id
                )));
            }
            iterations_by_hart[hart].push(relation);
        }
        for (hart, hart_iterations) in iterations_by_hart.iter_mut().enumerate() {
            hart_iterations.sort_by_key(|iteration| iteration.iteration);
            if hart_iterations.len() != fragment.body_length
                || hart_iterations.iter().enumerate().any(|(index, iteration)| {
                    iteration.hart_id != hart as u32 || iteration.iteration != index
                })
            {
                return Err(failure(format!(
                    "S03 instance {} h{hart} iteration records are incomplete or reordered",
                    fragment.instance_id
                )));
            }
        }

        // Check that no BODY writer on either hart aliases any byte read by a
        // fixed guard load. INIT writes are intentionally outside this window.
        for hart in 0..2usize {
            for iteration in &iterations_by_hart[hart] {
                let guard_start = iteration.guard_load_byte_offset;
                let guard_end = guard_start
                    .checked_add(u64::from(iteration.guard_load_width_bytes))
                    .ok_or_else(|| failure("S03 guard byte range overflows"))?;
                for access in &fragment.accesses {
                    let writer_hart = access.hart_id as usize;
                    let Some(writer_seal) = fragment.seals.get(writer_hart) else {
                        return Err(failure("S03 access refers to an invalid hart"));
                    };
                    let access_end = access.byte_offset
                        .checked_add(u64::from(access.width_bytes))
                        .ok_or_else(|| failure("S03 access range overflows"))?;
                    if access.write
                        && access.traceable_ordinal >= writer_seal.body_start
                        && access.traceable_ordinal < writer_seal.body_end
                        && access.byte_offset < guard_end
                        && guard_start < access_end
                    {
                        return Err(failure(format!(
                            "S03 instance {} BODY store aliases protected guard bytes",
                            fragment.instance_id
                        )));
                    }
                }
            }
        }

        let evidence = S03LifecycleEvidence {
            iteration_count: fragment.body_length,
            random_body_instructions,
            init_instructions,
            iterations_by_hart,
        };
        if relations.insert(fragment.instance_id, evidence).is_some() {
            return Err(failure(format!("S03 relation repeats instance id {}", fragment.instance_id)));
        }
    }
    if relations.is_empty() {
        return Err(failure("request has no active S03 forwarding-guard relation"));
    }
    Ok(relations)
}

fn s03_forwarding_guard_contract_preserved(
    original: &BTreeMap<u64, S03LifecycleEvidence>,
    candidate: &BTreeMap<u64, S03LifecycleEvidence>,
    owner_instance_id: u64,
) -> bool {
    if original.keys().ne(candidate.keys())
        || original.iter().any(|(id, evidence)| {
            candidate.get(id).is_none_or(|reduced| {
                evidence.init_instructions != reduced.init_instructions
            })
        })
    {
        return false;
    }
    let (Some(before), Some(after)) = (original.get(&owner_instance_id), candidate.get(&owner_instance_id)) else {
        return false;
    };
    if after.iteration_count >= before.iteration_count
        || after.iterations_by_hart.iter().enumerate().any(|(hart, reduced)| {
            let original = &before.iterations_by_hart[hart];
            reduced.len() >= original.len() || original.get(..reduced.len()) != Some(reduced.as_slice())
        })
    {
        return false;
    }
    after.random_body_instructions.iter().enumerate().all(|(hart, reduced)| {
        let original = &before.random_body_instructions[hart];
        reduced.len() < original.len() && original.starts_with(reduced)
    })
}

fn s03_fragment_identities_match(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
) -> bool {
    let identities = |program: &ComposedFragmentProgram| {
        program.record.fragments.iter().map(|fragment| {
            (fragment.instance_id, fragment.order_index, fragment.kind, fragment.variant.clone())
        }).collect::<Vec<_>>()
    };
    identities(original) == identities(candidate)
}

/// Independently check a freshly recomposed S03 candidate. Only the request
/// BODY range may differ, the owner must strictly shrink, retained INIT and
/// RandomBody instruction streams must be exact prefixes, and every typed
/// guard/writeback relation must replay from schema-15+ evidence.
pub fn s03_forwarding_guard_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest =
        serde_json::from_str(&original.record.generator_request).map_err(|error| {
            failure(format!("persisted original fragment request is invalid: {error}"))
        })?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    ).map_err(|error| failure(format!("persisted candidate fragment request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let mut expected = original_request.clone();
    expected.body_length_range = candidate_request.body_length_range;
    if expected != candidate_request
        || !candidate_request.rng_scheme.uses_isolated_v6_behavior()
        || candidate_request.randomization != FragmentRandomization::On
        || candidate_request.body_length_range.max >= original_request.body_length_range.max
        || original.harts.len() != 2
        || candidate.harts.len() != 2
        || !s03_fragment_identities_match(original, candidate)
    {
        return Ok(false);
    }
    let original_relations = s03_forwarding_guard_relations(original, &original_request)?;
    let candidate_relations = s03_forwarding_guard_relations(candidate, &candidate_request)?;
    Ok(s03_forwarding_guard_contract_preserved(
        &original_relations,
        &candidate_relations,
        owner_instance_id,
    ))
}

/// Recompose one S20 owner with a shorter positive BODY budget. The request
/// range and every non-owner fragment remain unchanged; only complete tail
/// update/readback iterations in the designated CMO-preservation instance may
/// be removed.
pub fn reduce_s20_cmo_relation_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    owner_instance_id: u64,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentS20CmoRelationReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2 {
        return Err(FragmentReductionError::Validation(failure(
            "S20 CMO reduction requires two sealed hart streams",
        )));
    }
    if !request.rng_scheme.uses_isolated_v8_behavior()
        || request.randomization != FragmentRandomization::On
        || request.body_length_range.max == 0
    {
        return Err(FragmentReductionError::Validation(failure(
            "S20 CMO reduction requires active V8+ request randomization",
        )));
    }
    if request.s20_cmo_relation_reduction.is_some()
        || request.s06_false_sharing_reduction.is_some()
        || request.owner_random_body_reduction.is_some()
        || request.shared_table_read_reduction.is_some()
        || request.b1_address_late_reduction.is_some()
        || request.b1_private_memory_mix_reduction.is_some()
        || request.s07_known_image_reduction.is_some()
        || request.s02_store_merge_reduction.is_some()
        || request.s05_access_reduction.is_some()
        || request.s04_static_alias_reduction.is_some()
        || request.s21_fp_rounding_reduction.is_some()
        || request.b3_runtime_init_invariant_reduction.is_some()
        || request.s22_vector_frozen_consumer_reduction.is_some()
        || request.s15_lrsc_retry_reduction.is_some()
    {
        return Err(FragmentReductionError::Validation(failure(
            "S20 CMO reduction requires an unreduced request",
        )));
    }
    let original_relations = s20_cmo_relations(program, &request)
        .map_err(FragmentReductionError::Validation)?;
    let Some(owner_relation) = original_relations.get(&owner_instance_id) else {
        return Err(FragmentReductionError::Validation(failure(
            "S20 reduction owner has no schema-27 typed CMO preservation relation",
        )));
    };
    let Some(owner_fragment) = program
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id)
    else {
        return Err(FragmentReductionError::Validation(failure(
            "S20 CMO reduction owner has no sealed fragment record",
        )));
    };
    let original_owner_body_length = owner_fragment.body_length;
    if owner_fragment.kind != FragmentKind::OrderedShared
        || owner_fragment.variant != "cmo-preserve"
        || original_owner_body_length <= 1
        || original_owner_body_length as u64 > request.body_length_range.max
    {
        return Err(FragmentReductionError::Validation(failure(
            "S20 CMO reduction requires an owner with at least two randomized update iterations",
        )));
    }
    if owner_relation.relation.updates.is_empty() {
        return Err(FragmentReductionError::Validation(failure(
            "S20 reduction owner has no active randomized block update chain",
        )));
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let original_range = request.body_length_range;
    if max_candidate_attempts == 0 {
        return Ok(FragmentS20CmoRelationReductionResult {
            program: program.clone(),
            owner_instance_id,
            body_length_range: original_range,
            reduced_budget: original_owner_body_length as u64,
            original_owner_body_length,
            reduced_owner_body_length: original_owner_body_length,
            original_linked_site_count: s20_linked_site_count(&owner_relation.relation),
            reduced_linked_site_count: s20_linked_site_count(&owner_relation.relation),
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }

    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    for body_length in 1..original_owner_body_length {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.s20_cmo_relation_reduction =
            Some(S20CmoRelationReductionOverride {
                owner_instance_id,
                original_body_length: original_owner_body_length,
                body_length,
            });
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let candidate_request_record: FragmentProgramRequest =
            match serde_json::from_str(&candidate.record.generator_request) {
                Ok(candidate_request) => candidate_request,
                Err(_) => {
                    relation_rejections += 1;
                    continue;
                }
            };
        if candidate_request_record != candidate_request {
            relation_rejections += 1;
            continue;
        }
        let candidate_relations = match s20_cmo_relations(&candidate, &candidate_request) {
            Ok(relations) => relations,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if !s20_cmo_relation_contract_preserved(
            &original_relations,
            &candidate_relations,
            owner_instance_id,
        ) || !s20_fragment_records_preserved(program, &candidate, owner_instance_id)
        {
            relation_rejections += 1;
            continue;
        }
        if !failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            continue;
        }
        let reduced_owner = candidate_relations
            .get(&owner_instance_id)
            .expect("the S20 relation contract checked the failure owner");
        return Ok(FragmentS20CmoRelationReductionResult {
            program: candidate,
            owner_instance_id,
            body_length_range: candidate_request_record.body_length_range,
            reduced_budget: body_length as u64,
            original_owner_body_length,
            reduced_owner_body_length: body_length,
            original_linked_site_count: s20_linked_site_count(&owner_relation.relation),
            reduced_linked_site_count: s20_linked_site_count(&reduced_owner.relation),
            candidate_attempts,
            composition_rejections,
            relation_rejections,
        });
    }

    Ok(FragmentS20CmoRelationReductionResult {
        program: program.clone(),
        owner_instance_id,
        body_length_range: original_range,
        reduced_budget: original_owner_body_length as u64,
        original_owner_body_length,
        reduced_owner_body_length: original_owner_body_length,
        original_linked_site_count: s20_linked_site_count(&owner_relation.relation),
        reduced_linked_site_count: s20_linked_site_count(&owner_relation.relation),
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S20InstructionRefEvidence {
    hart_id: u32,
    ordinal: usize,
}

#[derive(Clone, Debug, Deserialize)]
struct S20SceneEvidence {
    scene_ir_schema_version: u32,
    s20_cmo_preserve_relation: Option<S20CmoRelationEvidence>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S20InitializedByteEvidence {
    byte_offset: u64,
    value: u8,
    initializer: S20InstructionRefEvidence,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S20PreservedByteEvidence {
    byte_offset: u64,
    value: Option<u8>,
    final_writer: S20InstructionRefEvidence,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S20ReadbackEvidence {
    instruction: S20InstructionRefEvidence,
    byte_offset: u64,
    width_bytes: u8,
    destination_register: u8,
    expected_value: Option<u64>,
    consumer: S20InstructionRefEvidence,
    consumer_mnemonic: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S20UpdateEvidence {
    producer: S20InstructionRefEvidence,
    store: S20InstructionRefEvidence,
    byte_offset: u64,
    width_bytes: u8,
    payload_register: u8,
    payload_value: Option<u64>,
    readback: S20ReadbackEvidence,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S20OperationEvidence {
    instruction: S20InstructionRefEvidence,
    mnemonic: String,
    target_address: u64,
    block_base: u64,
    block_size_bytes: u64,
    preceding_full_fence: S20InstructionRefEvidence,
    following_full_fence: S20InstructionRefEvidence,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S20HandoffEvidence {
    publication: S20InstructionRefEvidence,
    release_fence: S20InstructionRefEvidence,
    peer_wait: S20InstructionRefEvidence,
    acquire_fence: S20InstructionRefEvidence,
    control_offset: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
enum S20PressureAccessEvidence {
    Read,
    Write,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S20PressureEvidence {
    site: S20InstructionRefEvidence,
    byte_offset: u64,
    width_bytes: u8,
    access: S20PressureAccessEvidence,
    dynamic_envelope: Option<(u64, u64)>,
}

#[derive(Clone, Debug, Deserialize)]
struct S20CmoRelationEvidence {
    slot_id: String,
    block_base: u64,
    block_size_bytes: u64,
    block_alignment_bytes: u64,
    initialized_image: Vec<S20InitializedByteEvidence>,
    preserved_image: Vec<S20PreservedByteEvidence>,
    updates: Vec<S20UpdateEvidence>,
    operation: S20OperationEvidence,
    handoff: S20HandoffEvidence,
    peer_readbacks: Vec<S20ReadbackEvidence>,
    private_pressure_accesses: Vec<S20PressureEvidence>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum S20TraceSegment {
    Fixed(String),
    RandomBody {
        first_ordinal: usize,
        instructions: Vec<String>,
    },
}

#[derive(Clone, Debug)]
struct S20LifecycleEvidence {
    relation: S20CmoRelationEvidence,
    trace_segments_by_hart: Vec<Vec<S20TraceSegment>>,
    traceable_by_hart: Vec<Vec<String>>,
    random_body_site_count: usize,
}

fn s20_cmo_relations(
    program: &ComposedFragmentProgram,
    request: &FragmentProgramRequest,
) -> Result<BTreeMap<u64, S20LifecycleEvidence>, FragmentValidationError> {
    let mut relations = BTreeMap::new();
    for fragment in &program.record.fragments {
        if fragment.kind != FragmentKind::OrderedShared || fragment.variant != "cmo-preserve" {
            continue;
        }
        let descriptor: FragmentSpec = serde_json::from_str(&fragment.descriptor_json).map_err(
            |error| {
                failure(format!(
                    "S20 instance {} descriptor is invalid: {error}",
                    fragment.instance_id
                ))
            },
        )?;
        if descriptor.instance_id != fragment.instance_id
            || descriptor.kind != fragment.kind
            || descriptor.variant != fragment.variant
            || descriptor.body_length != fragment.body_length
            || descriptor.rng_scheme != request.rng_scheme
        {
            return Err(failure(format!(
                "S20 instance {} descriptor differs from its selected sealed instance",
                fragment.instance_id
            )));
        }
        let scene_json = fragment.scene_ir_json.as_deref().ok_or_else(|| {
            failure(format!("S20 instance {} has no persisted Scene evidence", fragment.instance_id))
        })?;
        let scene: S20SceneEvidence = serde_json::from_str(scene_json).map_err(|error| {
            failure(format!(
                "S20 instance {} Scene evidence is invalid: {error}",
                fragment.instance_id
            ))
        })?;
        if scene.scene_ir_schema_version < 27 {
            return Err(failure(format!(
                "S20 instance {} predates schema-27 CMO preservation evidence",
                fragment.instance_id
            )));
        }
        let relation = scene.s20_cmo_preserve_relation.ok_or_else(|| {
            failure(format!(
                "S20 instance {} lacks active schema-27 CMO preservation evidence",
                fragment.instance_id
            ))
        })?;
        if relation.slot_id != "s20-cmo-preserve-payload"
            || relation.updates.is_empty()
            || relation.peer_readbacks.is_empty()
            || relation.block_size_bytes == 0
            || relation.block_size_bytes > usize::MAX as u64
            || relation.block_size_bytes != relation.block_alignment_bytes
            || !relation.block_size_bytes.is_power_of_two()
            || relation.block_base % relation.block_alignment_bytes != 0
            || relation.operation.block_base != relation.block_base
            || relation.operation.block_size_bytes != relation.block_size_bytes
            || fragment.seals.len() != 2
            || fragment.instruction_roles.len() != 2
            || fragment.instruction_manifest.len() != 2
        {
            return Err(failure(format!(
                "S20 instance {} has incomplete typed CMO lifecycle evidence",
                fragment.instance_id
            )));
        }
        let mut trace_segments_by_hart = Vec::with_capacity(2);
        let mut traceable_by_hart = Vec::with_capacity(2);
        let mut random_body_site_count = 0usize;
        for hart in 0..2usize {
            let seal = &fragment.seals[hart];
            let roles = &fragment.instruction_roles[hart];
            let traceable = fragment.instruction_manifest[hart]
                .iter()
                .filter(|instruction| reducer_source_mnemonic(instruction).is_some())
                .cloned()
                .collect::<Vec<_>>();
            if traceable.len() != seal.end
                || roles.len() != seal.end
                || seal.init_end > seal.body_start
                || seal.body_start >= seal.body_end
                || seal.body_end > seal.end
            {
                return Err(failure(format!(
                    "S20 instance {} h{hart} traceable stream differs from its sealed role table",
                    fragment.instance_id
                )));
            }
            let mut segments = Vec::new();
            let mut random_run = Vec::new();
            let mut random_run_first_ordinal = None;
            for (ordinal, instruction) in traceable.iter().enumerate() {
                if ordinal >= seal.body_start
                    && ordinal < seal.body_end
                    && roles[ordinal] == FragmentInstructionRole::RandomBody
                {
                    random_run_first_ordinal.get_or_insert(ordinal);
                    random_run.push(instruction.clone());
                    random_body_site_count = random_body_site_count.checked_add(1).ok_or_else(|| {
                        failure("S20 RandomBody site count overflows host representation")
                    })?;
                } else {
                    if !random_run.is_empty() {
                        segments.push(S20TraceSegment::RandomBody {
                            first_ordinal: random_run_first_ordinal.take().ok_or_else(|| {
                                failure("S20 RandomBody run lost its first ordinal")
                            })?,
                            instructions: std::mem::take(&mut random_run),
                        });
                    }
                    segments.push(S20TraceSegment::Fixed(instruction.clone()));
                }
            }
            if !random_run.is_empty() {
                segments.push(S20TraceSegment::RandomBody {
                    first_ordinal: random_run_first_ordinal.ok_or_else(|| {
                        failure("S20 trailing RandomBody run lost its first ordinal")
                    })?,
                    instructions: random_run,
                });
            }
            trace_segments_by_hart.push(segments);
            traceable_by_hart.push(traceable);
        }
        let evidence = S20LifecycleEvidence {
            relation,
            trace_segments_by_hart,
            traceable_by_hart,
            random_body_site_count,
        };
        if !s20_relation_matches_sealed_stream(&evidence, fragment, request) {
            return Err(failure(format!(
                "S20 instance {} typed relation does not bind its sealed CMO/image/readback stream",
                fragment.instance_id
            )));
        }
        if relations.insert(fragment.instance_id, evidence).is_some() {
            return Err(failure(format!("S20 relation repeats instance id {}", fragment.instance_id)));
        }
    }
    if relations.is_empty() {
        return Err(failure(
            "request has no active S20 CMO preservation lifecycle with schema-27 Scene evidence",
        ));
    }
    Ok(relations)
}

fn s20_linked_site_count(relation: &S20CmoRelationEvidence) -> usize {
    relation
        .updates
        .len()
        .saturating_mul(4)
        .saturating_add(relation.peer_readbacks.len().saturating_mul(2))
}

fn s20_site_is_random_body(
    evidence: &S20LifecycleEvidence,
    roles: &[Vec<FragmentInstructionRole>],
    site: &S20InstructionRefEvidence,
) -> bool {
    roles
        .get(site.hart_id as usize)
        .and_then(|hart_roles| hart_roles.get(site.ordinal))
        .is_some_and(|role| *role == FragmentInstructionRole::RandomBody)
        && evidence
            .trace_segments_by_hart
            .get(site.hart_id as usize)
            .is_some_and(|segments| s20_random_body_run_for_ordinal(segments, site.ordinal).is_some())
}

fn s20_relation_matches_sealed_stream(
    evidence: &S20LifecycleEvidence,
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    request: &FragmentProgramRequest,
) -> bool {
    let relation = &evidence.relation;
    let Some(block_end) = relation.block_base.checked_add(relation.block_size_bytes) else {
        return false;
    };
    let Some(control_end) = request.layout.control_base.checked_add(request.layout.control_size) else {
        return false;
    };
    let roles = &fragment.instruction_roles;
    let seals = &fragment.seals;
    let valid_site = |site: &S20InstructionRefEvidence| {
        site.hart_id < 2
            && site.ordinal < seals[site.hart_id as usize].end
            && evidence.traceable_by_hart[site.hart_id as usize].get(site.ordinal).is_some()
    };
    let is_mnemonic = |site: &S20InstructionRefEvidence, accepted: &[&str]| {
        evidence
            .traceable_by_hart
            .get(site.hart_id as usize)
            .and_then(|instructions| instructions.get(site.ordinal))
            .and_then(|instruction| reducer_source_mnemonic(instruction))
            .is_some_and(|mnemonic| accepted.contains(&mnemonic.as_str()))
    };
    let is_exact_instruction = |site: &S20InstructionRefEvidence, expected: &str| {
        evidence
            .traceable_by_hart
            .get(site.hart_id as usize)
            .and_then(|instructions| instructions.get(site.ordinal))
            .is_some_and(|instruction| instruction.as_str() == expected)
    };
    let image_size = usize::try_from(relation.block_size_bytes).ok();
    let word_bytes = (request.xlen.bits() / 8) as u8;
    let operation_mnemonic = evidence
        .traceable_by_hart
        .first()
        .and_then(|instructions| instructions.get(relation.operation.instruction.ordinal))
        .and_then(|instruction| reducer_source_mnemonic(instruction));
    if relation.block_base % relation.block_alignment_bytes != 0
        || relation.operation.target_address < relation.block_base
        || relation.operation.target_address >= block_end
        || !matches!(relation.operation.mnemonic.as_str(), "cbo.clean" | "cbo.flush")
        || operation_mnemonic.as_deref() != Some(relation.operation.mnemonic.as_str())
        || relation.initialized_image.len() != image_size.unwrap_or(0)
        || relation.preserved_image.len() != image_size.unwrap_or(0)
    {
        return false;
    }
    let initialized = relation
        .initialized_image
        .iter()
        .enumerate()
        .all(|(index, byte)| {
            byte.byte_offset == relation.block_base + index as u64
                && byte.initializer.hart_id == 0
                && valid_site(&byte.initializer)
                && byte.initializer.ordinal < seals[0].init_end
                && is_mnemonic(&byte.initializer, &["sw", "sd"])
        });
    if !initialized {
        return false;
    }
    let operation = &relation.operation;
    if operation.instruction.hart_id != 0
        || operation.instruction.ordinal < seals[0].body_start
        || operation.instruction.ordinal >= seals[0].body_end
        || operation.preceding_full_fence.ordinal < seals[0].body_start
        || operation.following_full_fence.ordinal >= seals[0].body_end
        || !valid_site(&operation.instruction)
        || !is_mnemonic(&operation.instruction, &["cbo.clean", "cbo.flush"])
        || !is_exact_instruction(&operation.preceding_full_fence, "fence rw, rw")
        || !is_exact_instruction(&operation.following_full_fence, "fence rw, rw")
        || operation.preceding_full_fence.ordinal.checked_add(1)
            != Some(operation.instruction.ordinal)
        || operation.instruction.ordinal.checked_add(1)
            != Some(operation.following_full_fence.ordinal)
        || operation.preceding_full_fence.hart_id != 0
        || operation.following_full_fence.hart_id != 0
    {
        return false;
    }
    let handoff = &relation.handoff;
    if handoff.publication.hart_id != 0
        || handoff.release_fence.hart_id != 0
        || handoff.peer_wait.hart_id != 1
        || handoff.acquire_fence.hart_id != 1
        || !valid_site(&handoff.publication)
        || !valid_site(&handoff.release_fence)
        || !valid_site(&handoff.peer_wait)
        || !valid_site(&handoff.acquire_fence)
        || handoff.publication.ordinal < seals[0].body_start
        || handoff.publication.ordinal >= seals[0].body_end
        || handoff.release_fence.ordinal < seals[0].body_start
        || handoff.peer_wait.ordinal < seals[1].body_start
        || handoff.peer_wait.ordinal >= seals[1].body_end
        || handoff.acquire_fence.ordinal >= seals[1].body_end
        || handoff.publication.ordinal <= operation.following_full_fence.ordinal
        || handoff.control_offset < request.layout.control_base
        || handoff.control_offset.checked_add(4).is_none_or(|end| end > control_end)
        || handoff.release_fence.ordinal.checked_add(1) != Some(handoff.publication.ordinal)
        || handoff.peer_wait.ordinal.checked_add(2) != Some(handoff.acquire_fence.ordinal)
        || !is_mnemonic(&handoff.publication, &["sw"])
        || !is_mnemonic(&handoff.peer_wait, &["lw"])
        || !is_exact_instruction(&handoff.release_fence, "fence w, w")
        || !is_exact_instruction(&handoff.acquire_fence, "fence r, rw")
    {
        return false;
    }

    let mut image = BTreeMap::<u64, (Option<u8>, S20InstructionRefEvidence)>::new();
    for byte in &relation.initialized_image {
        image.insert(
            byte.byte_offset,
            (Some(byte.value), byte.initializer.clone()),
        );
    }
    let mut previous_store = None;
    for update in &relation.updates {
        let Some(update_end) = update.byte_offset.checked_add(u64::from(update.width_bytes)) else {
            return false;
        };
        if update.width_bytes == 0
            || update.width_bytes > 8
            || update.width_bytes != word_bytes
            || update.byte_offset < relation.block_base
            || update_end > block_end
            || update.producer.hart_id != 0
            || update.store.hart_id != 0
            || update.readback.instruction.hart_id != 0
            || update.readback.consumer.hart_id != 0
            || !valid_site(&update.producer)
            || !valid_site(&update.store)
            || !valid_site(&update.readback.instruction)
            || !valid_site(&update.readback.consumer)
            || update.payload_register == 0
            || update.payload_register >= 32
            || update.readback.destination_register == 0
            || update.readback.destination_register >= 32
            || !s20_site_is_random_body(evidence, roles, &update.producer)
            || !s20_site_is_random_body(evidence, roles, &update.readback.consumer)
            || update.producer.ordinal >= update.store.ordinal
            || update.store.ordinal >= operation.instruction.ordinal
            || update.readback.instruction.ordinal <= operation.following_full_fence.ordinal
            || update.readback.instruction.ordinal >= handoff.publication.ordinal
            || update.readback.instruction.ordinal >= update.readback.consumer.ordinal
            || update.readback.consumer.ordinal >= handoff.publication.ordinal
            || !is_mnemonic(&update.store, &["sw", "sd"])
            || !is_mnemonic(&update.readback.instruction, &["lw", "ld"])
            || previous_store.is_some_and(|ordinal| update.store.ordinal <= ordinal)
            || update.readback.byte_offset != update.byte_offset
            || update.readback.width_bytes != update.width_bytes
        {
            return false;
        }
        previous_store = Some(update.store.ordinal);
        for byte in 0..update.width_bytes {
            let value = update
                .payload_value
                .map(|payload| (payload >> (u32::from(byte) * 8)) as u8);
            image.insert(
                update.byte_offset + u64::from(byte),
                (value, update.store.clone()),
            );
        }
    }
    if image.len() != relation.preserved_image.len()
        || relation
            .preserved_image
            .iter()
            .zip(image.iter())
            .any(|(preserved, (offset, (value, writer)))| {
                preserved.byte_offset != *offset
                    || preserved.value != *value
                    || preserved.final_writer != *writer
            })
    {
        return false;
    }
    let expected_read_value = |offset: u64, width: u8| -> Option<u64> {
        if width == 0 || width > 8 {
            return None;
        }
        (0..width).try_fold(0u64, |value, byte| {
            let byte_value = image.get(&(offset + u64::from(byte)))?.0?;
            Some(value | (u64::from(byte_value) << (u32::from(byte) * 8)))
        })
    };
    for update in &relation.updates {
        if update.readback.expected_value
            != expected_read_value(update.readback.byte_offset, update.readback.width_bytes)
            || !s20_site_is_random_body(evidence, roles, &update.readback.consumer)
            || reducer_source_mnemonic(
                &evidence.traceable_by_hart[0][update.readback.consumer.ordinal],
            )
            .as_deref()
                != Some(update.readback.consumer_mnemonic.as_str())
        {
            return false;
        }
    }
    let mut covered_peer_bytes = BTreeSet::new();
    for readback in &relation.peer_readbacks {
        let Some(end) = readback.byte_offset.checked_add(u64::from(readback.width_bytes)) else {
            return false;
        };
        if readback.instruction.hart_id != 1
            || readback.consumer.hart_id != 1
            || readback.width_bytes == 0
            || readback.width_bytes != word_bytes
            || readback.width_bytes > 8
            || readback.byte_offset < relation.block_base
            || end > block_end
            || !valid_site(&readback.instruction)
            || !valid_site(&readback.consumer)
            || readback.destination_register == 0
            || readback.destination_register >= 32
            || readback.instruction.ordinal <= handoff.acquire_fence.ordinal
            || readback.instruction.ordinal >= seals[1].body_end
            || readback.instruction.ordinal >= readback.consumer.ordinal
            || !s20_site_is_random_body(evidence, roles, &readback.consumer)
            || !is_mnemonic(&readback.instruction, &["lw", "ld"])
            || readback.expected_value != expected_read_value(readback.byte_offset, readback.width_bytes)
            || reducer_source_mnemonic(
                &evidence.traceable_by_hart[1][readback.consumer.ordinal],
            )
            .as_deref()
                != Some(readback.consumer_mnemonic.as_str())
        {
            return false;
        }
        for byte in 0..readback.width_bytes {
            if !covered_peer_bytes.insert(readback.byte_offset + u64::from(byte)) {
                return false;
            }
        }
    }
    if covered_peer_bytes.len() as u64 != relation.block_size_bytes
        || (relation.block_base..block_end).any(|address| !covered_peer_bytes.contains(&address))
    {
        return false;
    }

    for pressure in &relation.private_pressure_accesses {
        let (private_start, private_size) = request.layout.private_region(pressure.site.hart_id);
        let Some(private_end) = private_start.checked_add(private_size) else {
            return false;
        };
        let Some(access_end) = pressure.byte_offset.checked_add(u64::from(pressure.width_bytes)) else {
            return false;
        };
        if pressure.site.hart_id >= 2
            || pressure.width_bytes == 0
            || !valid_site(&pressure.site)
            || pressure.site.ordinal < seals[pressure.site.hart_id as usize].body_start
            || pressure.site.ordinal >= seals[pressure.site.hart_id as usize].body_end
            || pressure.byte_offset < private_start
            || access_end > private_end
            || (pressure.byte_offset < block_end && relation.block_base < access_end)
            || (pressure.byte_offset < control_end
                && request.layout.control_base < access_end)
        {
            return false;
        }
    }
    true
}

fn s20_random_body_run_for_ordinal(
    segments: &[S20TraceSegment],
    ordinal: usize,
) -> Option<(usize, usize)> {
    segments
        .iter()
        .enumerate()
        .find_map(|(index, segment)| match segment {
            S20TraceSegment::RandomBody { first_ordinal, instructions } => {
                let end = first_ordinal.checked_add(instructions.len())?;
                (ordinal >= *first_ordinal && ordinal < end)
                    .then_some((index, ordinal - first_ordinal))
            }
            S20TraceSegment::Fixed(_) => None,
        })
}

fn s20_segment_for_ordinal(
    segments: &[S20TraceSegment],
    ordinal: usize,
) -> Option<(usize, usize)> {
    let mut cursor = 0usize;
    for (index, segment) in segments.iter().enumerate() {
        let len = match segment {
            S20TraceSegment::Fixed(_) => 1,
            S20TraceSegment::RandomBody { first_ordinal, instructions } => {
                cursor = *first_ordinal;
                instructions.len()
            }
        };
        if ordinal >= cursor && ordinal < cursor.checked_add(len)? {
            return Some((index, ordinal - cursor));
        }
        cursor = cursor.checked_add(len)?;
    }
    None
}

fn s20_mapped_site(
    original: &S20LifecycleEvidence,
    candidate: &S20LifecycleEvidence,
    site: &S20InstructionRefEvidence,
) -> Option<S20InstructionRefEvidence> {
    let hart = site.hart_id as usize;
    let old_segments = original.trace_segments_by_hart.get(hart)?;
    let new_segments = candidate.trace_segments_by_hart.get(hart)?;
    let (segment_index, offset) = s20_segment_for_ordinal(old_segments, site.ordinal)?;
    let new_segment = new_segments.get(segment_index)?;
    let ordinal = match new_segment {
        S20TraceSegment::Fixed(instruction) if offset == 0 => {
            let old_instruction = original.traceable_by_hart.get(hart)?.get(site.ordinal)?;
            if instruction != old_instruction {
                return None;
            }
            let mut cursor = 0usize;
            for segment in &new_segments[..segment_index] {
                cursor = cursor.checked_add(match segment {
                    S20TraceSegment::Fixed(_) => 1,
                    S20TraceSegment::RandomBody { instructions, .. } => instructions.len(),
                })?;
            }
            cursor
        }
        S20TraceSegment::RandomBody { first_ordinal, instructions }
            if offset < instructions.len() =>
        {
            let old_random = match old_segments.get(segment_index)? {
                S20TraceSegment::RandomBody { instructions, .. } => instructions.get(offset)?,
                S20TraceSegment::Fixed(_) => return None,
            };
            if instructions.get(offset)? != old_random {
                return None;
            }
            first_ordinal.checked_add(offset)?
        }
        _ => return None,
    };
    Some(S20InstructionRefEvidence {
        hart_id: site.hart_id,
        ordinal,
    })
}

fn s20_sites_correspond(
    original: &S20LifecycleEvidence,
    candidate: &S20LifecycleEvidence,
    original_site: &S20InstructionRefEvidence,
    candidate_site: &S20InstructionRefEvidence,
) -> bool {
    s20_mapped_site(original, candidate, original_site).as_ref() == Some(candidate_site)
}

fn s20_readbacks_correspond(
    original: &S20LifecycleEvidence,
    candidate: &S20LifecycleEvidence,
    old: &S20ReadbackEvidence,
    new: &S20ReadbackEvidence,
    compare_expected_value: bool,
) -> bool {
    old.byte_offset == new.byte_offset
        && old.width_bytes == new.width_bytes
        && old.destination_register == new.destination_register
        && (!compare_expected_value || old.expected_value == new.expected_value)
        && old.consumer_mnemonic == new.consumer_mnemonic
        && s20_sites_correspond(original, candidate, &old.instruction, &new.instruction)
        && s20_sites_correspond(original, candidate, &old.consumer, &new.consumer)
}

fn s20_cmo_relation_contract_preserved(
    original: &BTreeMap<u64, S20LifecycleEvidence>,
    candidate: &BTreeMap<u64, S20LifecycleEvidence>,
    owner_instance_id: u64,
) -> bool {
    if original.len() != candidate.len()
        || !original.contains_key(&owner_instance_id)
        || original.keys().ne(candidate.keys())
    {
        return false;
    }
    original.iter().all(|(instance_id, old)| {
        let Some(new) = candidate.get(instance_id) else {
            return false;
        };
        if old.trace_segments_by_hart.len() != new.trace_segments_by_hart.len()
            || old.relation.initialized_image != new.relation.initialized_image
            || old.relation.block_base != new.relation.block_base
            || old.relation.block_size_bytes != new.relation.block_size_bytes
            || old.relation.block_alignment_bytes != new.relation.block_alignment_bytes
            || old.relation.slot_id != new.relation.slot_id
            || old.relation.updates.len() < new.relation.updates.len()
            || old.relation.peer_readbacks.len() != new.relation.peer_readbacks.len()
            || old.relation.private_pressure_accesses.len()
                != new.relation.private_pressure_accesses.len()
        {
            return false;
        }
        let mut old_random_count = 0usize;
        let mut new_random_count = 0usize;
        for (before, after) in old
            .trace_segments_by_hart
            .iter()
            .zip(&new.trace_segments_by_hart)
        {
            if before.len() != after.len() {
                return false;
            }
            for (old_segment, new_segment) in before.iter().zip(after) {
                match (old_segment, new_segment) {
                    (S20TraceSegment::Fixed(old), S20TraceSegment::Fixed(new)) if old == new => {}
                    (
                        S20TraceSegment::RandomBody { instructions: old_run, .. },
                        S20TraceSegment::RandomBody { instructions: new_run, .. },
                    ) => {
                        if new_run.len() > old_run.len() || old_run[..new_run.len()] != new_run[..] {
                            return false;
                        }
                        old_random_count = match old_random_count.checked_add(old_run.len()) {
                            Some(count) => count,
                            None => return false,
                        };
                        new_random_count = match new_random_count.checked_add(new_run.len()) {
                            Some(count) => count,
                            None => return false,
                        };
                    }
                    _ => return false,
                }
            }
        }
        if old_random_count != old.random_body_site_count
            || new_random_count != new.random_body_site_count
            || old.relation.updates.iter().zip(&new.relation.updates).any(|(old_update, new_update)| {
                old_update.byte_offset != new_update.byte_offset
                    || old_update.width_bytes != new_update.width_bytes
                    || old_update.payload_register != new_update.payload_register
                    || old_update.payload_value != new_update.payload_value
                    || !s20_sites_correspond(old, new, &old_update.producer, &new_update.producer)
                    || !s20_sites_correspond(old, new, &old_update.store, &new_update.store)
                    || !s20_readbacks_correspond(
                        old,
                        new,
                        &old_update.readback,
                        &new_update.readback,
                        false,
                    )
            })
            || !s20_sites_correspond(
                old,
                new,
                &old.relation.operation.instruction,
                &new.relation.operation.instruction,
            )
            || old.relation.operation.mnemonic != new.relation.operation.mnemonic
            || old.relation.operation.target_address != new.relation.operation.target_address
            || !s20_sites_correspond(
                old,
                new,
                &old.relation.operation.preceding_full_fence,
                &new.relation.operation.preceding_full_fence,
            )
            || !s20_sites_correspond(
                old,
                new,
                &old.relation.operation.following_full_fence,
                &new.relation.operation.following_full_fence,
            )
            || old.relation.handoff.control_offset != new.relation.handoff.control_offset
            || !s20_sites_correspond(old, new, &old.relation.handoff.publication, &new.relation.handoff.publication)
            || !s20_sites_correspond(old, new, &old.relation.handoff.release_fence, &new.relation.handoff.release_fence)
            || !s20_sites_correspond(old, new, &old.relation.handoff.peer_wait, &new.relation.handoff.peer_wait)
            || !s20_sites_correspond(old, new, &old.relation.handoff.acquire_fence, &new.relation.handoff.acquire_fence)
            || old
                .relation
                .peer_readbacks
                .iter()
                .zip(&new.relation.peer_readbacks)
                .any(|(old_readback, new_readback)| {
                    !s20_readbacks_correspond(old, new, old_readback, new_readback, false)
                })
            || old
                .relation
                .private_pressure_accesses
                .iter()
                .zip(&new.relation.private_pressure_accesses)
                .any(|(old_pressure, new_pressure)| {
                    old_pressure.byte_offset != new_pressure.byte_offset
                        || old_pressure.width_bytes != new_pressure.width_bytes
                        || old_pressure.access != new_pressure.access
                        || old_pressure.dynamic_envelope != new_pressure.dynamic_envelope
                        || !s20_sites_correspond(old, new, &old_pressure.site, &new_pressure.site)
                })
        {
            return false;
        }
        if *instance_id == owner_instance_id {
            new_random_count < old_random_count
                && new.relation.updates.len() < old.relation.updates.len()
                && s20_linked_site_count(&new.relation) < s20_linked_site_count(&old.relation)
        } else {
            new_random_count == old_random_count
                && new.relation.updates.len() == old.relation.updates.len()
        }
    })
}

fn s20_owner_random_body_prefix_preserved(
    before: &FragmentInstanceRecord,
    after: &FragmentInstanceRecord,
) -> bool {
    if before.instruction_manifest.len() != 2
        || after.instruction_manifest.len() != 2
        || before.instruction_roles.len() != 2
        || after.instruction_roles.len() != 2
    {
        return false;
    }
    for hart in 0..2usize {
        let old_instructions = before.instruction_manifest[hart]
            .iter()
            .filter(|instruction| reducer_source_mnemonic(instruction).is_some())
            .collect::<Vec<_>>();
        let new_instructions = after.instruction_manifest[hart]
            .iter()
            .filter(|instruction| reducer_source_mnemonic(instruction).is_some())
            .collect::<Vec<_>>();
        let old_roles = &before.instruction_roles[hart];
        let new_roles = &after.instruction_roles[hart];
        if old_instructions.len() != old_roles.len() || new_instructions.len() != new_roles.len() {
            return false;
        }
        let (mut old, mut new) = (0usize, 0usize);
        while old < old_instructions.len() {
            if old_roles[old] == FragmentInstructionRole::RandomBody {
                let old_end = (old + 1..=old_instructions.len())
                    .find(|index| {
                        *index == old_instructions.len()
                            || old_roles[*index] != FragmentInstructionRole::RandomBody
                    })
                    .unwrap_or(old_instructions.len());
                let new_end = (new..=new_instructions.len())
                    .find(|index| {
                        *index == new_instructions.len()
                            || new_roles[*index] != FragmentInstructionRole::RandomBody
                    })
                    .unwrap_or(new_instructions.len());
                if new_end < new
                    || new_end - new > old_end - old
                    || old_instructions[old..old_end] != new_instructions[new..new_end]
                    || new_roles[new..new_end]
                        .iter()
                        .any(|role| *role != FragmentInstructionRole::RandomBody)
                {
                    return false;
                }
                old = old_end;
                new = new_end;
            } else {
                if new >= new_instructions.len()
                    || old_roles[old] != new_roles[new]
                    || old_instructions[old] != new_instructions[new]
                {
                    return false;
                }
                old += 1;
                new += 1;
            }
        }
        if new != new_instructions.len() {
            return false;
        }
    }
    true
}

/// Require every non-owner instance record to remain byte-for-byte stable
/// apart from absolute stream starts, which necessarily rebase when the owner
/// is shortened. The owner keeps its descriptor, seed, resources, protocol,
/// and register permissions; its Scene/trace contract separately certifies
/// the only allowed RandomBody tail deletion.
fn s20_fragment_records_preserved(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> bool {
    if original.record.schema_version != candidate.record.schema_version
        || original.record.xlen != candidate.record.xlen
        || original.record.hart_count != candidate.record.hart_count
        || original.record.shuffle_seed != candidate.record.shuffle_seed
        || original.record.descriptor_seed != candidate.record.descriptor_seed
        || original.record.coverage_schedule != candidate.record.coverage_schedule
        || original.record.candidate_rejections != candidate.record.candidate_rejections
        || original.record.objects != candidate.record.objects
        || original.record.initial_data != candidate.record.initial_data
        || original.record.control_word_count != candidate.record.control_word_count
        || original.record.control_base != candidate.record.control_base
        || original.record.control_word_stride != candidate.record.control_word_stride
        || original.record.temp_registers != candidate.record.temp_registers
        || original.record.address_registers != candidate.record.address_registers
        || original.record.boundaries != candidate.record.boundaries
        || original.record.fragments.len() != candidate.record.fragments.len()
    {
        return false;
    }
    original
        .record
        .fragments
        .iter()
        .zip(&candidate.record.fragments)
        .all(|(before, after)| {
            if before.instance_id != after.instance_id
                || before.order_index != after.order_index
                || before.kind != after.kind
                || before.variant != after.variant
            {
                return false;
            }
            if before.instance_id != owner_instance_id {
                let mut normalized_before = before.clone();
                let mut normalized_after = after.clone();
                normalized_before.start_ordinals.clear();
                normalized_after.start_ordinals.clear();
                return normalized_before == normalized_after;
            }

            let (Ok(before_descriptor), Ok(mut after_descriptor)) = (
                serde_json::from_str::<FragmentSpec>(&before.descriptor_json),
                serde_json::from_str::<FragmentSpec>(&after.descriptor_json),
            ) else {
                return false;
            };
            after_descriptor.body_length = before_descriptor.body_length;
            before.kind == FragmentKind::OrderedShared
                && before.variant == "cmo-preserve"
                && before.body_length > after.body_length
                && before_descriptor.body_length == before.body_length
                && after_descriptor.body_length == after.body_length
                && after_descriptor == before_descriptor
                && before.seed == after.seed
                && before.random_streams == after.random_streams
                && before.rounds == after.rounds
                && before.private_bases == after.private_bases
                && before.shared_rw_base == after.shared_rw_base
                && before.shared_rw_size == after.shared_rw_size
                && before.shared_access == after.shared_access
                && before.interleaving == after.interleaving
                && before.internal_join == after.internal_join
                && before.control_words == after.control_words
                && before.ready_words == after.ready_words
                && before.done_words == after.done_words
                && before.start_ordinals == after.start_ordinals
                && before.writable_registers == after.writable_registers
                && before.readonly_registers == after.readonly_registers
                && before.temp_registers == after.temp_registers
                && before.address_registers == after.address_registers
                && before.traceable_instructions.len() == after.traceable_instructions.len()
                && before.polls == after.polls
                && before.retries == after.retries
                && before.system == after.system
                && before.seals.len() == 2
                && after.seals.len() == 2
                && before.seals.iter().zip(&after.seals).all(|(old, new)| {
                    old.init_end == new.init_end
                        && old.body_start == new.body_start
                        && old.must_not_retire_paths == new.must_not_retire_paths
                        && old.end.saturating_sub(old.body_end)
                            == new.end.saturating_sub(new.body_end)
                        && new.body_end <= old.body_end
                        && new.end <= old.end
                })
                && s20_owner_random_body_prefix_preserved(before, after)
        })
}

/// Check a freshly recomposed owner-local S20 candidate independently of the
/// budget search. The request BODY range and all non-owner instance records
/// remain unchanged; typed schema-27 image, CMO, handoff, snapshot and access
/// relations are replayed for the shortened owner.
pub fn s20_cmo_relation_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest =
        serde_json::from_str(&original.record.generator_request).map_err(|error| {
            failure(format!("persisted original fragment request is invalid: {error}"))
        })?;
    let candidate_request: FragmentProgramRequest = serde_json::from_str(
        &candidate.record.generator_request,
    )
    .map_err(|error| failure(format!("persisted candidate fragment request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let Some(reduction) = candidate_request.s20_cmo_relation_reduction else {
        return Ok(false);
    };
    let mut expected_candidate_request = original_request.clone();
    expected_candidate_request.s20_cmo_relation_reduction = Some(reduction);
    if expected_candidate_request != candidate_request
        || candidate_request.rng_scheme != original_request.rng_scheme
        || !candidate_request.rng_scheme.uses_isolated_v8_behavior()
        || candidate_request.body_length_range != original_request.body_length_range
        || original_request.s20_cmo_relation_reduction.is_some()
        || reduction.owner_instance_id != owner_instance_id
        || reduction.body_length == 0
        || reduction.body_length >= reduction.original_body_length
        || original.harts.len() != 2
        || candidate.harts.len() != 2
        || !s20_fragment_records_preserved(original, candidate, owner_instance_id)
    {
        return Ok(false);
    }
    let original_relations = s20_cmo_relations(original, &original_request)?;
    let candidate_relations = s20_cmo_relations(candidate, &candidate_request)?;
    let original_owner = original
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id);
    let candidate_owner = candidate
        .record
        .fragments
        .iter()
        .find(|fragment| fragment.instance_id == owner_instance_id);
    Ok(original_owner.is_some_and(|before| {
        candidate_owner.is_some_and(|after| {
            before.body_length == reduction.original_body_length
                && after.body_length == reduction.body_length
                && before.kind == FragmentKind::OrderedShared
                && before.variant == "cmo-preserve"
                && s20_cmo_relation_contract_preserved(
                    &original_relations,
                    &candidate_relations,
                    owner_instance_id,
                )
        })
    }))
}

/// Recompose request-wide BODY budgets while retaining the complete
/// bidirectional B4 request/response path on both harts. Every candidate is
/// independently sealed/validated before its Scene stage contracts, peer
/// reads-from links and randomized producer/consumer sites are compared. This
/// is bounded budget recomposition, not instruction-granular deletion.
pub fn reduce_b4_roundtrip_relation_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentB4RoundtripRelationReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let request: FragmentProgramRequest = serde_json::from_str(&program.record.generator_request)
        .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))
        .map_err(FragmentReductionError::Validation)?;
    validate_composed_program(program, &request).map_err(FragmentReductionError::Validation)?;
    if program.harts.len() != 2 {
        return Err(FragmentReductionError::Validation(failure(
            "B4 round-trip reduction requires two sealed hart streams",
        )));
    }
    let original_relations = b4_roundtrip_relations(&program.record)
        .map_err(FragmentReductionError::Validation)?;
    let original_linked_site_count = b4_linked_site_count(&original_relations).ok_or_else(|| {
        FragmentReductionError::Validation(failure(
            "B4 relation linked-site count overflows its host representation",
        ))
    })?;
    if original_linked_site_count == 0 {
        return Err(FragmentReductionError::Validation(failure(
            "B4 round-trip relation contains no randomized producer/consumer instructions",
        )));
    }
    if !failure_predicate(program).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let original_range = request.body_length_range;
    let randomization_active =
        request.randomization == FragmentRandomization::On && original_range.max > 0;
    let effective_original_budget = if randomization_active {
        original_range.max
    } else {
        0
    };
    if !randomization_active || max_candidate_attempts == 0 {
        return Ok(FragmentB4RoundtripRelationReductionResult {
            program: program.clone(),
            relation_count: original_relations.len(),
            original_linked_site_count,
            reduced_linked_site_count: original_linked_site_count,
            reduced_budget: effective_original_budget,
            candidate_attempts: 0,
            composition_rejections: 0,
            relation_rejections: 0,
        });
    }

    let mut candidate_attempts = 0usize;
    let mut composition_rejections = 0usize;
    let mut relation_rejections = 0usize;
    // B4's peer-payload consumer plan is absent at zero budget, so retain at
    // least one randomized BODY operation on every accepted candidate.
    for budget in 1..original_range.max {
        if candidate_attempts >= max_candidate_attempts {
            break;
        }
        let mut candidate_request = request.clone();
        candidate_request.body_length_range =
            InclusiveRange::new(original_range.min.min(budget), budget);
        candidate_attempts += 1;
        let candidate = match compose_fragment_program(&candidate_request) {
            Ok(candidate) => candidate,
            Err(_) => {
                composition_rejections += 1;
                continue;
            }
        };
        if validate_composed_program(&candidate, &candidate_request).is_err() {
            composition_rejections += 1;
            continue;
        }
        let candidate_relations = match b4_roundtrip_relations(&candidate.record) {
            Ok(relations) => relations,
            Err(_) => {
                relation_rejections += 1;
                continue;
            }
        };
        if !b4_relation_contract_preserved(&original_relations, &candidate_relations) {
            relation_rejections += 1;
            continue;
        }
        let Some(reduced_linked_site_count) = b4_linked_site_count(&candidate_relations) else {
            relation_rejections += 1;
            continue;
        };
        if reduced_linked_site_count >= original_linked_site_count {
            relation_rejections += 1;
            continue;
        }
        if failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
            return Ok(FragmentB4RoundtripRelationReductionResult {
                program: candidate,
                relation_count: candidate_relations.len(),
                original_linked_site_count,
                reduced_linked_site_count,
                reduced_budget: budget,
                candidate_attempts,
                composition_rejections,
                relation_rejections,
            });
        }
    }

    Ok(FragmentB4RoundtripRelationReductionResult {
        program: program.clone(),
        relation_count: original_relations.len(),
        original_linked_site_count,
        reduced_linked_site_count: original_linked_site_count,
        reduced_budget: effective_original_budget,
        candidate_attempts,
        composition_rejections,
        relation_rejections,
    })
}

/// Check that a recomposed candidate keeps the complete B4 bidirectional
/// relation set and strictly reduces the linked BODY instructions belonging
/// to `owner_instance_id`. Both source and candidate are independently run
/// through the sealed-program validator before persisted Scene evidence is
/// accepted.
pub fn b4_roundtrip_relation_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    for program in [original, candidate] {
        let request: FragmentProgramRequest =
            serde_json::from_str(&program.record.generator_request).map_err(|error| {
                failure(format!("persisted fragment request is invalid: {error}"))
            })?;
        validate_composed_program(program, &request)?;
    }
    let original_relations = b4_roundtrip_relations(&original.record)?;
    let candidate_relations = b4_roundtrip_relations(&candidate.record)?;
    if !b4_relation_contract_preserved(&original_relations, &candidate_relations)
        || original_relations.iter().any(|(instance_id, before)| {
            *instance_id != owner_instance_id
                && candidate_relations.get(instance_id) != Some(before)
        })
        || b4_linked_site_count(&candidate_relations)
            .zip(b4_linked_site_count(&original_relations))
            .is_none_or(|(after, before)| after >= before)
    {
        return Ok(false);
    }
    let Some((before_owner, after_owner)) = original_relations
        .get(&owner_instance_id)
        .zip(candidate_relations.get(&owner_instance_id))
    else {
        return Ok(false);
    };
    Ok(after_owner.linked_site_count < before_owner.linked_site_count)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct S08WarmHandoffRelationEvidence {
    stage_contracts: Vec<serde_json::Value>,
    producer_plan: serde_json::Value,
    consumer_plan: serde_json::Value,
    protocol_plan: serde_json::Value,
    fixed_stage_roles: BTreeMap<(String, u32), Vec<FragmentInstructionRole>>,
    request_read_from: (String, String, String, String),
    response_read_from: (String, String, String, String),
    producer_site_count: usize,
    request_consumer_site_count: usize,
    response_consumer_site_count: usize,
    linked_site_count: usize,
}

const S08_WARM_HANDOFF_STAGES: [(&str, [u32; 2], usize); 13] = [
    ("prelude-work", [0, 1], 2),
    ("warm-read", [0, 1], 2),
    ("request-producer", [0, 0], 1),
    ("warm-accumulator", [1, 1], 1),
    ("warm-join", [0, 1], 2),
    ("request-publish", [0, 0], 1),
    ("request-independent-work", [0, 0], 1),
    ("request-acquire", [1, 1], 1),
    ("request-consumer", [1, 1], 1),
    ("response-publish", [1, 1], 1),
    ("response-independent-work", [1, 1], 1),
    ("response-acquire", [0, 0], 1),
    ("response-consumer", [0, 0], 1),
];

fn s08_relation_for_fragment(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
) -> Result<S08WarmHandoffRelationEvidence, FragmentValidationError> {
    use riscv_instruction_types::FragmentInstructionRole as Role;

    let fail = |reason: &str| {
        failure(format!(
            "S08 warm-handoff instance {} {reason}",
            fragment.instance_id
        ))
    };
    if fragment.kind != FragmentKind::OrderedShared || fragment.variant != "warm-handoff" {
        return Err(fail("has the wrong fragment identity"));
    }
    let scene_json = fragment
        .scene_ir_json
        .as_deref()
        .ok_or_else(|| fail("has no typed Scene metadata"))?;
    let scene: serde_json::Value = serde_json::from_str(scene_json)
        .map_err(|_| fail("has invalid typed Scene metadata"))?;
    let stages = scene
        .get("logical_stages")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has no logical stage bindings"))?;
    if stages.len() != S08_WARM_HANDOFF_STAGES.len()
        || fragment.instruction_roles.len() != 2
        || fragment.traceable_instructions.len() != 2
        || fragment
            .instruction_roles
            .iter()
            .enumerate()
            .any(|(hart, roles)| roles.len() != fragment.traceable_instructions[hart])
    {
        return Err(fail("has incomplete paired stage bindings"));
    }

    let mut stage_contracts = Vec::with_capacity(stages.len());
    let mut fixed_stage_roles = BTreeMap::new();
    let mut stage_by_id = BTreeMap::<String, serde_json::Value>::new();
    for ((expected_id, expected_harts, expected_hart_count), stage) in
        S08_WARM_HANDOFF_STAGES.iter().zip(stages)
    {
        if stage.get("id").and_then(serde_json::Value::as_str) != Some(*expected_id) {
            return Err(fail("has changed or reordered logical protocol stages"));
        }
        let required_harts = stage
            .get("required_harts")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| fail("has a malformed required-hart contract"))?;
        let emissions = stage
            .get("emissions")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| fail("has a missing stage emission"))?;
        if required_harts.len() != *expected_hart_count
            || emissions.len() != *expected_hart_count
        {
            return Err(fail("has incomplete per-hart stage emissions"));
        }
        let mut expected = expected_harts[..*expected_hart_count].to_vec();
        expected.sort_unstable();
        let mut actual = required_harts
            .iter()
            .map(|hart| hart.as_u64().and_then(|value| u32::try_from(value).ok()))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| fail("has an invalid required-hart identity"))?;
        actual.sort_unstable();
        if actual != expected {
            return Err(fail("has a changed required-hart contract"));
        }
        for emission in emissions {
            let hart = emission
                .get("hart_id")
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| u32::try_from(value).ok())
                .ok_or_else(|| fail("has an invalid emission hart"))?;
            let first = emission
                .get("first_ordinal")
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| usize::try_from(value).ok())
                .ok_or_else(|| fail("has an invalid emission start"))?;
            let end = emission
                .get("end_ordinal")
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| usize::try_from(value).ok())
                .ok_or_else(|| fail("has an invalid emission end"))?;
            let Some(roles) = fragment.instruction_roles.get(hart as usize) else {
                return Err(fail("binds a stage to an unavailable hart"));
            };
            if first > end || end > roles.len() {
                return Err(fail("binds a stage outside the sealed instruction stream"));
            }
            fixed_stage_roles.insert(
                ((*expected_id).to_string(), hart),
                roles[first..end]
                    .iter()
                    .copied()
                    .filter(|role| *role != Role::RandomBody)
                    .collect(),
            );
        }
        let mut contract = stage.clone();
        if let Some(object) = contract.as_object_mut() {
            object.remove("emissions");
        }
        stage_contracts.push(contract.clone());
        stage_by_id.insert((*expected_id).to_string(), stage.clone());
    }

    let slot_plans = scene
        .get("executable_slot_plans")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has no executable slot plans"))?;
    let slot_plan = |kind: &str, id: &str| -> Result<serde_json::Value, FragmentValidationError> {
        let matches = slot_plans
            .iter()
            .filter(|plan| {
                plan.get("slot_kind").and_then(serde_json::Value::as_str) == Some(kind)
                    && plan
                        .get("contract")
                        .and_then(|contract| contract.get("id"))
                        .and_then(serde_json::Value::as_str)
                        == Some(id)
            })
            .collect::<Vec<_>>();
        if matches.len() != 1 {
            return Err(fail("is missing a unique required typed slot plan"));
        }
        Ok(matches[0]["contract"].clone())
    };
    let consumer_plan = slot_plan("PeerPayloadConsumer", "scene.peer-payload.binary-consumer")?;
    let producer_plan = slot_plan("WarmHandoffProducer", "scene.warm-handoff.warm-read-producer")?;
    let protocol_plan = slot_plan("OrderedProtocol", "scene.ordered-shared.payload-protocol")?;
    let operation_budget = consumer_plan
        .get("operation_budget")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .filter(|budget| *budget > 0)
        .ok_or_else(|| fail("has an empty or invalid peer consumer budget"))?;
    if producer_plan
        .get("operation_budget")
        .and_then(serde_json::Value::as_u64)
        != Some(operation_budget as u64)
        || consumer_plan
            .get("required_normal_completion")
            .and_then(serde_json::Value::as_bool)
            != Some(true)
        || producer_plan
            .get("required_normal_completion")
            .and_then(serde_json::Value::as_bool)
            != Some(true)
    {
        return Err(fail("has inconsistent producer/consumer completion contracts"));
    }

    let producer_stages = producer_plan
        .get("stages")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has no typed warm producer stages"))?;
    if producer_stages.len() != 2 {
        return Err(fail("has incomplete typed warm producer stages"));
    }
    for (producer, (hart, stage_id, export)) in producer_stages.iter().zip([
        (0u32, "request-producer", "request-payload-produced"),
        (1u32, "warm-accumulator", "warm-accumulator-version"),
    ]) {
        let emission = producer
            .get("emission")
            .ok_or_else(|| fail("has a producer without an emission binding"))?;
        let first = emission
            .get("first_ordinal")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| fail("has an invalid producer start"))?;
        let end = emission
            .get("end_ordinal")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| fail("has an invalid producer end"))?;
        let stage_emission = stage_by_id
            .get(stage_id)
            .and_then(|stage| stage.get("emissions"))
            .and_then(serde_json::Value::as_array)
            .and_then(|emissions| {
                emissions.iter().find(|candidate| {
                    candidate.get("hart_id").and_then(serde_json::Value::as_u64)
                        == Some(hart as u64)
                })
            })
            .ok_or_else(|| fail("has a producer not bound to its protocol stage"))?;
        if producer.get("hart_id").and_then(serde_json::Value::as_u64) != Some(hart as u64)
            || producer.get("stage_id").and_then(serde_json::Value::as_str) != Some(stage_id)
            || producer
                .get("export")
                .and_then(|value| value.get(0).or(Some(value)))
                .and_then(serde_json::Value::as_str)
                != Some(export)
            || stage_emission.get("first_ordinal").and_then(serde_json::Value::as_u64)
                != Some(first as u64)
            || stage_emission.get("end_ordinal").and_then(serde_json::Value::as_u64)
                != Some(end as u64)
            || end.saturating_sub(first) != operation_budget
            || fragment.instruction_roles[hart as usize][first..end]
                .iter()
                .any(|role| *role != Role::RandomBody)
        {
            return Err(fail("has a malformed or unbound warm producer chain"));
        }
    }

    let sites = scene
        .get("dataflow_sites")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has no materialized dataflow sites"))?;
    let mut site_by_ref = BTreeMap::<(u32, usize), &serde_json::Value>::new();
    for site in sites {
        let hart = site
            .get("hart_id")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| fail("has an invalid dataflow hart"))?;
        let ordinal = site
            .get("ordinal")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| fail("has an invalid dataflow ordinal"))?;
        if hart >= 2
            || ordinal >= fragment.instruction_roles[hart as usize].len()
            || site_by_ref.insert((hart, ordinal), site).is_some()
        {
            return Err(fail("has duplicate or out-of-range dataflow site bindings"));
        }
    }
    for site in sites {
        let refs = site
            .get("related_sites")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default();
        for reference in refs {
            let hart = reference.get("hart_id").and_then(serde_json::Value::as_u64);
            let ordinal = reference.get("ordinal").and_then(serde_json::Value::as_u64);
            if hart.zip(ordinal).is_none_or(|(hart, ordinal)| {
                hart > 1 || !site_by_ref.contains_key(&(hart as u32, ordinal as usize))
            }) {
                return Err(fail("has a dangling dataflow site reference"));
            }
        }
    }

    let handoff_link = |reader_stage: &str,
                        reader_hart: u32,
                        writer_stage: &str,
                        writer_hart: u32|
     -> Result<(String, String, String, String), FragmentValidationError> {
        let mut links = Vec::new();
        for site in sites.iter().filter(|site| {
            site.get("stage_id").and_then(serde_json::Value::as_str) == Some(reader_stage)
                && site.get("hart_id").and_then(serde_json::Value::as_u64)
                    == Some(reader_hart as u64)
                && site
                    .get("roles")
                    .and_then(serde_json::Value::as_array)
                    .is_some_and(|roles| roles.iter().any(|role| role.as_str() == Some("Consumer")))
        }) {
            let references = site
                .get("related_sites")
                .and_then(serde_json::Value::as_array)
                .ok_or_else(|| fail("has an unbound payload reader"))?;
            for reference in references {
                if reference.get("hart_id").and_then(serde_json::Value::as_u64)
                    != Some(writer_hart as u64)
                {
                    continue;
                }
                let ordinal = reference
                    .get("ordinal")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or_else(|| fail("has an invalid payload source ordinal"))?;
                let Some(source) = site_by_ref.get(&(writer_hart, ordinal)) else {
                    return Err(fail("has an absent payload writer site"));
                };
                if source.get("stage_id").and_then(serde_json::Value::as_str)
                    == Some(writer_stage)
                {
                    links.push((
                        source.get("mnemonic").and_then(serde_json::Value::as_str).unwrap_or_default().to_string(),
                        site.get("mnemonic").and_then(serde_json::Value::as_str).unwrap_or_default().to_string(),
                        writer_stage.to_string(),
                        reader_stage.to_string(),
                    ));
                }
            }
        }
        if links.len() != 1
            || !matches!(links[0].0.as_str(), "sb" | "sh" | "sw" | "sd")
            || !matches!(links[0].1.as_str(), "lb" | "lh" | "lw" | "ld" | "lbu" | "lhu" | "lwu")
        {
            return Err(fail("does not retain one exact published-payload read-from edge"));
        }
        Ok(links.remove(0))
    };
    let request_read_from = handoff_link("request-acquire", 1, "request-publish", 0)?;
    let response_read_from = handoff_link("response-acquire", 0, "response-publish", 1)?;

    let count_consumers = |stage_id: &str, hart: u32| -> Result<usize, FragmentValidationError> {
        let emission = stage_by_id
            .get(stage_id)
            .and_then(|stage| stage.get("emissions"))
            .and_then(serde_json::Value::as_array)
            .and_then(|emissions| {
                emissions.iter().find(|emission| {
                    emission.get("hart_id").and_then(serde_json::Value::as_u64)
                        == Some(hart as u64)
                })
            })
            .ok_or_else(|| fail("has a consumer without a stage emission"))?;
        let first = emission["first_ordinal"].as_u64().unwrap_or(u64::MAX) as usize;
        let end = emission["end_ordinal"].as_u64().unwrap_or(u64::MAX) as usize;
        if first > end || end > fragment.instruction_roles[hart as usize].len() {
            return Err(fail("has a consumer range outside its sealed stream"));
        }
        let mut count = 0usize;
        for ordinal in first..end {
            if fragment.instruction_roles[hart as usize][ordinal] == Role::RandomBody {
                let site = site_by_ref
                    .get(&(hart, ordinal))
                    .ok_or_else(|| fail("has an unbound randomized consumer site"))?;
                if site.get("stage_id").and_then(serde_json::Value::as_str) != Some(stage_id)
                    || !site
                        .get("roles")
                        .and_then(serde_json::Value::as_array)
                        .is_some_and(|roles| roles.iter().any(|role| role.as_str() == Some("Consumer")))
                {
                    return Err(fail("has a randomized site outside its consumer relation"));
                }
                count += 1;
            }
        }
        Ok(count)
    };
    let request_consumer_site_count = count_consumers("request-consumer", 1)?;
    let response_consumer_site_count = count_consumers("response-consumer", 0)?;
    if request_consumer_site_count != operation_budget
        || response_consumer_site_count != operation_budget
    {
        return Err(fail("has consumer sites that do not match the typed operation budget"));
    }

    let mut normalized_producer = producer_plan.clone();
    normalized_producer["operation_budget"] = serde_json::Value::Null;
    if let Some(stages) = normalized_producer
        .get_mut("stages")
        .and_then(serde_json::Value::as_array_mut)
    {
        for stage in stages {
            if let Some(emission) = stage.get_mut("emission").and_then(serde_json::Value::as_object_mut) {
                emission.remove("first_ordinal");
                emission.remove("end_ordinal");
            }
        }
    }
    let mut normalized_consumer = consumer_plan.clone();
    normalized_consumer["operation_budget"] = serde_json::Value::Null;
    let mut normalized_protocol = protocol_plan.clone();
    if let Some(protocol_stages) = normalized_protocol
        .get_mut("stages")
        .and_then(serde_json::Value::as_array_mut)
    {
        for stage in protocol_stages {
            if let Some(emissions) = stage.get_mut("emissions").and_then(serde_json::Value::as_array_mut) {
                for emission in emissions {
                    if let Some(object) = emission.as_object_mut() {
                        object.remove("first_ordinal");
                        object.remove("end_ordinal");
                    }
                }
            }
        }
    }
    let producer_site_count = operation_budget.checked_mul(2).ok_or_else(|| fail("site count overflows"))?;
    let linked_site_count = producer_site_count
        .checked_add(request_consumer_site_count)
        .and_then(|count| count.checked_add(response_consumer_site_count))
        .ok_or_else(|| fail("linked site count overflows"))?;
    Ok(S08WarmHandoffRelationEvidence {
        stage_contracts,
        producer_plan: normalized_producer,
        consumer_plan: normalized_consumer,
        protocol_plan: normalized_protocol,
        fixed_stage_roles,
        request_read_from,
        response_read_from,
        producer_site_count,
        request_consumer_site_count,
        response_consumer_site_count,
        linked_site_count,
    })
}

/// Independently verify that a lower-budget S08 recomposition retains the
/// typed warm-read/join protocol, both payload-generation stages, both exact
/// published-payload read-from edges, and both post-acquire consumer chains.
/// Only RandomBody sites may shrink, and the bug-owning instance must strictly
/// lose linked producer/consumer sites. Older or incomplete Scene metadata is
/// rejected rather than sent through generic request-wide reduction.
pub fn s08_warm_handoff_relation_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    for program in [original, candidate] {
        let request: FragmentProgramRequest =
            serde_json::from_str(&program.record.generator_request).map_err(|error| {
                failure(format!("persisted fragment request is invalid: {error}"))
            })?;
        validate_composed_program(program, &request)?;
    }
    let relations = |record: &FragmentPlanRecord| {
        record
            .fragments
            .iter()
            .filter(|fragment| {
                fragment.kind == FragmentKind::OrderedShared && fragment.variant == "warm-handoff"
            })
            .map(|fragment| {
                s08_relation_for_fragment(fragment)
                    .map(|relation| (fragment.instance_id, relation))
            })
            .collect::<Result<BTreeMap<_, _>, _>>()
    };
    let before = relations(&original.record)?;
    let after = relations(&candidate.record)?;
    if before.is_empty() || before.len() != after.len() {
        return Ok(false);
    }
    for (instance_id, old) in &before {
        let Some(new) = after.get(instance_id) else {
            return Ok(false);
        };
        if *instance_id != owner_instance_id && old != new {
            return Ok(false);
        }
        if old.stage_contracts != new.stage_contracts
            || old.producer_plan != new.producer_plan
            || old.consumer_plan != new.consumer_plan
            || old.protocol_plan != new.protocol_plan
            || old.fixed_stage_roles != new.fixed_stage_roles
            || old.request_read_from != new.request_read_from
            || old.response_read_from != new.response_read_from
            || new.producer_site_count > old.producer_site_count
            || new.request_consumer_site_count > old.request_consumer_site_count
            || new.response_consumer_site_count > old.response_consumer_site_count
        {
            return Ok(false);
        }
    }
    Ok(before
        .get(&owner_instance_id)
        .zip(after.get(&owner_instance_id))
        .is_some_and(|(old, new)| new.linked_site_count < old.linked_site_count))
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct S12Ppo13ZeroFoldEvidence {
    slot_id: String,
    x_load_ordinal: usize,
    fold_ordinal: usize,
    fold_mnemonic: String,
    fold_source_register: u8,
    fold_destination_register: u8,
    address_add_ordinal: usize,
    probe_load_ordinal: usize,
    effective_probe_offset: u64,
    folded_value: u64,
}

#[derive(Clone, Debug, Deserialize)]
struct S12Ppo13DataflowSiteEvidence {
    hart_id: u32,
    ordinal: usize,
    #[serde(default)]
    roles: Vec<String>,
    #[serde(default)]
    stage_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct S12Ppo13SceneEvidence {
    s12_ppo13_zero_fold: Option<S12Ppo13ZeroFoldEvidence>,
    #[serde(default)]
    dataflow_sites: Vec<S12Ppo13DataflowSiteEvidence>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct S12Ppo13RelationEvidence {
    zero_fold: S12Ppo13ZeroFoldEvidence,
    correlated_body_sites: usize,
}

fn s12_ppo13_relations(
    record: &FragmentPlanRecord,
) -> Result<BTreeMap<u64, S12Ppo13RelationEvidence>, FragmentValidationError> {
    let mut found_scene = false;
    let mut relations = BTreeMap::new();
    for fragment in &record.fragments {
        if fragment.kind != FragmentKind::OrderedShared || fragment.variant != "ppo13" {
            continue;
        }
        found_scene = true;
        let scene_json = fragment.scene_ir_json.as_deref().ok_or_else(|| {
            failure(format!(
                "S12/PPO13 relation metadata is absent for instance {}",
                fragment.instance_id
            ))
        })?;
        let scene: S12Ppo13SceneEvidence = serde_json::from_str(scene_json).map_err(|error| {
            failure(format!(
                "S12/PPO13 relation metadata is invalid for instance {}: {error}",
                fragment.instance_id
            ))
        })?;
        let zero_fold = scene.s12_ppo13_zero_fold.ok_or_else(|| {
            failure(format!(
                "S12/PPO13 instance {} has no request-gated sealed zero-fold relation",
                fragment.instance_id
            ))
        })?;
        if zero_fold.slot_id != "s12-ppo13-zero-fold"
            || zero_fold.folded_value != 0
            || zero_fold.fold_source_register == 0
            || zero_fold.fold_destination_register == 0
            || !(zero_fold.x_load_ordinal < zero_fold.fold_ordinal
                && zero_fold.fold_ordinal < zero_fold.address_add_ordinal
                && zero_fold.address_add_ordinal < zero_fold.probe_load_ordinal)
        {
            return Err(failure(format!(
                "S12/PPO13 instance {} has malformed X-load/fold/address/Probe relation evidence",
                fragment.instance_id
            )));
        }

        let mut consumer_ordinals = scene
            .dataflow_sites
            .iter()
            .filter(|site| {
                site.stage_id.as_deref() == Some("s12-ppo13-consumer")
                    && site.roles.iter().any(|role| role == "Consumer")
            })
            .map(|site| {
                if site.hart_id != 0 || site.ordinal <= zero_fold.probe_load_ordinal {
                    return Err(failure(format!(
                        "S12/PPO13 instance {} has a consumer site outside the post-Probe H0 BODY chain",
                        fragment.instance_id
                    )));
                }
                Ok(site.ordinal)
            })
            .collect::<Result<Vec<_>, _>>()?;
        consumer_ordinals.sort_unstable();
        if consumer_ordinals.is_empty()
            || consumer_ordinals.windows(2).any(|pair| pair[0] == pair[1])
        {
            return Err(failure(format!(
                "S12/PPO13 instance {} has no unique correlated Probe-consumer BODY sites",
                fragment.instance_id
            )));
        }

        let evidence = S12Ppo13RelationEvidence {
            zero_fold,
            correlated_body_sites: consumer_ordinals.len(),
        };
        if relations.insert(fragment.instance_id, evidence).is_some() {
            return Err(failure(format!(
                "S12/PPO13 relation repeats instance id {}",
                fragment.instance_id
            )));
        }
    }
    if !found_scene || relations.is_empty() {
        return Err(failure(
            "request has no supported materialized S12/PPO13 multi-hart relation",
        ));
    }
    Ok(relations)
}

fn s12_relation_contract_preserved(
    original: &BTreeMap<u64, S12Ppo13RelationEvidence>,
    candidate: &BTreeMap<u64, S12Ppo13RelationEvidence>,
) -> bool {
    original.len() == candidate.len()
        && original.iter().all(|(instance_id, before)| {
            candidate.get(instance_id).is_some_and(|after| {
                // The X-load result must still flow through the same sealed
                // fold and address ADD into the same Probe access. Only the
                // downstream consumer tail may shrink.
                after.zero_fold == before.zero_fold
                    && after.correlated_body_sites > 0
                    && after.correlated_body_sites <= before.correlated_body_sites
            })
        })
}

/// Require a recomposed S12 candidate to retain its exact sealed
/// X-load -> zero-fold -> address-ADD -> Probe relation while strictly
/// shrinking the bug-owning instance's post-Probe consumer BODY sites. It
/// accepts only a replay-bound owner-local override that changes the
/// post-Probe consumer budget. All other owner BODY spans remain fixed. Both
/// programs are independently revalidated
/// before persisted Scene evidence is accepted. Legacy S12 records without
/// the V17 typed zero-fold record remain rejected.
pub fn s12_ppo13_relation_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest =
        serde_json::from_str(&original.record.generator_request)
            .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest =
        serde_json::from_str(&candidate.record.generator_request)
            .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let request_contract_preserved = if let Some(reduction) =
        candidate_request.owner_random_body_reduction
    {
        let mut expected_request = original_request.clone();
        expected_request.owner_random_body_reduction = Some(reduction);
        let before_owner = original
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == owner_instance_id);
        let after_owner = candidate
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == owner_instance_id);
        reduction.shape == OwnerRandomBodyReductionShape::S12Ppo13
            && reduction.owner_instance_id == owner_instance_id
            && original_request.owner_random_body_reduction.is_none()
            && original_request.rng_scheme.uses_isolated_v34_behavior()
            && expected_request == candidate_request
            && before_owner.is_some_and(|before| {
                before.kind == FragmentKind::OrderedShared
                    && before.variant == "ppo13"
                    && reduction.original_body_length == before.body_length
            })
            && after_owner.is_some_and(|after| {
                after.body_length == reduction.original_body_length
                    && reduction.body_length < reduction.original_body_length
            })
    } else {
        false
    };
    if !request_contract_preserved {
        return Ok(false);
    }
    let fragment_identity = |program: &ComposedFragmentProgram| {
        program
            .record
            .fragments
            .iter()
            .map(|fragment| (fragment.instance_id, fragment.kind, fragment.variant.clone()))
            .collect::<Vec<_>>()
    };
    if fragment_identity(original) != fragment_identity(candidate) {
        return Ok(false);
    }
    let original_relations = s12_ppo13_relations(&original.record)?;
    let candidate_relations = s12_ppo13_relations(&candidate.record)?;
    if !s12_relation_contract_preserved(&original_relations, &candidate_relations) {
        return Ok(false);
    }
    let Some((before_owner, after_owner)) = original_relations
        .get(&owner_instance_id)
        .zip(candidate_relations.get(&owner_instance_id))
    else {
        return Ok(false);
    };
    Ok(after_owner.correlated_body_sites < before_owner.correlated_body_sites)
}

#[derive(Clone, Debug, Deserialize)]
struct S09CorrSceneEvidence {
    #[serde(default)]
    logical_stages: Vec<S09CorrLogicalStageEvidence>,
    #[serde(default)]
    dataflow_sites: Vec<S09CorrDataflowSiteEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct S09CorrLogicalStageEvidence {
    id: String,
    #[serde(default)]
    required_harts: Vec<u32>,
    #[serde(default)]
    imports: Vec<String>,
    #[serde(default)]
    exports: Vec<String>,
    #[serde(default)]
    emissions: Vec<S09CorrEmissionEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct S09CorrEmissionEvidence {
    hart_id: u32,
    first_ordinal: usize,
    end_ordinal: usize,
}

#[derive(Clone, Debug, Deserialize)]
struct S09CorrDataflowSiteEvidence {
    hart_id: u32,
    ordinal: usize,
    #[serde(default)]
    roles: Vec<String>,
    #[serde(default)]
    stage_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct S09CorrRelationEvidence {
    shared_x: u64,
    poll_width_bytes: u8,
    published_value: u64,
    observation_load_count: usize,
    consumer_site_count: usize,
    optional_random_site_count: usize,
}

/// Reconstruct the S09 CoRR observation anchor and its optional load-result
/// consumer from the paired sealed manifest. This is static contract evidence:
/// the sole H1 publication, H0 poll, and every surviving ordinary H0 load
/// address identify the only admissible reads-from source relation; it does
/// not claim that a particular dynamic load-from event was observed.
fn s09_corr_relations(
    record: &FragmentPlanRecord,
) -> Result<BTreeMap<u64, S09CorrRelationEvidence>, FragmentValidationError> {
    use riscv_instruction_types::FragmentInstructionRole as Role;

    let mut relations = BTreeMap::new();
    for fragment in &record.fragments {
        if fragment.kind != FragmentKind::OrderedShared || fragment.variant != "corr" {
            continue;
        }
        let fail = |reason: &str| {
            failure(format!(
                "S09/CoRR instance {} {reason}",
                fragment.instance_id
            ))
        };
        if fragment.seals.len() != 2
            || fragment.instruction_roles.len() != 2
            || fragment.traceable_instructions.len() != 2
            || fragment.polls.len() != 1
            || fragment
                .instruction_roles
                .iter()
                .enumerate()
                .any(|(hart, roles)| roles.len() != fragment.traceable_instructions[hart])
        {
            return Err(fail("has incomplete paired trace, role, or poll evidence"));
        }
        let shared_x = fragment.shared_rw_base;
        let poll = &fragment.polls[0];
        if poll.hart_id != 0
            || poll.byte_offset != shared_x
            || poll.width_bytes != 4
            || poll.published_value != 1
            || poll.load_ordinal < fragment.seals[0].body_start
            || poll.load_ordinal >= fragment.seals[0].body_end
            || fragment.instruction_roles[0].get(poll.load_ordinal) != Some(&Role::Poll)
        {
            return Err(fail("does not retain the fixed H0 X publication poll"));
        }

        let scene_json = fragment.scene_ir_json.as_deref().ok_or_else(|| {
            fail("has no typed Scene evidence for the post-observation consumer")
        })?;
        let scene: S09CorrSceneEvidence = serde_json::from_str(scene_json)
            .map_err(|_| fail("has malformed typed Scene evidence"))?;
        let stages = scene
            .logical_stages
            .iter()
            .filter(|stage| stage.id == "s09-corr-consumer")
            .collect::<Vec<_>>();
        let [stage] = stages.as_slice() else {
            return Err(fail("does not have one unique typed consumer stage"));
        };
        if stage.required_harts.len() != 1
            || stage.required_harts[0] != 0
            || stage.imports.len() != 1
            || stage.imports[0] != "s09-final-x-load-result"
            || stage.exports.len() != 1
            || stage.exports[0] != "s09-final-x-load-result-consumed"
            || stage.emissions.len() != 1
            || stage.emissions[0].hart_id != 0
        {
            return Err(fail("has a changed consumer stage contract"));
        }
        let consumer = &stage.emissions[0];
        let consumer_range = consumer.first_ordinal..consumer.end_ordinal;
        if consumer.first_ordinal >= consumer.end_ordinal
            || consumer.end_ordinal > fragment.seals[0].body_end
        {
            return Err(fail("does not retain a nonempty post-observation consumer"));
        }
        let consumer_ordinals = scene
            .dataflow_sites
            .iter()
            .filter(|site| {
                site.hart_id == 0
                    && site.stage_id.as_deref() == Some("s09-corr-consumer")
                    && consumer_range.contains(&site.ordinal)
                    && site.roles.iter().any(|role| role == "Consumer")
            })
            .map(|site| site.ordinal)
            .collect::<BTreeSet<_>>();
        let emitted_consumer_ordinals = consumer_range
            .clone()
            .filter(|ordinal| {
                fragment.instruction_roles[0].get(*ordinal) == Some(&Role::RandomBody)
            })
            .collect::<BTreeSet<_>>();
        if emitted_consumer_ordinals.is_empty()
            || consumer_ordinals != emitted_consumer_ordinals
        {
            return Err(fail(
                "does not bind every post-observation RandomBody site to the typed consumer stage",
            ));
        }

        let seal0 = &fragment.seals[0];
        let seal1 = &fragment.seals[1];
        if seal0.init_end > seal0.body_start
            || seal0.body_start > seal0.body_end
            || seal1.init_end > seal1.body_start
            || seal1.body_start > seal1.body_end
        {
            return Err(fail("has invalid sealed INIT/BODY boundaries"));
        }
        let x_accesses = fragment
            .accesses
            .iter()
            .filter(|access| access.byte_offset == shared_x)
            .collect::<Vec<_>>();
        let initial_stores = x_accesses
            .iter()
            .copied()
            .filter(|access| {
                access.hart_id == 0
                    && access.write
                    && !access.poll
                    && access.width_bytes == 4
                    && access.traceable_ordinal < seal0.body_start
            })
            .collect::<Vec<_>>();
        let poll_accesses = x_accesses
            .iter()
            .copied()
            .filter(|access| {
                access.hart_id == 0
                    && !access.write
                    && access.poll
                    && access.width_bytes == poll.width_bytes
                    && access.traceable_ordinal == poll.load_ordinal
            })
            .collect::<Vec<_>>();
        let publications = x_accesses
            .iter()
            .copied()
            .filter(|access| {
                access.hart_id == 1
                    && access.write
                    && !access.poll
                    && access.width_bytes == poll.width_bytes
                    && seal1.body_start <= access.traceable_ordinal
                    && access.traceable_ordinal < seal1.body_end
            })
            .collect::<Vec<_>>();
        let observation_loads = x_accesses
            .iter()
            .copied()
            .filter(|access| {
                access.hart_id == 0
                    && !access.write
                    && !access.poll
                    && access.width_bytes == poll.width_bytes
                    && poll.load_ordinal < access.traceable_ordinal
                    && seal0.body_start <= access.traceable_ordinal
                    && access.traceable_ordinal < consumer.first_ordinal
            })
            .collect::<Vec<_>>();
        if initial_stores.len() != 1
            || poll_accesses.len() != 1
            || publications.len() != 1
            || observation_loads.len() < 2
            || observation_loads
                .iter()
                .any(|access| fragment.instruction_roles[0].get(access.traceable_ordinal) != Some(&Role::RequiredStep))
            || publications
                .iter()
                .any(|access| fragment.instruction_roles[1].get(access.traceable_ordinal) != Some(&Role::RequiredStep))
            || x_accesses.iter().any(|access| {
                !initial_stores.contains(access)
                    && !poll_accesses.contains(access)
                    && !publications.contains(access)
                    && !observation_loads.contains(access)
            })
        {
            return Err(fail(
                "does not preserve the single-writer, same-address CoRR read-from anchor",
            ));
        }

        let optional_random_site_count = fragment
            .instruction_roles
            .iter()
            .flatten()
            .filter(|role| **role == Role::RandomBody)
            .count();
        let evidence = S09CorrRelationEvidence {
            shared_x,
            poll_width_bytes: poll.width_bytes,
            published_value: poll.published_value,
            observation_load_count: observation_loads.len(),
            consumer_site_count: consumer_ordinals.len(),
            optional_random_site_count,
        };
        if relations.insert(fragment.instance_id, evidence).is_some() {
            return Err(fail("repeats its owner identity"));
        }
    }
    if relations.is_empty() {
        return Err(failure(
            "request has no supported materialized S09/CoRR paired owner",
        ));
    }
    Ok(relations)
}

fn s09_corr_relation_contract_preserved(
    original: &BTreeMap<u64, S09CorrRelationEvidence>,
    candidate: &BTreeMap<u64, S09CorrRelationEvidence>,
) -> bool {
    original.len() == candidate.len()
        && original.iter().all(|(instance_id, before)| {
            candidate.get(instance_id).is_some_and(|after| {
                after.shared_x == before.shared_x
                    && after.poll_width_bytes == before.poll_width_bytes
                    && after.published_value == before.published_value
                    && after.observation_load_count >= 2
                    && after.observation_load_count <= before.observation_load_count
                    && after.consumer_site_count > 0
                    && after.consumer_site_count <= before.consumer_site_count
                    && after.optional_random_site_count <= before.optional_random_site_count
            })
        })
}

/// Require a lower-budget S09 candidate to preserve the same paired owner,
/// its single H1 publication/H0 poll and same-address ordinary-read relation,
/// and a nonempty request-supported post-observation consumer chain. Optional
/// RandomBody work on every CoRR owner may only shrink, and the designated
/// failure owner's optional work must strictly shrink. The relation parser is
/// deliberately fail-closed for legacy records without typed consumer evidence.
pub fn s09_corr_relation_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    for program in [original, candidate] {
        let request: FragmentProgramRequest =
            serde_json::from_str(&program.record.generator_request).map_err(|error| {
                failure(format!("persisted fragment request is invalid: {error}"))
            })?;
        validate_composed_program(program, &request)?;
    }
    let original_relations = s09_corr_relations(&original.record)?;
    let candidate_relations = s09_corr_relations(&candidate.record)?;
    if !s09_corr_relation_contract_preserved(&original_relations, &candidate_relations) {
        return Ok(false);
    }
    let Some((before_owner, after_owner)) = original_relations
        .get(&owner_instance_id)
        .zip(candidate_relations.get(&owner_instance_id))
    else {
        return Ok(false);
    };
    Ok(after_owner.optional_random_site_count < before_owner.optional_random_site_count)
}

#[derive(Clone, Debug, Deserialize)]
struct B4SceneEvidence {
    #[serde(default)]
    executable_slot_plans: Vec<serde_json::Value>,
    #[serde(default)]
    logical_stages: Vec<B4LogicalStageEvidence>,
    #[serde(default)]
    dataflow_sites: Vec<B4DataflowSiteEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct B4LogicalStageEvidence {
    id: String,
    #[serde(default)]
    required_harts: Vec<u32>,
    #[serde(default)]
    imports: Vec<String>,
    #[serde(default)]
    exports: Vec<String>,
    #[serde(default)]
    emissions: Vec<B4LogicalEmissionEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct B4LogicalEmissionEvidence {
    hart_id: u32,
    first_ordinal: usize,
    end_ordinal: usize,
}

#[derive(Clone, Debug, Deserialize)]
struct B4DataflowSiteEvidence {
    hart_id: u32,
    ordinal: usize,
    mnemonic: String,
    #[serde(default)]
    roles: Vec<String>,
    #[serde(default)]
    related_sites: Vec<B4InstructionRefEvidence>,
    #[serde(default)]
    stage_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
struct B4InstructionRefEvidence {
    hart_id: u32,
    ordinal: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct B4StageContractEvidence {
    id: String,
    imports: Vec<String>,
    exports: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct B4HartRelationEvidence {
    hart_id: u32,
    producer_sites: usize,
    request_consumer_sites: usize,
    roundtrip_consumer_sites: usize,
    request_link: (u32, String, u32, String),
    response_link: (u32, String, u32, String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct B4RoundtripRelationEvidence {
    stage_contracts: Vec<B4StageContractEvidence>,
    hart_relations: Vec<B4HartRelationEvidence>,
    linked_site_count: usize,
}

const B4_BIDIRECTIONAL_STAGES: [&str; 9] = [
    "payload-producer",
    "publish",
    "independent-work",
    "acquire",
    "consumer",
    "response-publish",
    "response-independent-work",
    "response-acquire",
    "response-consumer",
];

fn b4_roundtrip_relations(
    record: &FragmentPlanRecord,
) -> Result<BTreeMap<u64, B4RoundtripRelationEvidence>, FragmentValidationError> {
    let mut found_b4 = false;
    let mut relations = BTreeMap::new();
    for fragment in &record.fragments {
        if fragment.kind != FragmentKind::OrderedShared
            || fragment.variant != "bidirectional-snapshot"
        {
            continue;
        }
        found_b4 = true;
        let scene_json = fragment.scene_ir_json.as_deref().ok_or_else(|| {
            failure(format!(
                "B4 Scene relation metadata is absent for instance {}",
                fragment.instance_id
            ))
        })?;
        let scene: B4SceneEvidence = serde_json::from_str(scene_json).map_err(|error| {
            failure(format!(
                "B4 Scene relation metadata is invalid for instance {}: {error}",
                fragment.instance_id
            ))
        })?;
        let relation = b4_roundtrip_relation_for_fragment(fragment, &scene).ok_or_else(|| {
            failure(format!(
                "B4 instance {} has missing, malformed, or unbound producer/consumer relation evidence",
                fragment.instance_id
            ))
        })?;
        if relations.insert(fragment.instance_id, relation).is_some() {
            return Err(failure(format!(
                "B4 relation repeats instance id {}",
                fragment.instance_id
            )));
        }
    }
    if !found_b4 || relations.is_empty() {
        return Err(failure(
            "request has no supported materialized B4 bidirectional-snapshot relation",
        ));
    }
    Ok(relations)
}

fn b4_roundtrip_relation_for_fragment(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    scene: &B4SceneEvidence,
) -> Option<B4RoundtripRelationEvidence> {
    if fragment.instruction_roles.len() != 2
        || fragment.traceable_instructions.len() != 2
        || scene.logical_stages.len() != B4_BIDIRECTIONAL_STAGES.len()
        || scene.dataflow_sites.is_empty()
    {
        return None;
    }
    let plan = scene.executable_slot_plans.iter().find(|plan| {
        plan.get("slot_kind").and_then(serde_json::Value::as_str)
            == Some("PeerPayloadConsumer")
            && plan
                .get("contract")
                .and_then(|contract| contract.get("id"))
                .and_then(serde_json::Value::as_str)
                == Some("scene.peer-payload.binary-consumer")
    })?;
    let contract = plan.get("contract")?;
    let operation_budget = contract
        .get("operation_budget")
        .and_then(serde_json::Value::as_u64)? as usize;
    if operation_budget == 0
        || contract
            .get("required_normal_completion")
            .and_then(serde_json::Value::as_bool)
            != Some(true)
        || contract
            .get("opcode_domain")
            .and_then(serde_json::Value::as_array)
            .is_none_or(|domain| domain.is_empty())
    {
        return None;
    }

    let mut stage_contracts = Vec::with_capacity(B4_BIDIRECTIONAL_STAGES.len());
    let mut stages = BTreeMap::<&str, &B4LogicalStageEvidence>::new();
    let expected_contracts: [(&str, &[&str], &[&str]); 9] = [
        ("payload-producer", &["supported-instruction-profile"], &["local-payload-written"]),
        ("publish", &["local-payload-written"], &["local-payload-published"]),
        (
            "independent-work",
            &["local-payload-published", "initialized-local-accumulator"],
            &["post-publish-local-state"],
        ),
        ("acquire", &["peer-payload-published"], &["peer-payload-acquired"]),
        (
            "consumer",
            &["post-publish-local-state", "peer-payload-acquired"],
            &["response-payload-produced"],
        ),
        (
            "response-publish",
            &["response-payload-produced"],
            &["local-response-published"],
        ),
        (
            "response-independent-work",
            &["local-response-published", "response-payload-produced"],
            &["response-post-publish-local-state"],
        ),
        (
            "response-acquire",
            &["peer-response-published"],
            &["peer-response-acquired"],
        ),
        (
            "response-consumer",
            &["response-post-publish-local-state", "peer-response-acquired"],
            &["compared-accumulator-version"],
        ),
    ];
    for (index, id) in B4_BIDIRECTIONAL_STAGES.iter().enumerate() {
        let stage = scene.logical_stages.get(index)?;
        if stage.id != *id
            || stage.required_harts.as_slice() != [0, 1]
            || stage.emissions.len() != 2
            || stage.emissions[0].hart_id != 0
            || stage.emissions[1].hart_id != 1
        {
            return None;
        }
        let (_, required_imports, required_exports) = expected_contracts[index];
        if !required_imports
            .iter()
            .all(|required| stage.imports.iter().any(|value| value.as_str() == *required))
            || !required_exports
                .iter()
                .all(|required| stage.exports.iter().any(|value| value.as_str() == *required))
        {
            return None;
        }
        for hart in 0..2usize {
            let emission = &stage.emissions[hart];
            if emission.first_ordinal > emission.end_ordinal
                || emission.end_ordinal > fragment.instruction_roles[hart].len()
                || fragment.instruction_roles[hart].len() != fragment.traceable_instructions[hart]
            {
                return None;
            }
            if index > 0 {
                let previous = &scene.logical_stages[index - 1].emissions[hart];
                if previous.end_ordinal > emission.first_ordinal {
                    return None;
                }
            }
        }
        let mut imports = stage.imports.clone();
        let mut exports = stage.exports.clone();
        imports.sort();
        exports.sort();
        stage_contracts.push(B4StageContractEvidence {
            id: stage.id.clone(),
            imports,
            exports,
        });
        stages.insert(id, stage);
    }

    let mut dataflow = BTreeMap::<(u32, usize), &B4DataflowSiteEvidence>::new();
    for site in &scene.dataflow_sites {
        if site.hart_id >= 2
            || site.ordinal >= fragment.instruction_roles[site.hart_id as usize].len()
            || dataflow.insert((site.hart_id, site.ordinal), site).is_some()
        {
            return None;
        }
    }
    for site in &scene.dataflow_sites {
        for related in &site.related_sites {
            if related.hart_id >= 2 || !dataflow.contains_key(&(related.hart_id, related.ordinal)) {
                return None;
            }
        }
    }

    let stage_emission = |stage_id: &str, hart: u32| -> Option<B4LogicalEmissionEvidence> {
        stages
            .get(stage_id)?
            .emissions
            .iter()
            .find(|emission| emission.hart_id == hart)
            .cloned()
    };
    let random_sites = |stage_id: &str, hart: u32, expected_role: &str| -> Option<usize> {
        let emission = stage_emission(stage_id, hart)?;
        let mut count = 0usize;
        for ordinal in emission.first_ordinal..emission.end_ordinal {
            if fragment.instruction_roles[hart as usize][ordinal]
                == FragmentInstructionRole::RandomBody
            {
                let site = dataflow.get(&(hart, ordinal))?;
                if site.stage_id.as_deref() != Some(stage_id)
                    || !site.roles.iter().any(|role| role == expected_role)
                {
                    return None;
                }
                count += 1;
            }
        }
        Some(count)
    };
    let cross_stage_link = |reader_stage: &str,
                            reader_hart: u32,
                            writer_stage: &str|
     -> Option<(B4InstructionRefEvidence, B4InstructionRefEvidence)> {
        let reader_emission = stage_emission(reader_stage, reader_hart)?;
        let writer_hart = 1 - reader_hart;
        let mut matches = Vec::new();
        for site in scene.dataflow_sites.iter().filter(|site| {
            site.hart_id == reader_hart
                && site.stage_id.as_deref() == Some(reader_stage)
                && reader_emission.first_ordinal <= site.ordinal
                && site.ordinal < reader_emission.end_ordinal
                && site.roles.iter().any(|role| role == "Consumer")
        }) {
            for related in &site.related_sites {
                let source = dataflow.get(&(related.hart_id, related.ordinal))?;
                let writer_emission = stage_emission(writer_stage, writer_hart)?;
                if related.hart_id == writer_hart
                    && source.stage_id.as_deref() == Some(writer_stage)
                    && writer_emission.first_ordinal <= related.ordinal
                    && related.ordinal < writer_emission.end_ordinal
                    && source.roles.iter().any(|role| role == "Producer")
                {
                    matches.push((*related, B4InstructionRefEvidence {
                        hart_id: reader_hart,
                        ordinal: site.ordinal,
                    }));
                }
            }
        }
        (matches.len() == 1).then(|| matches[0])
    };
    let is_store = |mnemonic: &str| matches!(mnemonic, "sb" | "sh" | "sw" | "sd");
    let is_load = |mnemonic: &str| {
        matches!(mnemonic, "lb" | "lh" | "lw" | "ld" | "lbu" | "lhu" | "lwu")
    };

    let mut hart_relations = Vec::with_capacity(2);
    let mut linked_site_count = 0usize;
    for hart in 0..2u32 {
        let producer_sites = random_sites("payload-producer", hart, "Producer")?;
        let request_consumer_sites = random_sites("consumer", hart, "Consumer")?;
        let roundtrip_consumer_sites = random_sites("response-consumer", hart, "Consumer")?;
        if producer_sites != operation_budget
            || request_consumer_sites != operation_budget
            || roundtrip_consumer_sites != operation_budget
        {
            return None;
        }
        let (request_store, request_load) =
            cross_stage_link("acquire", hart, "payload-producer")?;
        let (response_store, response_load) =
            cross_stage_link("response-acquire", hart, "response-publish")?;
        let request_store_site = dataflow.get(&(request_store.hart_id, request_store.ordinal))?;
        let request_load_site = dataflow.get(&(request_load.hart_id, request_load.ordinal))?;
        let response_store_site = dataflow.get(&(response_store.hart_id, response_store.ordinal))?;
        let response_load_site = dataflow.get(&(response_load.hart_id, response_load.ordinal))?;
        if !is_store(&request_store_site.mnemonic)
            || !is_load(&request_load_site.mnemonic)
            || !is_store(&response_store_site.mnemonic)
            || !is_load(&response_load_site.mnemonic)
        {
            return None;
        }
        let instance_linked_sites = producer_sites
            .checked_add(request_consumer_sites)?
            .checked_add(roundtrip_consumer_sites)?;
        linked_site_count = linked_site_count.checked_add(instance_linked_sites)?;
        hart_relations.push(B4HartRelationEvidence {
            hart_id: hart,
            producer_sites,
            request_consumer_sites,
            roundtrip_consumer_sites,
            request_link: (1 - hart, "payload-producer".to_string(), hart, "acquire".to_string()),
            response_link: (1 - hart, "response-publish".to_string(), hart, "response-acquire".to_string()),
        });
    }
    Some(B4RoundtripRelationEvidence {
        stage_contracts,
        hart_relations,
        linked_site_count,
    })
}

fn b4_linked_site_count(
    relations: &BTreeMap<u64, B4RoundtripRelationEvidence>,
) -> Option<usize> {
    relations.values().try_fold(0usize, |sum, relation| {
        sum.checked_add(relation.linked_site_count)
    })
}

fn b4_relation_contract_preserved(
    original: &BTreeMap<u64, B4RoundtripRelationEvidence>,
    candidate: &BTreeMap<u64, B4RoundtripRelationEvidence>,
) -> bool {
    if original.len() != candidate.len() {
        return false;
    }
    original.iter().all(|(instance_id, before)| {
        let Some(after) = candidate.get(instance_id) else {
            return false;
        };
        if before.stage_contracts != after.stage_contracts
            || before.hart_relations.len() != 2
            || after.hart_relations.len() != 2
        {
            return false;
        }
        before
            .hart_relations
            .iter()
            .zip(&after.hart_relations)
            .all(|(old, new)| {
                new.hart_id == old.hart_id
                    && new.request_link == old.request_link
                    && new.response_link == old.response_link
                    && new.producer_sites > 0
                    && new.producer_sites <= old.producer_sites
                    && new.request_consumer_sites > 0
                    && new.request_consumer_sites <= old.request_consumer_sites
                    && new.roundtrip_consumer_sites > 0
                    && new.roundtrip_consumer_sites <= old.roundtrip_consumer_sites
            })
    })
}

#[derive(Clone, Debug, Deserialize)]
struct S16CasPayloadRelationEvidence {
    slot_id: String,
    width_bytes: u8,
    folded_value: u64,
    hart_relations: Vec<S16CasHartRelationEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
struct S16CasHartRelationEvidence {
    hart_id: u32,
    producer_first_ordinal: usize,
    producer_end_ordinal: usize,
    producer_seed_ordinals: Vec<usize>,
    producer_step_ranges: Vec<(usize, usize)>,
    accumulator_step_writers: Vec<usize>,
    xor_fold_ordinal: usize,
    known_value_fold_ordinal: usize,
    replacement_copy_ordinal: usize,
    cas_ordinals: Vec<usize>,
    result_consumer_ranges: Vec<(usize, usize)>,
    result_consumer_writers: Vec<usize>,
    readback_consumer_ranges: Vec<(usize, usize)>,
    readback_consumer_writers: Vec<usize>,
}

fn s16_cas_payload_relations(
    program: &ComposedFragmentProgram,
) -> Result<BTreeMap<u64, S16CasPayloadRelationEvidence>, FragmentValidationError> {
    let mut found_scene = false;
    let mut relations = BTreeMap::new();
    for fragment in &program.record.fragments {
        if fragment.kind != FragmentKind::StableUpdate || fragment.variant != "guaranteed-cas" {
            continue;
        }
        found_scene = true;
        let scene_json = fragment.scene_ir_json.as_deref().ok_or_else(|| {
            failure(format!(
                "S16 CAS relation metadata is absent for instance {}",
                fragment.instance_id
            ))
        })?;
        let scene: serde_json::Value = serde_json::from_str(scene_json).map_err(|error| {
            failure(format!(
                "S16 CAS relation metadata is invalid for instance {}: {error}",
                fragment.instance_id
            ))
        })?;
        let raw_relation = scene
            .get("s16_cas_payload_chain")
            .filter(|value| !value.is_null())
            .ok_or_else(|| {
                failure(format!(
                    "S16 guaranteed-CAS instance {} has no supported typed producer/CAS/readback relation",
                    fragment.instance_id
                ))
            })?;
        let relation: S16CasPayloadRelationEvidence =
            serde_json::from_value(raw_relation.clone()).map_err(|error| {
                failure(format!(
                    "S16 typed relation is malformed for instance {}: {error}",
                    fragment.instance_id
                ))
            })?;
        validate_s16_cas_relation_shape(&relation).map_err(|error| {
            failure(format!(
                "S16 typed relation is invalid for instance {}: {error}",
                fragment.instance_id
            ))
        })?;
        if relations.insert(fragment.instance_id, relation).is_some() {
            return Err(failure(format!(
                "S16 CAS relation repeats instance id {}",
                fragment.instance_id
            )));
        }
    }
    if !found_scene || relations.is_empty() {
        return Err(failure(
            "request has no supported materialized S16 guaranteed-CAS relation",
        ));
    }
    Ok(relations)
}

fn validate_s16_cas_relation_shape(
    relation: &S16CasPayloadRelationEvidence,
) -> Result<(), &'static str> {
    if relation.slot_id != "s16-cas-payload-producer" {
        return Err("unexpected CAS relation slot id");
    }
    if !matches!(relation.width_bytes, 4 | 8) || !(1..=2047).contains(&relation.folded_value) {
        return Err("CAS width or common folded payload is outside the admitted domain");
    }
    if relation.hart_relations.len() != 2
        || relation
            .hart_relations
            .iter()
            .enumerate()
            .any(|(hart, relation)| relation.hart_id != hart as u32)
    {
        return Err("relation must contain the ordered H0/H1 sealed streams");
    }
    for hart in &relation.hart_relations {
        if hart.producer_end_ordinal <= hart.producer_first_ordinal
            || hart.producer_seed_ordinals.len() != 2
            || hart.producer_seed_ordinals[0] != hart.producer_first_ordinal
            || hart.producer_first_ordinal.checked_add(1)
                != Some(hart.producer_seed_ordinals[1])
            || hart.producer_step_ranges.is_empty()
            || hart.accumulator_step_writers.len() != hart.producer_step_ranges.len()
            || hart.cas_ordinals.is_empty()
            || hart.cas_ordinals.len() != hart.producer_step_ranges.len()
            || hart.result_consumer_ranges.len() != hart.producer_step_ranges.len()
            || hart.result_consumer_writers.len() != hart.result_consumer_ranges.len()
            || hart.readback_consumer_ranges.len() != hart.producer_step_ranges.len()
            || hart.readback_consumer_writers.len() != hart.readback_consumer_ranges.len()
        {
            return Err("producer, CAS, return-consumer, or readback-consumer chain is empty or malformed");
        }
        let mut cursor = hart.producer_first_ordinal.checked_add(2)
            .ok_or("producer seed ordinal overflows")?;
        for (range, writer) in hart
            .producer_step_ranges
            .iter()
            .zip(&hart.accumulator_step_writers)
        {
            let (first, end) = *range;
            if first != cursor || end <= first || *writer < first || *writer >= end {
                return Err("producer steps have gaps, overlap, or an invalid accumulator writer");
            }
            cursor = end;
        }
        if cursor != hart.xor_fold_ordinal
            || hart.xor_fold_ordinal.checked_add(1) != Some(hart.known_value_fold_ordinal)
            || hart.known_value_fold_ordinal.checked_add(1)
                != Some(hart.replacement_copy_ordinal)
            || hart.replacement_copy_ordinal.checked_add(1) != Some(hart.producer_end_ordinal)
            || hart.cas_ordinals[0] != hart.producer_end_ordinal
            || hart.cas_ordinals.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err("producer fold/copy and ordered CAS locations do not form one chain");
        }
        let final_readback = hart.result_consumer_ranges[0]
            .0
            .checked_sub(1)
            .ok_or("result consumer has no preceding readback ordinal")?;
        if hart.cas_ordinals.last().is_some_and(|ordinal| *ordinal >= final_readback) {
            return Err("final CAS does not precede the final memory readback");
        }
        let mut result_cursor = hart.result_consumer_ranges[0].0;
        for (range, writer) in hart
            .result_consumer_ranges
            .iter()
            .zip(&hart.result_consumer_writers)
        {
            let (first, end) = *range;
            if first != result_cursor || end <= first || *writer < first || *writer >= end {
                return Err("returned CAS-value consumer steps are not contiguous or versioned");
            }
            result_cursor = end;
        }
        let mut readback_cursor = result_cursor;
        for (range, writer) in hart
            .readback_consumer_ranges
            .iter()
            .zip(&hart.readback_consumer_writers)
        {
            let (first, end) = *range;
            if first != readback_cursor || end <= first || *writer < first || *writer >= end {
                return Err("memory-readback consumer steps are not contiguous or versioned");
            }
            readback_cursor = end;
        }
    }
    Ok(())
}

fn s16_linked_site_count(
    relations: &BTreeMap<u64, S16CasPayloadRelationEvidence>,
) -> Option<usize> {
    let mut total = 0usize;
    for relation in relations.values() {
        validate_s16_cas_relation_shape(relation).ok()?;
        for hart in &relation.hart_relations {
            let producer_sites = hart
                .producer_end_ordinal
                .checked_sub(hart.producer_first_ordinal)?;
            let cas_and_readback_sites = hart.cas_ordinals.len().checked_mul(2)?;
            let consumer_sites = hart
                .result_consumer_ranges
                .iter()
                .chain(&hart.readback_consumer_ranges)
                .try_fold(0usize, |sum, (first, end)| {
                    sum.checked_add(end.checked_sub(*first)?)
                })?;
            total = total
                .checked_add(producer_sites)?
                .checked_add(cas_and_readback_sites)?
                .checked_add(consumer_sites)?;
        }
    }
    Some(total)
}

fn s16_cas_relation_contract_preserved(
    original: &BTreeMap<u64, S16CasPayloadRelationEvidence>,
    candidate: &BTreeMap<u64, S16CasPayloadRelationEvidence>,
) -> bool {
    if original.len() != candidate.len() {
        return false;
    }
    original.iter().all(|(instance_id, before)| {
        let Some(after) = candidate.get(instance_id) else {
            return false;
        };
        if validate_s16_cas_relation_shape(after).is_err()
            || after.width_bytes != before.width_bytes
            || after.folded_value != before.folded_value
            || after.hart_relations.len() != before.hart_relations.len()
        {
            return false;
        }
        before
            .hart_relations
            .iter()
            .zip(&after.hart_relations)
            .all(|(old, new)| {
                new.hart_id == old.hart_id
                    && new.producer_step_ranges.len() <= old.producer_step_ranges.len()
                    && new.cas_ordinals.len() <= old.cas_ordinals.len()
                    && new.result_consumer_ranges.len() <= old.result_consumer_ranges.len()
                    && new.readback_consumer_ranges.len() <= old.readback_consumer_ranges.len()
                    && new.result_consumer_writers.len() <= old.result_consumer_writers.len()
                    && new.readback_consumer_writers.len() <= old.readback_consumer_writers.len()
            })
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct S14ControlAmoRelationEvidence {
    stage_contract: serde_json::Value,
    fixed_window: Vec<String>,
    fixed_accesses: Vec<(u64, u8, bool, bool, bool, String)>,
    consumer_steps: Vec<Vec<String>>,
    random_linked_site_count: usize,
}

fn normalize_s14_instruction(instruction: &str) -> String {
    instruction
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

fn traceable_fragment_manifest_instructions(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    hart: usize,
) -> Option<Vec<String>> {
    let instructions = fragment.instruction_manifest.get(hart)?;
    Some(
        instructions
            .iter()
            .filter_map(|instruction| {
                let trimmed = instruction.trim();
                (!trimmed.is_empty()
                    && !trimmed.starts_with('.')
                    && !trimmed.ends_with(':')
                    && !trimmed.starts_with('#')
                    && !trimmed.starts_with("//")
                    && !trimmed.starts_with(';'))
                    .then(|| trimmed.to_string())
            })
            .collect(),
    )
}

fn s14_control_amo_relation_for_fragment(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
) -> Result<S14ControlAmoRelationEvidence, FragmentValidationError> {
    use riscv_instruction_types::FragmentInstructionRole as Role;

    let fail = |reason: &str| {
        failure(format!(
            "S14 control-amo instance {} {reason}",
            fragment.instance_id
        ))
    };
    if fragment.kind != FragmentKind::OrderedShared || fragment.variant != "control-amo" {
        return Err(fail("has the wrong fragment identity"));
    }
    if fragment.instruction_manifest.len() != 2
        || fragment.instruction_roles.len() != 2
        || fragment.seals.len() != 2
        || fragment.traceable_instructions.len() != 2
        || (0..2).any(|hart| {
            fragment.instruction_roles[hart].len() != fragment.traceable_instructions[hart]
                || fragment.seals[hart].end != fragment.traceable_instructions[hart]
                || traceable_fragment_manifest_instructions(fragment, hart)
                    .is_none_or(|instructions| instructions.len() != fragment.traceable_instructions[hart])
        })
    {
        return Err(fail("has incomplete paired sealed streams"));
    }
    let scene_json = fragment
        .scene_ir_json
        .as_deref()
        .ok_or_else(|| fail("has no persisted Scene/Slot evidence"))?;
    let scene: serde_json::Value = serde_json::from_str(scene_json)
        .map_err(|_| fail("has malformed persisted Scene/Slot evidence"))?;
    if scene
        .get("scene_ir_schema_version")
        .and_then(serde_json::Value::as_u64)
        .is_none_or(|version| version < 22)
    {
        return Err(fail("lacks versioned logical-stage/emitter-span evidence"));
    }

    let logical_stages = scene
        .get("logical_stages")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has no logical stage list"))?;
    let matching_stages = logical_stages
        .iter()
        .filter(|stage| {
            stage.get("id").and_then(serde_json::Value::as_str)
                == Some("s14-amo-readback-consumer")
        })
        .collect::<Vec<_>>();
    let [stage] = matching_stages.as_slice() else {
        return Err(fail("does not have one unique AMO read-back consumer stage"));
    };
    let required_harts = stage
        .get("required_harts")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has a malformed consumer-stage hart contract"))?;
    let imports = stage
        .get("imports")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has a malformed consumer-stage import contract"))?;
    let exports = stage
        .get("exports")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has a malformed consumer-stage export contract"))?;
    let has_import = |name: &str| imports.iter().any(|value| value.as_str() == Some(name));
    if required_harts.len() != 1
        || required_harts[0].as_u64() != Some(1)
        || !has_import("s14-data-load-result")
        || !has_import("s14-amo-old-value")
        || imports.len() != 2
        || exports.len() != 1
        || exports[0].as_str() != Some("s14-amo-readback-consumed")
    {
        return Err(fail("has changed consumer input/output or hart contracts"));
    }
    let emissions = stage
        .get("emissions")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has no consumer-stage emission binding"))?;
    let [emission] = emissions.as_slice() else {
        return Err(fail("does not have exactly one consumer-stage emission"));
    };
    if emission.get("hart_id").and_then(serde_json::Value::as_u64) != Some(1) {
        return Err(fail("consumer-stage emission is not bound to hart 1"));
    }
    let emission_first = emission
        .get("first_ordinal")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| fail("has an invalid consumer-stage start ordinal"))?;
    let emission_end = emission
        .get("end_ordinal")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| fail("has an invalid consumer-stage end ordinal"))?;
    if emission_first > emission_end
        || emission_first < fragment.seals[1].body_start
        || emission_end > fragment.seals[1].body_end
    {
        return Err(fail("consumer-stage emission is outside hart 1 BODY"));
    }
    let mut stage_contract = (*stage).clone();
    let Some(stage_contract_object) = stage_contract.as_object_mut() else {
        return Err(fail("consumer-stage contract is not an object"));
    };
    stage_contract_object.remove("emissions");

    let emitter_spans = scene
        .get("emitter_spans")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has no stable emitter-span manifest"))?;
    let read_span = |span: &serde_json::Value| -> Result<(usize, usize), FragmentValidationError> {
        let first = span
            .get("first_ordinal")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| fail("has an invalid emitter-span start"))?;
        let end = span
            .get("end_ordinal")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| fail("has an invalid emitter-span end"))?;
        Ok((first, end))
    };
    let consumer_spans = emitter_spans
        .iter()
        .filter(|span| {
            span.get("slot_id").and_then(serde_json::Value::as_str)
                == Some("s14-amo-readback-consumer")
        })
        .collect::<Vec<_>>();
    let [outer_span] = consumer_spans.as_slice() else {
        return Err(fail("does not have one unique named consumer emitter span"));
    };
    let (outer_first, outer_end) = read_span(outer_span)?;
    if outer_span.get("hart_id").and_then(serde_json::Value::as_u64) != Some(1)
        || (outer_first, outer_end) != (emission_first, emission_end)
    {
        return Err(fail("logical stage and named consumer span disagree"));
    }
    let step_span_id = "scene.ordered-shared.load-consumer.step";
    let mut step_spans = emitter_spans
        .iter()
        .filter(|span| {
            span.get("slot_id").and_then(serde_json::Value::as_str) == Some(step_span_id)
        })
        .collect::<Vec<_>>();
    if step_spans.iter().any(|span| {
        span.get("hart_id").and_then(serde_json::Value::as_u64) != Some(1)
    }) {
        return Err(fail("has a consumer-step span on the wrong hart"));
    }
    step_spans.sort_unstable_by_key(|span| {
        read_span(span)
            .map(|range| range.0)
            .unwrap_or(usize::MAX)
    });
    if step_spans.is_empty() || outer_first == outer_end {
        return Err(fail("has no materialized randomized consumer chain"));
    }
    let roles = &fragment.instruction_roles[1];
    let instructions = traceable_fragment_manifest_instructions(fragment, 1)
        .ok_or_else(|| fail("has no traceable hart 1 instruction manifest"))?;
    let mut cursor = outer_first;
    let mut consumer_steps = Vec::with_capacity(step_spans.len());
    let mut random_linked_site_count = 0usize;
    for span in step_spans {
        let (first, end) = read_span(span)?;
        if first != cursor || end <= first || end > outer_end {
            return Err(fail("consumer-step spans are empty, gapped, overlapping, or out of range"));
        }
        cursor = end;
        let instruction_count = end - first;
        let recorded_random_count = span
            .get("random_body_instruction_count")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| fail("has an invalid consumer-step random-site count"))?;
        let recorded_required_count = span
            .get("required_step_instruction_count")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| fail("has an invalid consumer-step fixed-site count"))?;
        if recorded_random_count != instruction_count
            || recorded_required_count != 0
            || roles[first..end]
                .iter()
                .any(|role| *role != Role::RandomBody)
        {
            return Err(fail("consumer-step span does not bind only randomized BODY sites"));
        }
        random_linked_site_count = random_linked_site_count
            .checked_add(instruction_count)
            .ok_or_else(|| fail("consumer linked-site count overflows"))?;
        consumer_steps.push(
            instructions[first..end]
                .iter()
                .map(|instruction| normalize_s14_instruction(instruction))
                .collect(),
        );
    }
    if cursor != outer_end
        || outer_span
            .get("random_body_instruction_count")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            != Some(random_linked_site_count)
    {
        return Err(fail("consumer-step spans do not reconstruct the logical stage"));
    }

    let seal = &fragment.seals[1];
    let shared_data = fragment.shared_rw_base;
    let z = shared_data
        .checked_add(8)
        .ok_or_else(|| fail("fixed Z address overflows"))?;
    let proof_accesses = fragment
        .accesses
        .iter()
        .filter(|access| {
            access.hart_id == 1
                && access.traceable_ordinal >= seal.body_start
                && access.traceable_ordinal < outer_first
                && !access.poll
                && !access.invariant
        })
        .collect::<Vec<_>>();
    if proof_accesses.len() != 4
        || proof_accesses.iter().any(|access| {
            access.width_bytes != 4
                || (access.byte_offset != shared_data && access.byte_offset != z)
        })
    {
        return Err(fail("does not retain the exact four-access AMO/readback proof window"));
    }
    let mut by_ordinal = BTreeMap::<
        usize,
        Vec<&riscv_instruction_types::FragmentAccessRecord>,
    >::new();
    for access in &proof_accesses {
        by_ordinal
            .entry(access.traceable_ordinal)
            .or_default()
            .push(*access);
    }
    let manifest = &instructions;
    let mnemonic_at = |ordinal: usize| -> Option<String> {
        manifest
            .get(ordinal)
            .and_then(|instruction| instruction.split_whitespace().next())
            .map(str::to_ascii_lowercase)
    };
    let amo_ordinals = by_ordinal
        .iter()
        .filter_map(|(ordinal, accesses)| {
            (accesses.len() == 2
                && accesses
                    .iter()
                    .any(|access| access.byte_offset == z && !access.write)
                && accesses
                    .iter()
                    .any(|access| access.byte_offset == z && access.write)
                && mnemonic_at(*ordinal).as_deref() == Some("amoswap.w"))
            .then_some(*ordinal)
        })
        .collect::<Vec<_>>();
    let [amo_ordinal] = amo_ordinals.as_slice() else {
        return Err(fail("does not retain one paired AMOSWAP.W at Z"));
    };
    let plain_loads = by_ordinal
        .iter()
        .filter_map(|(ordinal, accesses)| {
            (accesses.len() == 1
                && !accesses[0].write
                && mnemonic_at(*ordinal).as_deref() == Some("lw"))
            .then_some((*ordinal, accesses[0].byte_offset))
        })
        .collect::<Vec<_>>();
    let z_loads = plain_loads
        .iter()
        .filter(|(_, offset)| *offset == z)
        .map(|(ordinal, _)| *ordinal)
        .collect::<Vec<_>>();
    let data_loads = plain_loads
        .iter()
        .filter(|(_, offset)| *offset == shared_data)
        .map(|(ordinal, _)| *ordinal)
        .collect::<Vec<_>>();
    let ([z_load], [data_load]) = (z_loads.as_slice(), data_loads.as_slice()) else {
        return Err(fail("does not retain one Z load and one dependent Data load"));
    };
    let z_fold = z_load
        .checked_add(1)
        .ok_or_else(|| fail("Z read-back ordinal overflows"))?;
    let data_address_add = data_load
        .checked_sub(1)
        .ok_or_else(|| fail("Data load has no preceding address fold"))?;
    if *amo_ordinal >= *z_load
        || *z_load >= *data_load
        || data_load.checked_add(1) != Some(outer_first)
        || mnemonic_at(z_fold).as_deref() != Some("xor")
        || mnemonic_at(data_address_add).as_deref() != Some("add")
    {
        return Err(fail("fixed AMOSWAP/readback order or address fold changed"));
    }
    let fixed_ordinals = [*amo_ordinal, *z_load, z_fold, data_address_add, *data_load];
    let fixed_window = fixed_ordinals
        .iter()
        .map(|ordinal| {
            manifest
                .get(*ordinal)
                .map(|instruction| normalize_s14_instruction(instruction))
                .ok_or_else(|| fail("fixed proof instruction is outside the sealed manifest"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut fixed_accesses = proof_accesses
        .iter()
        .map(|access| {
            (
                access.byte_offset - shared_data,
                access.width_bytes,
                access.write,
                access.poll,
                access.invariant,
                access.object_id.clone(),
            )
        })
        .collect::<Vec<_>>();
    fixed_accesses.sort_unstable();

    Ok(S14ControlAmoRelationEvidence {
        stage_contract,
        fixed_window,
        fixed_accesses,
        consumer_steps,
        random_linked_site_count,
    })
}

fn s14_control_amo_relations(
    record: &FragmentPlanRecord,
) -> Result<BTreeMap<u64, S14ControlAmoRelationEvidence>, FragmentValidationError> {
    let mut found_scene = false;
    let mut relations = BTreeMap::new();
    for fragment in &record.fragments {
        if fragment.kind != FragmentKind::OrderedShared || fragment.variant != "control-amo" {
            continue;
        }
        found_scene = true;
        let relation = s14_control_amo_relation_for_fragment(fragment)?;
        if relations.insert(fragment.instance_id, relation).is_some() {
            return Err(failure(format!(
                "S14 control-amo relation repeats instance id {}",
                fragment.instance_id
            )));
        }
    }
    if !found_scene || relations.is_empty() {
        return Err(failure(
            "request has no materialized S14 control-amo consumer relation",
        ));
    }
    Ok(relations)
}

/// Accept a recomposed S14 candidate only when full sealed validation
/// reconstructs the same fixed AMOSWAP/readback proof and logical consumer
/// contract, while retaining a prefix of the exact consumer chain. All S14
/// instances must keep their fixed relation and may only lose randomized
/// consumer sites; the failure-owning instance must strictly lose linked
/// sites. Both the legacy request-wide and replay-bound owner-local budget
/// reductions are supported. The Scene validator independently checks that
/// the first consumer reads the exact Data-load and AMO-old-value versions
/// and every later recurrence reads its predecessor version.
pub fn s14_control_amo_relation_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest =
        serde_json::from_str(&original.record.generator_request)
            .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest =
        serde_json::from_str(&candidate.record.generator_request)
            .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let request_contract_preserved = if let Some(reduction) =
        candidate_request.owner_random_body_reduction
    {
        let mut expected_request = original_request.clone();
        expected_request.owner_random_body_reduction = Some(reduction);
        let before_owner = original
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == owner_instance_id);
        let after_owner = candidate
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == owner_instance_id);
        reduction.shape == OwnerRandomBodyReductionShape::S14ControlAmo
            && reduction.owner_instance_id == owner_instance_id
            && original_request.owner_random_body_reduction.is_none()
            && original_request.rng_scheme.uses_isolated_v25_behavior()
            && expected_request == candidate_request
            && before_owner.is_some_and(|before| {
                before.kind == FragmentKind::OrderedShared
                    && before.variant == "control-amo"
                    && reduction.original_body_length == before.body_length
            })
            && after_owner.is_some_and(|after| {
                after.body_length == reduction.original_body_length
                    && reduction.body_length < reduction.original_body_length
            })
    } else {
        candidate_request.body_length_range.max < original_request.body_length_range.max
            && candidate_request.body_length_range.min <= candidate_request.body_length_range.max
            && {
                let mut candidate_with_original_budget = candidate_request.clone();
                candidate_with_original_budget.body_length_range = original_request.body_length_range;
                candidate_with_original_budget == original_request
            }
    };
    if !request_contract_preserved {
        return Ok(false);
    }
    let instance_identity = |program: &ComposedFragmentProgram| {
        program
            .record
            .fragments
            .iter()
            .map(|fragment| (fragment.instance_id, fragment.kind, fragment.variant.clone()))
            .collect::<Vec<_>>()
    };
    if instance_identity(original) != instance_identity(candidate) {
        return Ok(false);
    }
    let before = s14_control_amo_relations(&original.record)?;
    let after = s14_control_amo_relations(&candidate.record)?;
    if before.len() != after.len() {
        return Ok(false);
    }
    for (instance_id, old) in &before {
        let Some(new) = after.get(instance_id) else {
            return Ok(false);
        };
        if old.stage_contract != new.stage_contract
            || old.fixed_window != new.fixed_window
            || old.fixed_accesses != new.fixed_accesses
            || new.consumer_steps.is_empty()
            || new.consumer_steps.len() > old.consumer_steps.len()
            || !old.consumer_steps.starts_with(&new.consumer_steps)
            || new.random_linked_site_count > old.random_linked_site_count
        {
            return Ok(false);
        }
    }
    Ok(before
        .get(&owner_instance_id)
        .zip(after.get(&owner_instance_id))
        .is_some_and(|(old, new)| {
            old.random_linked_site_count > 0
                && new.random_linked_site_count < old.random_linked_site_count
        }))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct S10DataDependencyRelationEvidence {
    stage_contract: serde_json::Value,
    x_address: u64,
    y_address: u64,
    width_bytes: u8,
    fixed_sites: Vec<String>,
    x_load_sources: Vec<String>,
    producer_steps: Vec<(String, String)>,
    folds_and_store: Vec<String>,
    peer_y_read_from: String,
    consumers: Vec<(String, String, String)>,
    fixed_accesses: Vec<(u32, String, u64, u8, bool, bool, bool)>,
    random_body_site_count: usize,
    linked_random_body_site_count: usize,
}

fn s10_site_from_value(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
    traceable: &[Vec<String>; 2],
    value: &serde_json::Value,
) -> Result<(u32, usize, String), FragmentValidationError> {
    let fail = |reason: &str| {
        failure(format!(
            "S10 data-dependency-cycle instance {} {reason}",
            fragment.instance_id
        ))
    };
    let hart = value
        .get("hart_id")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .filter(|hart| *hart < 2)
        .ok_or_else(|| fail("has a malformed typed hart reference"))?;
    let ordinal = value
        .get("ordinal")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| fail("has a malformed typed instruction ordinal"))?;
    let instruction = traceable[hart]
        .get(ordinal)
        .ok_or_else(|| fail("has a typed site outside its sealed instruction stream"))?;
    Ok((hart as u32, ordinal, normalize_s14_instruction(instruction)))
}

fn s10_scene_relation_for_fragment(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
) -> Result<S10DataDependencyRelationEvidence, FragmentValidationError> {
    use riscv_instruction_types::{FragmentInstructionRole, FragmentKind};

    let fail = |reason: &str| {
        failure(format!(
            "S10 data-dependency-cycle instance {} {reason}",
            fragment.instance_id
        ))
    };
    if fragment.kind != FragmentKind::OrderedShared
        || fragment.variant != "data-dependency-cycle"
        || fragment.instruction_manifest.len() != 2
        || fragment.instruction_roles.len() != 2
        || fragment.seals.len() != 2
        || fragment.traceable_instructions.len() != 2
        || (0..2).any(|hart| {
            fragment.instruction_roles[hart].len() != fragment.traceable_instructions[hart]
                || fragment.seals[hart].end != fragment.traceable_instructions[hart]
                || traceable_fragment_manifest_instructions(fragment, hart)
                    .is_none_or(|instructions| {
                        instructions.len() != fragment.traceable_instructions[hart]
                    })
        })
    {
        return Err(fail("has incomplete paired sealed streams"));
    }
    let scene_json = fragment
        .scene_ir_json
        .as_deref()
        .ok_or_else(|| fail("has no persisted Scene/Slot evidence"))?;
    let scene: serde_json::Value = serde_json::from_str(scene_json)
        .map_err(|_| fail("has malformed persisted Scene/Slot evidence"))?;
    if scene
        .get("scene_ir_schema_version")
        .and_then(serde_json::Value::as_u64)
        .is_none_or(|version| version < 24)
    {
        return Err(fail("lacks schema-24 S10 typed relation evidence"));
    }
    let relation = scene
        .get("s10_data_dependency_cycle")
        .filter(|value| !value.is_null())
        .ok_or_else(|| fail("has no materialized typed dependency-cycle relation"))?;
    let traceable = [
        traceable_fragment_manifest_instructions(fragment, 0)
            .ok_or_else(|| fail("has no traceable H0 instruction manifest"))?,
        traceable_fragment_manifest_instructions(fragment, 1)
            .ok_or_else(|| fail("has no traceable H1 instruction manifest"))?,
    ];
    let ref_field = |name: &str| {
        let value = relation
            .get(name)
            .ok_or_else(|| fail("has an incomplete typed site relation"))?;
        s10_site_from_value(fragment, &traceable, value)
    };
    let ref_list = |name: &str| {
        relation
            .get(name)
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| fail("has a malformed typed site list"))?
            .iter()
            .map(|value| s10_site_from_value(fragment, &traceable, value))
            .collect::<Result<Vec<_>, _>>()
    };
    let slot_id = relation
        .get("slot_id")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| fail("has no typed relation slot id"))?;
    let x_address = relation
        .get("x_address")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| fail("has no typed X address"))?;
    let y_address = relation
        .get("y_address")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| fail("has no typed Y address"))?;
    let width_bytes = relation
        .get("width_bytes")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u8::try_from(value).ok())
        .ok_or_else(|| fail("has no typed access width"))?;
    if slot_id != "s10-data-dependency-cycle"
        || width_bytes != 4
        || y_address.checked_sub(x_address) != Some(8)
    {
        return Err(fail("has an unsupported address/width contract"));
    }

    let initial_x = ref_field("initial_x_store")?;
    let initial_y = ref_field("initial_y_store")?;
    let x_load = ref_field("h0_x_load")?;
    let x_load_sources = ref_list("h0_x_load_source_candidates")?;
    let producer = ref_list("h0_producer_steps")?;
    let producer_inputs = ref_list("h0_producer_input_versions")?;
    let zero_fold_input = ref_field("h0_zero_fold_input_version")?;
    let zero_fold = ref_field("h0_zero_fold")?;
    let one_fold = ref_field("h0_one_fold")?;
    let y_publication = ref_field("h0_y_publication")?;
    let peer_poll = ref_field("h1_successful_y_poll")?;
    let peer_read_from = ref_field("h1_y_poll_reads_from")?;
    let peer_fence = ref_field("h1_ordering_fence")?;
    let peer_x_publication = ref_field("h1_x_publication")?;
    let consumers = ref_list("h0_load_result_consumers")?;
    let consumer_inputs = ref_list("h0_load_result_consumer_input_versions")?;
    let consumer_writers = ref_list("h0_load_result_consumer_result_writers")?;
    let expected_fold_input = producer.last().cloned().unwrap_or_else(|| x_load.clone());
    if x_load_sources != vec![initial_x.clone(), peer_x_publication.clone()]
        || peer_read_from != y_publication
        || zero_fold_input != expected_fold_input
        || producer.len() != producer_inputs.len()
        || consumers.len() != consumer_inputs.len()
        || consumers.len() != consumer_writers.len()
    {
        return Err(fail("has malformed producer, consumer, or peer reads-from evidence"));
    }

    let random_role = |site: &(u32, usize, String)| {
        fragment.instruction_roles[site.0 as usize][site.1]
            == FragmentInstructionRole::RandomBody
    };
    let mut producer_steps = Vec::with_capacity(producer.len());
    for (index, (step, input)) in producer.iter().zip(&producer_inputs).enumerate() {
        let expected_input = if index == 0 { &x_load } else { &producer[index - 1] };
        if step.0 != 0 || input.0 != expected_input.0 || input.1 != expected_input.1
            || !random_role(step)
        {
            return Err(fail("has an invalid or non-RandomBody producer recurrence"));
        }
        producer_steps.push((step.2.clone(), input.2.clone()));
    }
    let mut consumer_steps = Vec::with_capacity(consumers.len());
    for (index, ((step, input), writer)) in consumers
        .iter()
        .zip(&consumer_inputs)
        .zip(&consumer_writers)
        .enumerate()
    {
        let expected_input = if index == 0 { &x_load } else { &consumer_writers[index - 1] };
        if step.0 != 0
            || writer.0 != 0
            || input.0 != expected_input.0
            || input.1 != expected_input.1
            || !random_role(step)
            || !random_role(writer)
        {
            return Err(fail("has an invalid or non-RandomBody consumer recurrence"));
        }
        consumer_steps.push((step.2.clone(), input.2.clone(), writer.2.clone()));
    }
    if producer_steps.first().is_some_and(|step| step.1 != x_load.2)
        || consumer_steps.first().is_some_and(|step| step.1 != x_load.2)
    {
        return Err(fail("producer or consumer does not import the raced X-load value"));
    }

    let stages = scene
        .get("logical_stages")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has no logical-stage evidence"))?;
    let matching_stages = stages
        .iter()
        .filter(|stage| stage.get("id").and_then(serde_json::Value::as_str) == Some("s10-load-consumer"))
        .collect::<Vec<_>>();
    let [stage] = matching_stages.as_slice() else {
        return Err(fail("does not have one load-result consumer stage"));
    };
    let mut stage_contract = serde_json::Map::new();
    for key in ["id", "phase", "required_harts", "imports", "exports"] {
        let value = stage
            .get(key)
            .filter(|value| !value.is_null())
            .cloned()
            .ok_or_else(|| fail("has an incomplete load-result consumer stage contract"))?;
        stage_contract.insert(key.to_string(), value);
    }
    let fixed_sites = [initial_x, initial_y, x_load, peer_poll, peer_fence, peer_x_publication]
        .into_iter()
        .map(|site| site.2)
        .collect::<Vec<_>>();
    let folds_and_store = [zero_fold, one_fold, y_publication]
        .into_iter()
        .map(|site| site.2)
        .collect::<Vec<_>>();
    let peer_y_read_from = peer_read_from.2;
    let mut fixed_accesses = fragment
        .accesses
        .iter()
        .map(|access| {
            (
                access.hart_id,
                access.object_id.clone(),
                access.byte_offset,
                access.width_bytes,
                access.write,
                access.poll,
                access.invariant,
            )
        })
        .collect::<Vec<_>>();
    fixed_accesses.sort_unstable();
    let random_body_site_count = fragment
        .instruction_roles
        .iter()
        .flatten()
        .filter(|role| **role == FragmentInstructionRole::RandomBody)
        .count();
    Ok(S10DataDependencyRelationEvidence {
        stage_contract: serde_json::Value::Object(stage_contract),
        x_address,
        y_address,
        width_bytes,
        fixed_sites,
        x_load_sources: x_load_sources
            .into_iter()
            .map(|site| site.2)
            .collect(),
        producer_steps,
        folds_and_store,
        peer_y_read_from,
        consumers: consumer_steps,
        fixed_accesses,
        random_body_site_count,
        linked_random_body_site_count: producer.len() + consumers.len(),
    })
}

fn s10_data_dependency_relations(
    record: &FragmentPlanRecord,
) -> Result<BTreeMap<u64, S10DataDependencyRelationEvidence>, FragmentValidationError> {
    let mut found_scene = false;
    let mut relations = BTreeMap::new();
    for fragment in &record.fragments {
        if fragment.kind != FragmentKind::OrderedShared
            || fragment.variant != "data-dependency-cycle"
        {
            continue;
        }
        found_scene = true;
        let relation = s10_scene_relation_for_fragment(fragment)?;
        if relations.insert(fragment.instance_id, relation).is_some() {
            return Err(failure(format!(
                "S10 data-dependency relation repeats instance id {}",
                fragment.instance_id
            )));
        }
    }
    if !found_scene || relations.is_empty() {
        return Err(failure(
            "request has no materialized S10 data-dependency relation",
        ));
    }
    Ok(relations)
}

/// Accept a recomposed S10 candidate only when its typed cross-hart relation
/// remains sealed and the owner loses linked RandomBody producer/consumer
/// sites. The producer and consumer recurrences may shorten only by retaining
/// exact prefixes; each originally nonempty producer chain must remain
/// nonempty. Folds, publication, peer reads-from, and source candidates stay
/// fixed. Older or malformed evidence fails closed.
pub fn s10_data_dependency_relation_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest =
        serde_json::from_str(&original.record.generator_request)
            .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest =
        serde_json::from_str(&candidate.record.generator_request)
            .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    if candidate_request.body_length_range.max >= original_request.body_length_range.max
        || candidate_request.body_length_range.min > candidate_request.body_length_range.max
    {
        return Ok(false);
    }
    let mut candidate_with_original_budget = candidate_request.clone();
    candidate_with_original_budget.body_length_range = original_request.body_length_range;
    if candidate_with_original_budget != original_request {
        return Ok(false);
    }
    let instance_identity = |program: &ComposedFragmentProgram| {
        program
            .record
            .fragments
            .iter()
            .map(|fragment| (fragment.instance_id, fragment.kind, fragment.variant.clone()))
            .collect::<Vec<_>>()
    };
    if instance_identity(original) != instance_identity(candidate) {
        return Ok(false);
    }
    let before = s10_data_dependency_relations(&original.record)?;
    let after = s10_data_dependency_relations(&candidate.record)?;
    if before.len() != after.len() {
        return Ok(false);
    }
    for (instance_id, old) in &before {
        let Some(new) = after.get(instance_id) else {
            return Ok(false);
        };
        let producer_prefix_preserved = old.producer_steps.starts_with(&new.producer_steps)
            && (old.producer_steps.is_empty() || !new.producer_steps.is_empty());
        if old.stage_contract != new.stage_contract
            || old.x_address != new.x_address
            || old.y_address != new.y_address
            || old.width_bytes != new.width_bytes
            || old.fixed_sites != new.fixed_sites
            || old.x_load_sources != new.x_load_sources
            || !producer_prefix_preserved
            || old.folds_and_store != new.folds_and_store
            || old.peer_y_read_from != new.peer_y_read_from
            || old.fixed_accesses != new.fixed_accesses
            || !old.consumers.starts_with(&new.consumers)
            || new.random_body_site_count > old.random_body_site_count
            || new.linked_random_body_site_count > old.linked_random_body_site_count
        {
            return Ok(false);
        }
    }
    Ok(before
        .get(&owner_instance_id)
        .zip(after.get(&owner_instance_id))
        .is_some_and(|(old, new)| {
            old.linked_random_body_site_count > 0
                && new.linked_random_body_site_count < old.linked_random_body_site_count
                && old.random_body_site_count > new.random_body_site_count
        }))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct S11ControlDependencyRelationEvidence {
    stage_contract: serde_json::Value,
    fixed_core: Vec<String>,
    fixed_accesses: Vec<(u64, u8, bool, bool, bool, String)>,
    peer_y_poll_reads: Vec<(u8, u64, String, String)>,
    producer_steps: Vec<Vec<String>>,
    store_payload_steps: Vec<Vec<String>>,
    load_result_steps: Vec<Vec<String>>,
    random_linked_site_count: usize,
}

fn s11_control_dependency_relation_for_fragment(
    fragment: &riscv_instruction_types::FragmentInstanceRecord,
) -> Result<S11ControlDependencyRelationEvidence, FragmentValidationError> {
    use riscv_instruction_types::FragmentInstructionRole as Role;

    let fail = |reason: &str| {
        failure(format!(
            "S11 control-dependency-cycle instance {} {reason}",
            fragment.instance_id
        ))
    };
    if fragment.kind != FragmentKind::OrderedShared
        || fragment.variant != "control-dependency-cycle"
        || fragment.instruction_manifest.len() != 2
        || fragment.instruction_roles.len() != 2
        || fragment.seals.len() != 2
        || fragment.traceable_instructions.len() != 2
        || (0..2).any(|hart| {
            fragment.instruction_roles[hart].len() != fragment.traceable_instructions[hart]
                || fragment.seals[hart].end != fragment.traceable_instructions[hart]
                || traceable_fragment_manifest_instructions(fragment, hart)
                    .is_none_or(|instructions| {
                        instructions.len() != fragment.traceable_instructions[hart]
                    })
        })
    {
        return Err(fail("has incomplete paired sealed streams"));
    }
    let scene_json = fragment
        .scene_ir_json
        .as_deref()
        .ok_or_else(|| fail("has no persisted Scene/Slot evidence"))?;
    let scene: serde_json::Value = serde_json::from_str(scene_json)
        .map_err(|_| fail("has malformed persisted Scene/Slot evidence"))?;
    if scene
        .get("scene_ir_schema_version")
        .and_then(serde_json::Value::as_u64)
        .is_none_or(|version| version < 22)
    {
        return Err(fail("lacks versioned logical-stage/emitter-span evidence"));
    }
    let traceable = [
        traceable_fragment_manifest_instructions(fragment, 0)
            .ok_or_else(|| fail("has no traceable H0 instruction manifest"))?,
        traceable_fragment_manifest_instructions(fragment, 1)
            .ok_or_else(|| fail("has no traceable H1 instruction manifest"))?,
    ];

    let logical_stages = scene
        .get("logical_stages")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has no logical stage list"))?;
    let matching_stages = logical_stages
        .iter()
        .filter(|stage| {
            stage.get("id").and_then(serde_json::Value::as_str)
                == Some("s11-load-consumer")
        })
        .collect::<Vec<_>>();
    let [stage] = matching_stages.as_slice() else {
        return Err(fail("does not have one unique load-result consumer stage"));
    };
    let required_harts = stage
        .get("required_harts")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has a malformed load-consumer hart contract"))?;
    let imports = stage
        .get("imports")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has a malformed load-consumer import contract"))?;
    let exports = stage
        .get("exports")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has a malformed load-consumer export contract"))?;
    if required_harts.len() != 1
        || required_harts[0].as_u64() != Some(0)
        || imports.len() != 1
        || imports[0].as_str() != Some("s11-raced-load-result")
        || exports.len() != 1
        || exports[0].as_str() != Some("s11-load-result-consumed")
    {
        return Err(fail("has changed load-consumer stage contract"));
    }
    let stage_emissions = stage
        .get("emissions")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has no load-consumer emission"))?;
    let [stage_emission] = stage_emissions.as_slice() else {
        return Err(fail("does not have exactly one load-consumer emission"));
    };
    if stage_emission
        .get("hart_id")
        .and_then(serde_json::Value::as_u64)
        != Some(0)
    {
        return Err(fail("load-consumer stage is not bound to H0"));
    }
    let emission_first = stage_emission
        .get("first_ordinal")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| fail("has an invalid load-consumer start ordinal"))?;
    let emission_end = stage_emission
        .get("end_ordinal")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| fail("has an invalid load-consumer end ordinal"))?;
    if emission_first > emission_end
        || emission_first < fragment.seals[0].body_start
        || emission_end > fragment.seals[0].body_end
    {
        return Err(fail("load-consumer stage is outside H0 BODY"));
    }
    let mut stage_contract = (*stage).clone();
    let Some(stage_contract_object) = stage_contract.as_object_mut() else {
        return Err(fail("load-consumer stage contract is not an object"));
    };
    stage_contract_object.remove("emissions");

    let emitter_spans = scene
        .get("emitter_spans")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| fail("has no stable emitter-span manifest"))?;
    let read_span = |span: &serde_json::Value| -> Result<(usize, usize), FragmentValidationError> {
        let first = span
            .get("first_ordinal")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| fail("has an invalid emitter-span start"))?;
        let end = span
            .get("end_ordinal")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| fail("has an invalid emitter-span end"))?;
        Ok((first, end))
    };
    let unique_span = |slot_id: &str| -> Result<&serde_json::Value, FragmentValidationError> {
        let matches = emitter_spans
            .iter()
            .filter(|span| {
                span.get("slot_id").and_then(serde_json::Value::as_str) == Some(slot_id)
            })
            .collect::<Vec<_>>();
        let [span] = matches.as_slice() else {
            return Err(fail("does not have one unique required emitter span"));
        };
        if span.get("hart_id").and_then(serde_json::Value::as_u64) != Some(0) {
            return Err(fail("required emitter span is not bound to H0"));
        }
        Ok(*span)
    };
    let producer_outer = unique_span("s11-control-dependency-producer")?;
    let payload_outer = unique_span("scene.ordered-shared.store-payload-consumer")?;
    let load_outer = unique_span("s11-load-consumer")?;
    let (producer_first, producer_end) = read_span(producer_outer)?;
    let (payload_first, payload_end) = read_span(payload_outer)?;
    let (load_first, load_end) = read_span(load_outer)?;
    if (load_first, load_end) != (emission_first, emission_end) {
        return Err(fail("logical load-consumer stage and named span disagree"));
    }

    let collect_chain = |outer_first: usize,
                         outer_end: usize,
                         step_id: &str|
     -> Result<Vec<Vec<String>>, FragmentValidationError> {
        let mut step_spans = emitter_spans
            .iter()
            .filter(|span| {
                span.get("slot_id").and_then(serde_json::Value::as_str) == Some(step_id)
            })
            .collect::<Vec<_>>();
        if step_spans.iter().any(|span| {
            span.get("hart_id").and_then(serde_json::Value::as_u64) != Some(0)
        }) {
            return Err(fail("random-chain step span is bound to the wrong hart"));
        }
        step_spans.sort_unstable_by_key(|span| {
            read_span(span)
                .map(|range| range.0)
                .unwrap_or(usize::MAX)
        });
        if outer_first == outer_end {
            if !step_spans.is_empty() {
                return Err(fail("empty random-chain span contains child steps"));
            }
            return Ok(Vec::new());
        }
        let mut cursor = outer_first;
        let mut steps = Vec::with_capacity(step_spans.len());
        for span in step_spans {
            let (first, end) = read_span(span)?;
            if first != cursor || end <= first || end > outer_end {
                return Err(fail("random-chain steps are empty, gapped, overlapping, or out of range"));
            }
            let random_count = span
                .get("random_body_instruction_count")
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| usize::try_from(value).ok())
                .ok_or_else(|| fail("has an invalid random-chain site count"))?;
            let required_count = span
                .get("required_step_instruction_count")
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| usize::try_from(value).ok())
                .ok_or_else(|| fail("has an invalid fixed-chain site count"))?;
            if random_count != end - first
                || required_count != 0
                || fragment.instruction_roles[0][first..end]
                    .iter()
                    .any(|role| *role != Role::RandomBody)
            {
                return Err(fail("random-chain step contains a non-RandomBody instruction"));
            }
            steps.push(
                traceable[0][first..end]
                    .iter()
                    .map(|instruction| normalize_s14_instruction(instruction))
                    .collect(),
            );
            cursor = end;
        }
        if cursor != outer_end || steps.is_empty() {
            return Err(fail("random-chain steps do not exactly cover their emitter span"));
        }
        Ok(steps)
    };
    let producer_steps = collect_chain(
        producer_first,
        producer_end,
        "s11-control-dependency-producer-step",
    )?;
    let store_payload_steps = collect_chain(
        payload_first,
        payload_end,
        "scene.ordered-shared.store-payload-consumer.step",
    )?;
    let load_result_steps = collect_chain(
        load_first,
        load_end,
        "scene.ordered-shared.load-consumer.step",
    )?;
    let step_sites = |steps: &[Vec<String>]| {
        steps
            .iter()
            .map(Vec::len)
            .try_fold(0usize, usize::checked_add)
    };
    let producer_count = step_sites(&producer_steps)
        .ok_or_else(|| fail("producer linked-site count overflows"))?;
    let payload_count = step_sites(&store_payload_steps)
        .ok_or_else(|| fail("store-consumer linked-site count overflows"))?;
    let load_count = step_sites(&load_result_steps)
        .ok_or_else(|| fail("load-consumer linked-site count overflows"))?;
    let random_linked_site_count = producer_count
        .checked_add(payload_count)
        .and_then(|count| count.checked_add(load_count))
        .ok_or_else(|| fail("S11 linked-site count overflows"))?;

    let seal = &fragment.seals[0];
    let x = fragment.shared_rw_base;
    let y = x
        .checked_add(8)
        .ok_or_else(|| fail("fixed Y address overflows"))?;
    let body_accesses = fragment
        .accesses
        .iter()
        .filter(|access| {
            access.hart_id == 0
                && access.traceable_ordinal >= seal.body_start
                && access.traceable_ordinal < seal.body_end
                && !access.poll
                && !access.invariant
        })
        .collect::<Vec<_>>();
    let x_loads = body_accesses
        .iter()
        .filter(|access| {
            !access.write && access.byte_offset == x && access.width_bytes == 4
        })
        .collect::<Vec<_>>();
    let y_stores = body_accesses
        .iter()
        .filter(|access| {
            access.write && access.byte_offset == y && access.width_bytes == 4
        })
        .collect::<Vec<_>>();
    if body_accesses.len() != 3 || x_loads.len() != 1 || y_stores.len() != 2 {
        return Err(fail(
            "does not retain exactly one fixed X load and both fixed Y publication stores",
        ));
    }
    let x_load = x_loads[0].traceable_ordinal;
    let mut y_store_ordinals = y_stores
        .iter()
        .map(|access| access.traceable_ordinal)
        .collect::<Vec<_>>();
    y_store_ordinals.sort_unstable();
    let [fallthrough_store, nonzero_store] = y_store_ordinals.as_slice() else {
        return Err(fail("does not reconstruct two distinct Y store ordinals"));
    };
    let branch = producer_end;
    let join_jump = fallthrough_store
        .checked_add(1)
        .ok_or_else(|| fail("fall-through store ordinal overflows"))?;
    if producer_first != x_load + 1
        || branch.checked_add(1) != Some(*fallthrough_store)
        || join_jump.checked_add(1) != Some(*nonzero_store)
        || nonzero_store.checked_add(1) != Some(payload_first)
        || payload_end != load_first
        || x_load >= branch
        || branch >= *fallthrough_store
        || fallthrough_store >= nonzero_store
    {
        return Err(fail(
            "producer, diamond arms, join, and consumers changed order or are incomplete",
        ));
    }
    let mnemonic_at = |hart: usize, ordinal: usize| -> Option<String> {
        traceable
            .get(hart)?
            .get(ordinal)?
            .split_whitespace()
            .next()
            .map(str::to_ascii_lowercase)
    };
    if mnemonic_at(0, x_load).as_deref() != Some("lw")
        || mnemonic_at(0, branch).as_deref() != Some("bnez")
        || mnemonic_at(0, *fallthrough_store).as_deref() != Some("sw")
        || mnemonic_at(0, join_jump).as_deref() != Some("j")
        || mnemonic_at(0, *nonzero_store).as_deref() != Some("sw")
    {
        return Err(fail("fixed core is not a load-fed BNEZ two-arm store diamond"));
    }
    let branch_text = &traceable[0][branch];
    let branch_operands = branch_text
        .split_once(char::is_whitespace)
        .map(|(_, operands)| operands.split(',').map(str::trim).collect::<Vec<_>>())
        .ok_or_else(|| fail("fixed branch has no direct target operand"))?;
    if branch_operands.len() != 2 || branch_operands[1].is_empty() {
        return Err(fail("fixed branch does not have exactly one condition and target"));
    }
    let jump_text = &traceable[0][join_jump];
    let jump_operands = jump_text
        .split_once(char::is_whitespace)
        .map(|(_, operands)| operands.split(',').map(str::trim).collect::<Vec<_>>())
        .ok_or_else(|| fail("fixed fall-through path has no direct join jump"))?;
    if jump_operands.len() != 1 || jump_operands[0].is_empty() {
        return Err(fail("fixed join jump does not have exactly one direct target"));
    }
    let raw_manifest = &fragment.instruction_manifest[0];
    let resolve_source_label = |target: &str| -> Result<usize, FragmentValidationError> {
        let matching_labels = raw_manifest
            .iter()
            .enumerate()
            .filter(|(_, line)| line.trim() == format!("{target}:"))
            .collect::<Vec<_>>();
        let [(label_line, _)] = matching_labels.as_slice() else {
            return Err(fail("fixed control-flow target label is missing or ambiguous"));
        };
        Ok(raw_manifest[..*label_line]
            .iter()
            .filter(|line| {
                let trimmed = line.trim();
                !trimmed.is_empty()
                    && !trimmed.starts_with('.')
                    && !trimmed.ends_with(':')
                    && !trimmed.starts_with('#')
                    && !trimmed.starts_with("//")
                    && !trimmed.starts_with(';')
            })
            .count())
    };
    let branch_target = resolve_source_label(branch_operands[1])?;
    let join_target = resolve_source_label(jump_operands[0])?;
    if branch_target != *nonzero_store
        || join_target != payload_first
        || branch_operands[1] == jump_operands[0]
        || normalize_s14_instruction(&traceable[0][*fallthrough_store])
            != normalize_s14_instruction(&traceable[0][*nonzero_store])
    {
        return Err(fail(
            "BNEZ must target the alternate Y store while the fall-through J skips it to the consumer join",
        ));
    }

    let h1_y_polls = fragment
        .polls
        .iter()
        .filter(|poll| poll.hart_id == 1 && poll.byte_offset == y)
        .collect::<Vec<_>>();
    if h1_y_polls.is_empty()
        || h1_y_polls
            .iter()
            .any(|poll| poll.width_bytes != 4 || poll.published_value != 1)
    {
        return Err(fail("has no fixed H1 word readback of the published Y value"));
    }
    let peer_y_poll_reads = h1_y_polls
        .iter()
        .map(|poll| {
            let load = traceable[1]
                .get(poll.load_ordinal)
                .map(|instruction| normalize_s14_instruction(instruction))
                .ok_or_else(|| fail("H1 Y poll load is outside the sealed stream"))?;
            let branch = traceable[1]
                .get(poll.branch_ordinal)
                .map(|instruction| normalize_s14_instruction(instruction))
                .ok_or_else(|| fail("H1 Y poll branch is outside the sealed stream"))?;
            Ok((
                poll.width_bytes,
                poll.published_value,
                load,
                branch,
            ))
        })
        .collect::<Result<Vec<_>, FragmentValidationError>>()?;

    let fixed_core = vec![
        normalize_s14_instruction(&traceable[0][x_load]),
        normalize_s14_instruction(&traceable[0][branch]),
        normalize_s14_instruction(&traceable[0][*fallthrough_store]),
        normalize_s14_instruction(&traceable[0][join_jump]),
        normalize_s14_instruction(&traceable[0][*nonzero_store]),
    ];
    let mut fixed_accesses = body_accesses
        .iter()
        .map(|access| {
            (
                access.byte_offset - x,
                access.width_bytes,
                access.write,
                access.poll,
                access.invariant,
                access.object_id.clone(),
            )
        })
        .collect::<Vec<_>>();
    fixed_accesses.sort_unstable();
    Ok(S11ControlDependencyRelationEvidence {
        stage_contract,
        fixed_core,
        fixed_accesses,
        peer_y_poll_reads,
        producer_steps,
        store_payload_steps,
        load_result_steps,
        random_linked_site_count,
    })
}

fn s11_control_dependency_relations(
    record: &FragmentPlanRecord,
) -> Result<BTreeMap<u64, S11ControlDependencyRelationEvidence>, FragmentValidationError> {
    let mut found_scene = false;
    let mut relations = BTreeMap::new();
    for fragment in &record.fragments {
        if fragment.kind != FragmentKind::OrderedShared
            || fragment.variant != "control-dependency-cycle"
        {
            continue;
        }
        found_scene = true;
        let relation = s11_control_dependency_relation_for_fragment(fragment)?;
        if relations.insert(fragment.instance_id, relation).is_some() {
            return Err(failure(format!(
                "S11 control-dependency relation repeats instance id {}",
                fragment.instance_id
            )));
        }
    }
    if !found_scene || relations.is_empty() {
        return Err(failure(
            "request has no materialized S11 control-dependency relation",
        ));
    }
    Ok(relations)
}

/// Require a fully composed and revalidated S11 candidate to retain its exact
/// load -> BNEZ -> fall-through store -> join jump -> alternate store diamond,
/// H1 publication readback, logical load-consumer contract, and prefixes of
/// all sealed producer/consumer chains. The Scene validator independently
/// proves the branch's load-derived GPR version and payload/load consumer
/// version chains. This accepts either the legacy request-wide budget
/// reduction or a replay-bound owner-local S11 override. Every S11 owner may
/// only lose RandomBody sites; the failure-owning instance must strictly lose
/// some.
pub fn s11_control_dependency_relation_candidate_preserves(
    original: &ComposedFragmentProgram,
    candidate: &ComposedFragmentProgram,
    owner_instance_id: u64,
) -> Result<bool, FragmentValidationError> {
    let original_request: FragmentProgramRequest =
        serde_json::from_str(&original.record.generator_request)
            .map_err(|error| failure(format!("persisted original request is invalid: {error}")))?;
    let candidate_request: FragmentProgramRequest =
        serde_json::from_str(&candidate.record.generator_request)
            .map_err(|error| failure(format!("persisted candidate request is invalid: {error}")))?;
    validate_composed_program(original, &original_request)?;
    validate_composed_program(candidate, &candidate_request)?;
    let request_contract_preserved = if let Some(reduction) =
        candidate_request.owner_random_body_reduction
    {
        let mut expected_request = original_request.clone();
        expected_request.owner_random_body_reduction = Some(reduction);
        let before_owner = original
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == owner_instance_id);
        let after_owner = candidate
            .record
            .fragments
            .iter()
            .find(|fragment| fragment.instance_id == owner_instance_id);
        reduction.shape == OwnerRandomBodyReductionShape::S11ControlDependency
            && reduction.owner_instance_id == owner_instance_id
            && original_request.owner_random_body_reduction.is_none()
            && original_request.rng_scheme.uses_isolated_v21_or_later_behavior()
            && expected_request == candidate_request
            && before_owner.is_some_and(|before| {
                before.kind == FragmentKind::OrderedShared
                    && before.variant == "control-dependency-cycle"
                    && reduction.original_body_length == before.body_length
            })
            && after_owner.is_some_and(|after| {
                after.body_length == reduction.body_length
                    && after.body_length < reduction.original_body_length
            })
    } else {
        candidate_request.body_length_range.max < original_request.body_length_range.max
            && candidate_request.body_length_range.min <= candidate_request.body_length_range.max
            && {
                let mut candidate_with_original_budget = candidate_request.clone();
                candidate_with_original_budget.body_length_range = original_request.body_length_range;
                candidate_with_original_budget == original_request
            }
    };
    if !request_contract_preserved {
        return Ok(false);
    }
    let instance_identity = |program: &ComposedFragmentProgram| {
        program
            .record
            .fragments
            .iter()
            .map(|fragment| (fragment.instance_id, fragment.kind, fragment.variant.clone()))
            .collect::<Vec<_>>()
    };
    if instance_identity(original) != instance_identity(candidate) {
        return Ok(false);
    }
    let before = s11_control_dependency_relations(&original.record)?;
    let after = s11_control_dependency_relations(&candidate.record)?;
    if before.len() != after.len() {
        return Ok(false);
    }
    for (instance_id, old) in &before {
        let Some(new) = after.get(instance_id) else {
            return Ok(false);
        };
        let chain_prefix = |old: &[Vec<String>], new: &[Vec<String>]| {
            if old.is_empty() {
                new.is_empty()
            } else {
                !new.is_empty() && old.starts_with(new)
            }
        };
        if old.stage_contract != new.stage_contract
            || old.fixed_core != new.fixed_core
            || old.fixed_accesses != new.fixed_accesses
            || old.peer_y_poll_reads != new.peer_y_poll_reads
            || !chain_prefix(&old.producer_steps, &new.producer_steps)
            || !chain_prefix(&old.store_payload_steps, &new.store_payload_steps)
            || !chain_prefix(&old.load_result_steps, &new.load_result_steps)
            || new.random_linked_site_count > old.random_linked_site_count
        {
            return Ok(false);
        }
    }
    Ok(before
        .get(&owner_instance_id)
        .zip(after.get(&owner_instance_id))
        .is_some_and(|(old, new)| {
            old.random_linked_site_count > 0
                && new.random_linked_site_count < old.random_linked_site_count
        }))
}

#[derive(Debug)]
struct FocusedAluComponent {
    hart_id: u32,
    sites: BTreeSet<usize>,
    roles: BTreeSet<String>,
}

/// Recover the connected, same-hart Scene/Slot dataflow component containing
/// each concrete focused ALU site. The scene manifest is used only to locate
/// candidates; it is trusted only after the enclosing composed program has
/// passed deterministic replay validation.
fn focused_alu_components(
    program: &ComposedFragmentProgram,
    opcode: &str,
) -> Result<Vec<FocusedAluComponent>, FragmentValidationError> {
    let mut components = Vec::new();
    for fragment in &program.record.fragments {
        let Some(scene_json) = fragment.scene_ir_json.as_deref() else {
            continue;
        };
        let scene: serde_json::Value = serde_json::from_str(scene_json).map_err(|error| {
            failure(format!(
                "focused ALU Scene/Slot manifest is invalid for fragment {}: {error}",
                fragment.instance_id
            ))
        })?;
        let Some(raw_sites) = scene
            .get("dataflow_sites")
            .and_then(serde_json::Value::as_array)
        else {
            continue;
        };
        let mut sites = BTreeMap::<(u32, usize), &serde_json::Value>::new();
        let mut focused = Vec::new();
        for site in raw_sites {
            let (Some(hart_id), Some(ordinal), Some(mnemonic)) = (
                site.get("hart_id").and_then(serde_json::Value::as_u64),
                site.get("ordinal").and_then(serde_json::Value::as_u64),
                site.get("mnemonic").and_then(serde_json::Value::as_str),
            ) else {
                return Err(failure(format!(
                    "focused ALU Scene/Slot site is malformed in fragment {}",
                    fragment.instance_id
                )));
            };
            let key = (hart_id as u32, ordinal as usize);
            if sites.insert(key, site).is_some() {
                return Err(failure(format!(
                    "focused ALU Scene/Slot has duplicate site ({}, {}) in fragment {}",
                    key.0, key.1, fragment.instance_id
                )));
            }
            let has_focused_role = site
                .get("roles")
                .and_then(serde_json::Value::as_array)
                .is_some_and(|roles| {
                    roles
                        .iter()
                        .any(|role| role.as_str() == Some("FocusedTarget"))
                });
            if has_focused_role && mnemonic.eq_ignore_ascii_case(opcode) {
                focused.push(key);
            }
        }

        for target in focused {
            let mut pending = vec![target];
            let mut component_sites = BTreeSet::new();
            let mut roles = BTreeSet::new();
            while let Some((hart_id, ordinal)) = pending.pop() {
                if !component_sites.insert(ordinal) {
                    continue;
                }
                let Some(site) = sites.get(&(hart_id, ordinal)).copied() else {
                    return Err(failure(format!(
                        "focused ALU dependency references missing site ({hart_id}, {ordinal}) in fragment {}",
                        fragment.instance_id
                    )));
                };
                if let Some(raw_roles) = site.get("roles").and_then(serde_json::Value::as_array) {
                    for role in raw_roles.iter().filter_map(serde_json::Value::as_str) {
                        roles.insert(role.to_string());
                    }
                }
                if let Some(related) = site
                    .get("related_sites")
                    .and_then(serde_json::Value::as_array)
                {
                    for relation in related {
                        let (Some(related_hart), Some(related_ordinal)) = (
                            relation.get("hart_id").and_then(serde_json::Value::as_u64),
                            relation.get("ordinal").and_then(serde_json::Value::as_u64),
                        ) else {
                            return Err(failure(format!(
                                "focused ALU dependency edge is malformed in fragment {}",
                                fragment.instance_id
                            )));
                        };
                        if related_hart as u32 == hart_id {
                            pending.push((hart_id, related_ordinal as usize));
                        }
                    }
                }
            }
            components.push(FocusedAluComponent {
                hart_id: target.0,
                sites: component_sites,
                roles,
            });
        }
    }
    Ok(components)
}

fn verify_focused_component_contract(
    original: &[FocusedAluComponent],
    reduced: &[FocusedAluComponent],
) -> Result<bool, FragmentValidationError> {
    for original_component in original {
        let Some(reduced_component) = reduced
            .iter()
            .find(|component| component.hart_id == original_component.hart_id)
        else {
            return Ok(false);
        };
        for role in ["FocusedTarget", "Producer", "Consumer"] {
            if original_component.roles.contains(role) && !reduced_component.roles.contains(role) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// Try deleting complete paired instances while preserving a caller-defined
/// failure predicate.
///
/// The original program is validated and evaluated first. The predicate must
/// return `true` for that program; otherwise reduction stops with
/// [`FragmentReductionError::OriginalDoesNotMatch`]. Thereafter at most
/// `max_candidate_attempts` reduced programs are passed to the predicate.
/// Candidates are produced exclusively through [`remove_fragment_instances`],
/// so the two hart streams, manifests, ordinals, control-word ownership and
/// resource contracts are rebuilt and validated together. A candidate is
/// retained only when the predicate returns `true`.
///
/// This performs bounded delta-debugging over whole instances. It does not
/// shrink instructions or random slots within an instance.
pub fn reduce_fragment_instances_preserving_failure<E, F>(
    program: &ComposedFragmentProgram,
    max_candidate_attempts: usize,
    mut failure_predicate: F,
) -> Result<FragmentReductionResult, FragmentReductionError<E>>
where
    F: FnMut(&ComposedFragmentProgram) -> Result<bool, E>,
{
    let empty = BTreeSet::new();
    let mut current =
        remove_fragment_instances(program, &empty).map_err(FragmentReductionError::Validation)?;
    if !failure_predicate(&current).map_err(FragmentReductionError::Predicate)? {
        return Err(FragmentReductionError::OriginalDoesNotMatch);
    }

    let original_ids: BTreeSet<u64> = current
        .record
        .fragments
        .iter()
        .map(|fragment| fragment.instance_id)
        .collect();
    let mut candidate_attempts = 0usize;
    let mut granularity = 2usize;

    while candidate_attempts < max_candidate_attempts {
        let instance_ids: Vec<u64> = current
            .record
            .fragments
            .iter()
            .map(|fragment| fragment.instance_id)
            .collect();
        let count = instance_ids.len();
        if count <= 1 {
            break;
        }
        granularity = granularity.clamp(2, count);
        let chunk_size = count.div_ceil(granularity);
        let mut reduced_this_round = false;

        for chunk in instance_ids.chunks(chunk_size) {
            if candidate_attempts >= max_candidate_attempts {
                break;
            }
            // remove_fragment_instances intentionally rejects removing every
            // instance. Such a candidate cannot preserve a runnable sealed
            // program, so it is not sent to the predicate.
            if chunk.len() == count {
                continue;
            }
            let remove: BTreeSet<u64> = chunk.iter().copied().collect();
            let candidate = remove_fragment_instances(&current, &remove)
                .map_err(FragmentReductionError::Validation)?;
            candidate_attempts += 1;
            if failure_predicate(&candidate).map_err(FragmentReductionError::Predicate)? {
                current = candidate;
                granularity = granularity.saturating_sub(1).max(2);
                reduced_this_round = true;
                break;
            }
        }

        if reduced_this_round {
            continue;
        }
        if granularity >= count {
            break;
        }
        granularity = granularity.saturating_mul(2).min(count);
    }

    let retained_ids: BTreeSet<u64> = current
        .record
        .fragments
        .iter()
        .map(|fragment| fragment.instance_id)
        .collect();
    let removed_instance_ids = original_ids.difference(&retained_ids).copied().collect();
    Ok(FragmentReductionResult {
        program: current,
        candidate_attempts,
        removed_instance_ids,
    })
}

fn failure(message: impl Into<String>) -> FragmentValidationError {
    FragmentValidationError::Request(message.into())
}

/// Remove every instance named in `instance_ids` and rebuild the joint program.
///
/// The data section, memory object, target instruction, deterministic cleanup
/// and `initial_data` are preserved verbatim, and the surviving instances keep
/// their `instance_id`, `seed` and one-shot control words. Only `order_index`,
/// `accesses[].fragment_index`, the per-hart `start_ordinals`, the `Pre`
/// comparison-effect ordinals and the derived hart programs are rebased. The
/// result is revalidated against the canonical manifest before it is returned.
pub fn remove_fragment_instances(
    program: &ComposedFragmentProgram,
    instance_ids: &BTreeSet<u64>,
) -> Result<ComposedFragmentProgram, FragmentValidationError> {
    let request: FragmentProgramRequest =
        serde_json::from_str(&program.record.generator_request)
            .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))?;
    validate_composed_program(program, &request)?;
    let record = &program.record;
    if program.harts.len() != 2 {
        return Err(failure(
            "a sealed fragment program must carry two hart streams",
        ));
    }
    if instance_ids.is_empty() {
        return Ok(program.clone());
    }
    let known: BTreeSet<u64> = record.fragments.iter().map(|f| f.instance_id).collect();
    for instance_id in instance_ids {
        if !known.contains(instance_id) {
            return Err(failure(format!(
                "fragment instance {instance_id} is not part of the composed program"
            )));
        }
    }
    let retained: Vec<usize> = (0..record.fragments.len())
        .filter(|index| !instance_ids.contains(&record.fragments[*index].instance_id))
        .collect();
    if retained.is_empty() {
        return Err(failure(
            "removing every fragment instance would leave no sealed program",
        ));
    }
    rebuild_instances(program, &retained)
}

/// Apply one common permutation to already sealed, validated instances.
///
/// `instance_order` must name every instance exactly once. INIT/BODY/DONE,
/// physical bindings, original control words and input bytes are preserved;
/// only the placement and per-hart logical ordinals change. Each permutation
/// is validated as its own final program, whose results may differ from those
/// of a different permutation.
pub fn permute_fragment_instances(
    program: &ComposedFragmentProgram,
    instance_order: &[u64],
) -> Result<ComposedFragmentProgram, FragmentValidationError> {
    let request: FragmentProgramRequest =
        serde_json::from_str(&program.record.generator_request)
            .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))?;
    validate_composed_program(program, &request)?;
    let indices: std::collections::BTreeMap<_, _> = program
        .record
        .fragments
        .iter()
        .enumerate()
        .map(|(index, fragment)| (fragment.instance_id, index))
        .collect();
    let unique: BTreeSet<_> = instance_order.iter().copied().collect();
    if instance_order.len() != indices.len() || unique.len() != indices.len() {
        return Err(failure(
            "a common permutation must contain every instance exactly once",
        ));
    }
    let order: Result<Vec<_>, _> = instance_order
        .iter()
        .map(|id| {
            indices.get(id).copied().ok_or_else(|| {
                failure(format!(
                    "fragment instance {id} is not part of the composed program"
                ))
            })
        })
        .collect();
    rebuild_instances(program, &order?)
}

fn rebuild_instances(
    program: &ComposedFragmentProgram,
    retained: &[usize],
) -> Result<ComposedFragmentProgram, FragmentValidationError> {
    let record = &program.record;

    // Each instance's raw block is the contiguous slice of the hart stream its
    // manifest length describes. Whatever follows the last instance is the
    // shared data section and is carried over unchanged; on hart 1 that suffix
    // is empty, because only one hart emits the image.
    let mut code: Vec<[Vec<RiscvInstruction>; 2]> =
        vec![std::array::from_fn(|_| Vec::new()); record.fragments.len()];
    let mut data_section: Vec<Vec<RiscvInstruction>> = vec![Vec::new(); 2];
    for hart in 0..2 {
        let stream = &program.harts[hart].pre_instructions;
        let mut offset = 0usize;
        for (index, fragment) in record.fragments.iter().enumerate() {
            let length = fragment.instruction_manifest[hart].len();
            let end = offset
                .checked_add(length)
                .ok_or_else(|| failure("fragment manifest length overflow"))?;
            let slice = stream.get(offset..end).ok_or_else(|| {
                failure("the composed stream does not contain the declared instance manifest")
            })?;
            code[index][hart] = slice.to_vec();
            offset = end;
        }
        data_section[hart] = stream[offset..]
            .iter()
            .filter(|instruction| {
                !matches!(
                    instruction,
                    RiscvInstruction::Pseudo(
                        riscv_instruction_types::PseudoInstruction::FragmentCodeArtifact { .. }
                    )
                )
            })
            .cloned()
            .collect();
    }

    let mut fragments = Vec::with_capacity(retained.len());
    let mut starts = [0usize; 2];
    for (order_index, &old_index) in retained.iter().enumerate() {
        let mut fragment = record.fragments[old_index].clone();
        fragment.order_index = order_index;
        fragment.start_ordinals = starts.to_vec();
        for access in &mut fragment.accesses {
            access.fragment_index = order_index;
        }
        for hart in 0..2 {
            starts[hart] = starts[hart]
                .checked_add(fragment.traceable_instructions[hart])
                .ok_or_else(|| failure("instruction ordinal overflow"))?;
        }
        fragments.push(fragment);
    }

    // The surviving ordinal windows, used to rebase the `Pre` effects that
    // belong to retained instances; effects of removed instances are dropped.
    let mut windows: [Vec<(usize, usize, usize)>; 2] = [Vec::new(), Vec::new()];
    for (order_index, &old_index) in retained.iter().enumerate() {
        let old = &record.fragments[old_index];
        for hart in 0..2 {
            windows[hart].push((
                old.start_ordinals[hart],
                old.start_ordinals[hart] + old.traceable_instructions[hart],
                fragments[order_index].start_ordinals[hart],
            ));
        }
    }

    let mut comparison_effects = Vec::with_capacity(program.comparison_effects.len());
    // Effect order follows the new common permutation, independently of the
    // old program's effect-vector order. Rebasing numbers alone would leave a
    // valid reordering with an invalid comparison manifest.
    for order_index in 0..retained.len() {
        for hart in 0..2 {
            let (start, end, rebased) = windows[hart][order_index];
            for effect in program.comparison_effects.iter().filter(|effect| {
                effect.location.phase == MultihartSequenceEffectPhase::Pre
                    && effect.location.hart_id as usize == hart
                    && (start..end).contains(&effect.location.traceable_ordinal)
            }) {
                let mut retained_effect = effect.clone();
                retained_effect.location.traceable_ordinal =
                    rebased + effect.location.traceable_ordinal - start;
                comparison_effects.push(retained_effect);
            }
        }
    }
    // The completion witness and deterministic cleanup are outside instances.
    comparison_effects.extend(
        program
            .comparison_effects
            .iter()
            .filter(|effect| effect.location.phase != MultihartSequenceEffectPhase::Pre)
            .cloned(),
    );

    let mut harts = Vec::with_capacity(2);
    for hart in 0..2 {
        let mut pre_instructions = Vec::new();
        for &old_index in retained {
            pre_instructions.extend(code[old_index][hart].iter().cloned());
        }
        pre_instructions.extend(data_section[hart].iter().cloned());
        if hart == 0 {
            append_system_code_artifacts(&fragments, &mut pre_instructions);
        }
        harts.push(HartStream {
            pre_instructions,
            instruction: program.harts[hart].instruction.clone(),
            post_instructions: program.harts[hart].post_instructions.clone(),
        });
    }
    let traceable_counts = harts
        .iter()
        .map(|stream| {
            stream
                .pre_instructions
                .iter()
                .chain(std::iter::once(&stream.instruction))
                .chain(stream.post_instructions.iter())
                .filter(|instruction| super::is_traceable(instruction))
                .count()
        })
        .collect();

    let mut new_record: FragmentPlanRecord = record.clone();
    new_record.fragments = fragments;
    new_record.hart_programs = harts.iter().map(hart_program_record).collect();
    new_record.comparison_effects = comparison_effects.clone();

    let reduced = ComposedFragmentProgram {
        harts,
        traceable_counts,
        data: program.data.clone(),
        comparison_effects,
        record: new_record,
    };
    let request: FragmentProgramRequest =
        serde_json::from_str(&reduced.record.generator_request)
            .map_err(|error| failure(format!("persisted fragment request is invalid: {error}")))?;
    validate_composed_program(&reduced, &request)?;
    Ok(reduced)
}
