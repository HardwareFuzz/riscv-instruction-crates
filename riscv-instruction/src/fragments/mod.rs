//! Paired-fragment multi-hart test input generation.
//!
//! The generator builds complete INIT/READY/BODY/DONE instances for both
//! harts, validates their typed effects and protected skeletons, and jointly
//! permutes them. Data windows may be reused after DONE; every control word
//! remains exclusive to one instance for the entire program.
//!
//! The guarantee is narrower than "the program is deterministic" and stronger
//! than "the final memory matches": for one already-generated program, the
//! per-hart ordinary register writes, memory writes and comparable instruction
//! sequence are fixed across legal completed executions under the admitted
//! ISA, platform and observation contracts. Declared polls and constrained
//! LR/SC loops may repeat different numbers of times; their variable register
//! values are confined to permanent TEMP destinations, and successful SC
//! memory writes remain comparable. This is a generated-shape contract, not a
//! machine-checked memory-model proof of arbitrary instruction sequences.
//!
//! Nothing here computes a target instruction's numeric result. Every value is
//! produced by the guest and compared by the differential runner.

mod composer;
mod coverage;
mod coverage_scheduler;
mod effect;
mod emitter;
mod kinds;
mod profile;
mod reduce;
mod resource;
mod rng;
mod scenarios;
mod scenario_slots;
mod scene_ir;
mod spec;
mod symbolic;
mod validate;

pub use composer::{
    ComposedFragmentProgram, FragmentEffectIndex, FragmentMnemonicCoverage, HartStream,
    compose_fragment_program, fragment_source_mnemonic_coverage, machine_instruction_upper_bound,
};
pub use coverage::{
    FragmentCatalogScene, FragmentCoverageReport, FragmentDataflowRelationCoverage,
    FragmentDataflowRelationPairCount, FragmentDataflowRoleCoverage, FragmentDataflowRoleSiteCount,
    FragmentEmissionCostCoverage, FragmentHartEmissionCost, FragmentInstanceEmissionCost,
    FragmentInstructionCoverage, FragmentInstructionGenerationCatalog,
    FragmentInstructionGenerationCatalogEntry, FragmentKnownImageLoadbackConsumerCoverage,
    FragmentKnownImageLoadbackConsumerHartCoverage, FragmentKnownImageLoadbackConsumerStatus,
    FragmentRegisterWriteAfterWriteHartCoverage, FragmentRegisterWriteAfterWriteTargetCoverage,
    FragmentRoleSiteCost, FragmentShapeCoverage, FragmentTargetFamilyCoverage, FragmentTargetMnemonicCoverage,
    FragmentTargetSlotCoverage, FragmentWidthStateTransitionHartCoverage,
    FragmentWidthStateTransitionTargetCoverage, InstructionConstructionStatusCount,
    InstructionCoverageExtensionVersion, InstructionExtensionCoverage, InstructionFamilyCoverage,
    InstructionPolicyEmissionCount, InstructionRandomSlotEligibility, InstructionRandomSlotFamily,
    InstructionSceneConstructionCoverage, InstructionSceneConstructionStatus,
    ScheduledTargetCoverage, TargetHartSiteCount,
};
pub use crate::instruction_policy::{
    InstructionPolicyCsrAccessPolicy, InstructionPolicyCsrAccessStatus,
    InstructionPolicyCsrTargetPolicy, InstructionPolicyCsrTargetStatus,
    InstructionPolicyCsrTargetStatusCount,
};
pub use coverage_scheduler::{
    FragmentCoverageScheduler, FragmentCoverageSchedulerState, FragmentCoverageSnapshot,
    FragmentCoverageTarget, MAX_TARGET_FAILURE_PENALTY, ScheduledFragmentBatch,
    ScheduledFragmentDeferralReason, ScheduledFragmentGenerationFailure,
    ScheduledFragmentGenerationReport, ScheduledFragmentGoalDeferral, ScheduledFragmentProgram,
    ScheduledFragmentRequest,
};
pub use effect::{EntryRequirements, FragmentEffects, PairFragment, PollSite};
pub use emitter::{
    DATA_SYMBOL, FragmentRegisters, HartEmitter, LocalAccess, LocalEffect, SceneEmissionSpan,
    SyncKind, SyncPoint,
};
pub use kinds::system::{
    code_patch_version_instructions, code_patch_version_instructions_for_size,
    random_code_patch_fallback_reason, randomized_code_patch_version_instructions,
};
pub use kinds::{
    FragmentBuildContext, VariantShape, build_fragment, fragment_kinds_for_request,
    selectable_variants, selectable_variants_for_request, variant_has_alu_slot, variant_shapes,
    variants_for_kind,
};
pub use profile::{
    FragmentCodeEncoding, FragmentCodeSlotProfile, FragmentExecutionProfile,
    FragmentExpectedTrapProfile, FragmentPrivilege, FragmentStaticAliasProfile,
    FragmentSv39Profile, FragmentSystemProfile,
};
pub use reduce::{
    FragmentB3RuntimeInitInvariantReductionResult,
    FragmentAluChainReductionResult, FragmentB4RoundtripRelationReductionResult,
    FragmentB1AddressLateReductionResult,
    FragmentBodyBudgetReductionResult, FragmentOwnerRandomBodyReductionResult,
    FragmentSharedTableReadReductionResult,
    FragmentReductionError, FragmentReductionResult,
    FragmentS13Ppo12ReductionResult, FragmentS18LeafPteReductionResult,
    FragmentS19ExpectedFaultReductionResult, FragmentS20CmoRelationReductionResult,
    FragmentS06FalseSharingReductionResult,
    FragmentS07KnownImageReductionResult,
    FragmentS01ByteLaneReductionResult, FragmentS02StoreMergeReductionResult,
    FragmentS03ForwardingGuardReductionResult,
    FragmentS15LrscAuxiliaryReductionResult, FragmentS16CasRelationReductionResult,
    FragmentS15LrscRetryReductionResult,
    FragmentS05AccessReductionResult,
    FragmentS21FpRoundingReductionResult,
    FragmentB3StableUpdateConsumerReductionResult,
    FragmentS22VectorFrozenConsumerReductionResult,
    FragmentB1PrivateMemoryMixReductionResult,
    FragmentS04StaticAliasReductionResult,
    b4_roundtrip_relation_candidate_preserves,
    permute_fragment_instances,
    reduce_b4_roundtrip_relation_preserving_failure,
    reduce_focused_alu_chain_preserving_failure,
    reduce_fragment_body_budget_preserving_failure,
    reduce_owner_random_body_preserving_failure,
    owner_random_body_candidate_preserves,
    reduce_shared_table_read_preserving_failure,
    shared_table_read_candidate_preserves,
    shared_table_read_remap_ordinal,
    reduce_b1_private_memory_mix_preserving_failure,
    b1_private_memory_mix_candidate_preserves,
    reduce_fragment_instances_preserving_failure,
    reduce_s16_cas_relation_preserving_failure,
    reduce_s18_leaf_pte_preserving_failure,
    reduce_s19_expected_fault_preserving_failure,
    reduce_s20_cmo_relation_preserving_failure,
    reduce_s07_known_image_iterations_preserving_failure,
    reduce_s01_byte_lane_preserving_failure,
    s01_byte_lane_candidate_preserves,
    reduce_s02_store_merge_preserving_failure,
    s02_store_merge_candidate_preserves,
    s02_store_merge_remap_ordinal,
    reduce_s03_forwarding_guard_preserving_failure,
    reduce_s05_access_iterations_preserving_failure,
    reduce_s04_static_alias_iterations_preserving_failure,
    s04_static_alias_candidate_preserves,
    s04_static_alias_remap_ordinal,
    reduce_s06_false_sharing_preserving_failure,
    reduce_b1_address_late_access_units_preserving_failure,
    b1_address_late_candidate_preserves,
    s03_forwarding_guard_candidate_preserves,
    s05_access_candidate_preserves,
    s06_false_sharing_candidate_preserves,
    s07_known_image_candidate_preserves,
    reduce_s21_fp_rounding_preserving_failure,
    s21_fp_rounding_candidate_preserves,
    reduce_s22_vector_frozen_consumer_preserving_failure,
    s22_vector_frozen_consumer_candidate_preserves,
    reduce_b3_runtime_init_invariant_preserving_failure,
    reduce_b3_stable_update_consumer_preserving_failure,
    b3_runtime_init_invariant_candidate_preserves,
    b3_stable_update_consumer_candidate_preserves,
    s20_cmo_relation_candidate_preserves,
    reduce_s13_ppo12_relation_preserving_failure,
    reduce_s15_lrsc_auxiliary_preserving_failure, remove_fragment_instances,
    reduce_s15_lrsc_retry_units_preserving_failure,
    s15_lrsc_retry_candidate_preserves,
    s08_warm_handoff_relation_candidate_preserves, s09_corr_relation_candidate_preserves,
    s10_data_dependency_relation_candidate_preserves,
    s11_control_dependency_relation_candidate_preserves,
    s12_ppo13_relation_candidate_preserves, s14_control_amo_relation_candidate_preserves,
    s15_lrsc_auxiliary_candidate_preserves,
    s18_leaf_pte_candidate_preserves,
    s19_expected_fault_candidate_preserves,
};
pub use resource::{
    ByteRange, ByteSet, ControlAllocator, FragmentMemoryRole,
    FragmentRegisterRole, FragmentResourceAliasPolicy, FragmentResourceAllocationError,
    FragmentResourceAllocator, FragmentResourceCheckpoint, FragmentResourceLeaseId,
    FragmentResourceTransaction, MemorySet, RegSet, ResourceCfg,
};
pub use rng::SplitMix64;
pub use scenarios::{FragmentScenario, available_scenarios};
pub use scenario_slots::{
    FragmentRandomSlotCategory, FragmentRandomSlotStatus, FragmentScenarioRandomSlotCoverage,
    FragmentScenarioEmitterSpanCoverage, FragmentScenarioSlotContract, FragmentScenarioSlotEffectFamily,
    FragmentScenarioSlotEnforcementStatus, FragmentScenarioSlotPolicyCoverage,
    FragmentScenarioSlotTrapPolicy, FragmentScenarioProtectedRelationship,
    emitted_slot_source_sites, registered_slot_categories,
    validate_handbook_scenario_shape_closure,
};
pub use scene_ir::{
    FragmentSceneAnnotation, FragmentSceneInstanceAnnotation, SceneBuilderCoreShape,
    SceneContractId, SceneDataflowRole, SceneDataflowSite, SceneEffectFamily, SceneEmitterSpanBinding,
    SceneExecutableSlotPlan, SceneFpFflagsChain, SceneFpFflagsHartRelation, SceneImportExport,
    SceneInstructionRef, SceneLogicalEmission, SceneLogicalMemoryObject,
    SceneLogicalMemoryPermission, SceneLogicalPhase, SceneLogicalStage,
    SceneLocalControlEdge, SceneLocalControlEdgeKind, SceneLocalIndirectCallCfg,
    SceneLocalIndirectCallHartCfg, SceneLocalCfgContract, SceneLocalCfgDominanceRequirement,
    SceneLocalCfgEdge, SceneLocalCfgEdgeKind, SceneLocalCfgMilestoneKind, SceneLocalCfgNode,
    SceneLocalCfgNodeRole, SceneBoundedLoopCapsule, SceneBoundedLoopHartCapsule,
    SceneBoundedLoopPcBindingKind,
    SceneMemoryDataflowHartRelation, SceneMemoryDataflowRelation, SceneMemoryReadByteSource,
    SceneMemoryRole, SceneNode, SceneNodeEmissionRange, SceneNodeKind, SceneObjectVersionAccess,
    SceneOrderedProtocolSlotPlan, SceneScenarioSlotEmissionBinding,
    SceneScenarioSlotEffectSite, SceneScenarioSlotRegisterExport,
    SceneScenarioSlotRegisterVersionAccess, SceneScenarioSlotRegisterVersionRef,
    SceneScenarioSlotTypedBinding, SceneS12Ppo13ZeroFold, ScenePrivateMemorySlotPlan,
    ScenePrivateMemorySlotSite,
    SceneRegisterWrite, SceneSlotBinding, SceneSlotCategory, SceneSlotContribution,
    SceneSlotContributionKind, SceneSlotPlacement, SceneSlotPolicy, SceneSlotSupport,
    SceneScenarioSlotGate, SceneScenarioSlotKind, SceneScenarioSlotPermission,
    SceneTargetFamily, SceneTargetSlot, SceneTerminationContract, SceneTrapContract,
    SceneVersionAccessKind, SceneVersionedObject, SceneWarmHandoffProducerPlan,
    SceneWarmHandoffProducerStage, SceneWidthStateTransition,
    SceneWidthStateTransitionHartRelation, fragment_scene_annotations, scene_instance_annotation,
    validate_fragment_scene_annotations,
};
pub use spec::{
    DataflowRelationGoal, FragmentCapabilities, FragmentLayout, FragmentProgramRequest,
    FragmentRandomization, FragmentRngScheme, FragmentSpec, InclusiveRange, LayoutPolicy,
    DEFAULT_FRAGMENT_COVERAGE_CANDIDATE_ATTEMPTS, MAX_FRAGMENT_CANDIDATE_ATTEMPTS,
    OwnerRandomBodyReductionOverride, OwnerRandomBodyReductionShape,
    B1AddressLateReductionOverride, B1PrivateMemoryMixReductionOverride,
    S06FalseSharingReductionOverride,
    S02StoreMergeReductionOverride, S07KnownImageReductionOverride,
    S05AccessReductionOverride, S05AccessReductionVariant,
    S04StaticAliasReductionOverride,
    S22VectorFrozenConsumerReductionOverride,
    S15LrscRetryReductionOverride,
    S20CmoRelationReductionOverride,
    interleaving_for_kind,
};
pub use symbolic::{AddressDomain, ScalarRange};
pub use validate::{
    FragmentValidationError, validate_composed_program, validate_fragment_program_manifest,
    validate_pair_fragment,
};

/// Return the request-supported integer ALU instructions that the current
/// sealed-slot emitter can bind as exact targets. This is narrower than
/// `request.alu_ops`, which also describes the broader randomized ALU domain;
/// the result is derived from the catalog operand/dataflow contract, any
/// currently admitted scene with an executable ALU slot, and this request's
/// actual ordinary register pool.
pub fn focusable_integer_alu_opcodes(request: &FragmentProgramRequest) -> Vec<String> {
    let admitted_shapes = selectable_variants_for_request(request);
    if admitted_shapes.is_empty() {
        return Vec::new();
    }

    let ordinary = request.registers.ordinary();
    request
        .alu_ops
        .iter()
        .filter(|mnemonic| {
            let Some(shape) = spec::focused_integer_alu_shape(mnemonic, request.xlen) else {
                return false;
            };
            let register_can_bind = |operand: &spec::FocusedRegisterOperand| {
                operand.restrictions.as_ref().is_none_or(|restrictions| {
                    ordinary
                        .iter()
                        .any(|register| restrictions.allows(i64::from(*register)))
                })
            };
            register_can_bind(&shape.destination)
                && shape.sources.iter().all(register_can_bind)
                && admitted_shapes.iter().any(|(kind, scene)| {
                    kinds::variant_has_alu_slot_unchecked(
                        request,
                        *kind,
                        scene.name,
                        mnemonic,
                        &admitted_shapes,
                    )
                })
        })
        .cloned()
        .collect()
}

/// Hard cap for each hart's generated multi-hart ASM stream, counting machine
/// instructions after assembler-expanded pseudos are included.
pub const MAX_ASM_INSTRUCTIONS_PER_PROGRAM: usize = 400;

use crate::RiscvInstruction;

/// Whether an instruction retires as one logical comparison point.
///
/// Executable pseudo instructions such as `li` and `la` own one source
/// ordinal even when the assembler expands them into several retiring machine
/// instructions. Labels, section directives and comments own no ordinal.
pub fn is_traceable(instruction: &RiscvInstruction) -> bool {
    let text = instruction.to_string();
    let text = text.trim();
    !text.is_empty()
        && !text.starts_with('.')
        && !text.ends_with(':')
        && !text.starts_with('#')
        && !text.starts_with("//")
        && !text.starts_with(';')
}

/// Generate a complete paired-fragment multi-hart program.
pub fn generate_fragment_program(
    request: &FragmentProgramRequest,
) -> Result<ComposedFragmentProgram, FragmentValidationError> {
    compose_fragment_program(request)
}
