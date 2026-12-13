//! Build complete instances before jointly permuting them.

use std::collections::BTreeMap;

use riscv_instruction_types::{
    AsmDecodeWithContext, FragmentAccessRecord, FragmentCandidateRejectionSummary,
    FragmentDynamicAccessRecord, FragmentHartProgramRecord, FragmentInstanceRecord, FragmentKind,
    FragmentPlanRecord, FragmentSharedAccess, IsaDecodeContext, MultihartAliasRelation,
    MultihartComparisonEffect, MultihartComparisonEffectLocation, MultihartComparisonEffectRecord,
    MultihartMemoryObject, MultihartMemoryOwnership, MultihartPmaDomain,
    MultihartSequenceEffectPhase, PseudoInstruction, XLen,
};

use crate::RiscvInstruction;
use serde::{Deserialize, Serialize};

use super::effect::PairFragment;
use super::emitter::DATA_SYMBOL;
use super::kinds::{
    CONTROL_WORD_STRIDE, FragmentBuildContext, VariantShape, build_fragment,
    selectable_variants_for_request,
};
use super::resource::{
    ByteRange, ControlAllocator, FragmentMemoryRole, FragmentRegisterRole,
    FragmentResourceAliasPolicy, FragmentResourceAllocator, ResourceCfg,
};
use super::rng::SplitMix64;
use super::spec::{
    DataflowRelationGoal, FragmentProgramRequest, FragmentRandomization, FragmentSpec, LayoutPolicy,
};
use super::validate::{
    FragmentValidationError, validate_composed_program, validate_pair_fragment_with_spec,
};

/// Count of emitted source mnemonics in one generated fragment variant.
///
/// These are static manifest counts, not retired-instruction coverage: closed
/// branches may leave one path unexecuted and assembler pseudos such as `li`
/// remain represented by their source mnemonic. The persisted instruction
/// manifest is the source of truth, so this summary can be rebuilt after a
/// common permutation or whole-instance reduction.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FragmentMnemonicCoverage {
    pub kind: FragmentKind,
    pub variant: String,
    pub hart_id: u32,
    pub mnemonic: String,
    pub emitted_count: usize,
    /// Source occurrences inside the sealed BODY range. This includes fixed
    /// scenario instructions as well as randomized BODY instructions; it is
    /// not an executed or retired count.
    #[serde(default)]
    pub body_source_count: usize,
    /// Source occurrences in INIT, READY, DONE, and any non-BODY shell code.
    /// Keeping this separate prevents protocol/setup instructions from
    /// inflating the apparent BODY opcode mix.
    #[serde(default)]
    pub outside_body_source_count: usize,
    /// Instructions embedded in a dynamic system code artifact. These are
    /// BODY work, but are stored separately from the static source stream.
    #[serde(default)]
    pub system_code_source_count: usize,
}

#[derive(Default)]
struct MnemonicCoverageCounts {
    emitted: usize,
    body: usize,
    outside_body: usize,
    system_code: usize,
}

const MAX_CANDIDATE_REJECTION_DETAILS: usize = 8;

#[derive(Default)]
struct CandidateRejectionLog {
    total_count: usize,
    details: Vec<String>,
}

impl CandidateRejectionLog {
    fn record(&mut self, detail: String) {
        self.total_count = self.total_count.saturating_add(1);
        if self.details.len() < MAX_CANDIDATE_REJECTION_DETAILS {
            self.details.push(detail);
        }
    }

    fn error_context(&self) -> String {
        if self.total_count == 0 {
            return String::new();
        }
        format!(
            "; {} optional candidate(s) were rejected (up to {} reasons): {}",
            self.total_count,
            MAX_CANDIDATE_REJECTION_DETAILS,
            self.details.join("; ")
        )
    }

    fn into_manifest(self) -> Option<FragmentCandidateRejectionSummary> {
        (self.total_count > 0).then_some(FragmentCandidateRejectionSummary {
            total_count: self.total_count,
            details: self.details,
        })
    }
}

/// Tentative state for one complete paired-fragment candidate. Control-word
/// allocation, resource binding, built instructions/abstract state, random
/// stream manifest, and per-hart code budget remain candidate-owned until the
/// single commit point. The accepted-instance vector is also the source for
/// later coverage reconstruction, so rejected work cannot reserve coverage.
/// Dropping this value on any rejection rolls back the outer reservations;
/// the emitter/context slot checkpoints independently roll back work inside
/// the candidate.
struct FragmentCandidateTransaction {
    control: ControlAllocator,
    resources: FragmentResourceAllocator,
    private_bases: Vec<u64>,
    staged: Option<(FragmentSpec, PairFragment, Vec<usize>)>,
}

/// All committed outer-composition state is kept behind one owner so callers
/// cannot advance the allocator, instruction budget, and accepted-instance
/// list through separate APIs.
struct CommittedFragmentState {
    control: ControlAllocator,
    resources: FragmentResourceAllocator,
    instruction_totals: Vec<usize>,
    instruction_budgets: Vec<usize>,
    instances: Vec<(FragmentSpec, PairFragment, Vec<u64>)>,
}

impl FragmentCandidateTransaction {
    fn new(
        control: ControlAllocator,
        resources: FragmentResourceAllocator,
        private_bases: Vec<u64>,
    ) -> Self {
        Self {
            control,
            resources,
            private_bases,
            staged: None,
        }
    }

    fn stage(
        &mut self,
        spec: FragmentSpec,
        fragment: PairFragment,
        instruction_counts: Vec<usize>,
    ) -> Result<(), FragmentValidationError> {
        if self.staged.is_some() || instruction_counts.len() != 2 {
            return Err(failure(
                "candidate transaction received duplicate or incomplete staged fragment state",
            ));
        }
        self.staged = Some((spec, fragment, instruction_counts));
        Ok(())
    }

    /// Commit the candidate's allocator, resource, code-budget and accepted
    /// instance/coverage source state together. All checks that can reject a
    /// candidate happen before this method; its shape checks are completed
    /// before mutating shared state.
    fn commit(
        self,
        committed: &mut CommittedFragmentState,
    ) -> Result<(), FragmentValidationError> {
        let (spec, fragment, instruction_counts) = self
            .staged
            .ok_or_else(|| failure("candidate transaction committed without a staged fragment"))?;
        if committed.instruction_totals.len() != instruction_counts.len()
            || committed.instruction_budgets.len() != instruction_counts.len()
        {
            return Err(failure(
                "candidate instruction budget does not match the committed hart count",
            ));
        }
        // Prepare every fallible part before changing the logical committed
        // state. In particular, a failed allocation for the accepted instance
        // must not leave the budget or one-shot control allocator advanced.
        let mut next_instruction_totals = Vec::new();
        next_instruction_totals
            .try_reserve_exact(committed.instruction_totals.len())
            .map_err(|error| {
                failure(format!("cannot reserve candidate instruction budget: {error}"))
            })?;
        for ((used, candidate), budget) in committed
            .instruction_totals
            .iter()
            .zip(&instruction_counts)
            .zip(&committed.instruction_budgets)
        {
            let next = used.checked_add(*candidate).ok_or_else(|| {
                failure("candidate instruction budget arithmetic overflowed")
            })?;
            if next > *budget {
                return Err(FragmentValidationError::CapabilityUnavailable(format!(
                    "candidate requires {next} instructions for a hart with budget {budget}"
                )));
            }
            next_instruction_totals.push(next);
        }
        committed
            .instances
            .try_reserve(1)
            .map_err(|error| failure(format!("cannot reserve accepted fragment slot: {error}")))?;

        // This is the sole outer commit point. All remaining operations are
        // infallible moves/assignments; the accepted PairFragment carries the
        // complete ResourceCfg and its random-stream/effect manifest.
        committed.control = self.control;
        committed.resources = self.resources;
        committed.instruction_totals = next_instruction_totals;
        committed.instances.push((spec, fragment, self.private_bases));
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct HartStream {
    pub pre_instructions: Vec<RiscvInstruction>,
    pub instruction: RiscvInstruction,
    pub post_instructions: Vec<RiscvInstruction>,
}

#[derive(Debug, Clone)]
pub struct ComposedFragmentProgram {
    pub harts: Vec<HartStream>,
    pub traceable_counts: Vec<usize>,
    pub data: Vec<u8>,
    pub comparison_effects: Vec<MultihartComparisonEffectRecord>,
    pub record: FragmentPlanRecord,
}

impl ComposedFragmentProgram {
    /// Summarize actual emitted source mnemonics by scenario and hart.
    ///
    /// This deliberately reads the persisted per-instance manifests rather
    /// than the generator's candidate list. Immediate-form substitutions and
    /// fixed protocol instructions are therefore reported under the mnemonic
    /// that is actually present in the generated assembly. Dynamic code
    /// versions are included under their execution hart as well.
    pub fn source_mnemonic_coverage(&self) -> Vec<FragmentMnemonicCoverage> {
        fragment_source_mnemonic_coverage(&self.record)
    }
}

/// Summarize source mnemonics directly from a persisted fragment plan.
///
/// The aggregate is stable under instance permutation, and drops removed
/// variants when passed a record rebuilt by the reducer. Counts describe
/// emitted source instructions, not runtime retirements or pseudo expansion.
pub fn fragment_source_mnemonic_coverage(
    record: &FragmentPlanRecord,
) -> Vec<FragmentMnemonicCoverage> {
    let mut counts = BTreeMap::<(FragmentKind, String, u32, String), MnemonicCoverageCounts>::new();
    for fragment in &record.fragments {
        for (hart, instructions) in fragment.instruction_manifest.iter().enumerate() {
            let seal = fragment.seals.get(hart);
            let mut traceable_ordinal = 0usize;
            for instruction in instructions {
                if let Some(mnemonic) = source_mnemonic(instruction) {
                    let coverage = counts
                        .entry((
                            fragment.kind,
                            fragment.variant.clone(),
                            hart as u32,
                            mnemonic,
                        ))
                        .or_default();
                    coverage.emitted += 1;
                    if seal.is_some_and(|seal| {
                        seal.body_start <= traceable_ordinal && traceable_ordinal < seal.body_end
                    }) {
                        coverage.body += 1;
                    } else {
                        coverage.outside_body += 1;
                    }
                    traceable_ordinal += 1;
                }
            }
        }
        if let Some(system) = &fragment.system {
            for version in &system.code_versions {
                for instruction in &version.instructions {
                    if let Some(mnemonic) = source_mnemonic(instruction) {
                        let coverage = counts
                            .entry((
                                fragment.kind,
                                fragment.variant.clone(),
                                version.execution_hart,
                                mnemonic,
                            ))
                            .or_default();
                        coverage.emitted += 1;
                        coverage.body += 1;
                        coverage.system_code += 1;
                    }
                }
            }
        }
    }
    counts
        .into_iter()
        .map(
            |((kind, variant, hart_id, mnemonic), coverage)| FragmentMnemonicCoverage {
                kind,
                variant,
                hart_id,
                mnemonic,
                emitted_count: coverage.emitted,
                body_source_count: coverage.body,
                outside_body_source_count: coverage.outside_body,
                system_code_source_count: coverage.system_code,
            },
        )
        .collect()
}

fn source_mnemonic(instruction: &str) -> Option<String> {
    let text = instruction.trim();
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

/// Conservative count of retiring machine instructions emitted for a source
/// instruction slice. Pseudo-instruction expansion is included, while labels,
/// assembler options and data-section directives contribute zero.
pub fn machine_instruction_upper_bound(instructions: &[RiscvInstruction], xlen: XLen) -> usize {
    instructions
        .iter()
        .map(|instruction| match instruction {
            RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate { immediate, .. }) => {
                li_instruction_upper_bound(immediate.as_i64(), xlen)
            }
            RiscvInstruction::Pseudo(
                PseudoInstruction::LoadAddress { .. }
                | PseudoInstruction::LoadLabelAddress { .. }
                | PseudoInstruction::Call { .. }
                | PseudoInstruction::Tail { .. },
            ) => 2,
            RiscvInstruction::Pseudo(PseudoInstruction::FragmentCodeArtifact {
                instructions,
                ..
            }) => instructions.len(),
            RiscvInstruction::Pseudo(
                PseudoInstruction::Label { .. }
                | PseudoInstruction::OptionPush
                | PseudoInstruction::OptionPop
                | PseudoInstruction::OptionRvc
                | PseudoInstruction::OptionNoRvc
                | PseudoInstruction::OptionNoRelax
                | PseudoInstruction::PushSyncDataSection
                | PseudoInstruction::PushJvtSection
                | PseudoInstruction::PopSection
                | PseudoInstruction::MultihartExecutionProgressBound { .. }
                | PseudoInstruction::Align { .. }
                | PseudoInstruction::ZeroFill { .. }
                | PseudoInstruction::SymbolAddress { .. }
                | PseudoInstruction::LiteralBytes { .. },
            ) => 0,
            // Every typed instruction and every remaining executable pseudo
            // has one source operation whose expansion is a single machine
            // instruction (for example branches, moves, nops and jumps).
            _ => 1,
        })
        .sum()
}

/// GNU/LLVM `li` expansion uses signed 12-bit chunks. This recursive upper
/// bound follows that construction without depending on assembler relaxation
/// or compressed-instruction choices.
fn li_instruction_upper_bound(value: i64, xlen: XLen) -> usize {
    if (-2048..=2047).contains(&value) {
        return 1;
    }
    if xlen == XLen::X32 || i32::try_from(value).is_ok() {
        let low = sign_extend_12(value);
        return 1 + usize::from(low != 0);
    }

    let low = sign_extend_12(value);
    let upper = ((i128::from(value) - i128::from(low)) >> 12) as i64;
    li_instruction_upper_bound(upper, XLen::X64) + 1 + usize::from(low != 0)
}

fn sign_extend_12(value: i64) -> i64 {
    let low = (value as u64) & 0x0fff;
    if low & 0x0800 != 0 {
        low as i64 - 0x1000
    } else {
        low as i64
    }
}

fn failure(message: impl Into<String>) -> FragmentValidationError {
    FragmentValidationError::Request(message.into())
}

/// Stable identity for a fragment descriptor's randomized planning stream.
///
/// New isolated requests must not let a change in one candidate's rejection,
/// weight, or descriptor draw shift every later fragment's body length,
/// address stride, rounds, and layout choice. Keep the historical sequential
/// stream for persisted LegacyV1/IsolatedV2 requests; IsolatedV3 and later
/// derive each descriptor from its logical instance and shape.
fn descriptor_stream_seed(
    request: &FragmentProgramRequest,
    instance_id: u64,
    kind: FragmentKind,
    variant: &str,
) -> u64 {
    let mut shape_hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in kind
        .as_str()
        .bytes()
        .chain(std::iter::once(b':'))
        .chain(variant.bytes())
    {
        shape_hash ^= u64::from(byte);
        shape_hash = shape_hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    request.derive_slot_seed(instance_id, u32::MAX, shape_hash ^ 0x4445_5343_5249_5054, 0)
}

fn fragment_instruction_counts(fragment: &PairFragment, xlen: XLen) -> Vec<usize> {
    let mut counts = fragment
        .code
        .iter()
        .map(|instructions| machine_instruction_upper_bound(instructions, xlen))
        .collect::<Vec<_>>();
    // Dynamic code artifacts are emitted into hart 0's assembly/data image by
    // append_system_code_artifacts, regardless of which hart later executes
    // them. Charge them to that ASM's limit rather than to an aggregate cap.
    let artifact_count = fragment
        .system
        .as_ref()
        .map(|system| {
            system
                .code_versions
                .iter()
                .map(|version| version.instructions.len())
                .sum::<usize>()
        })
        .unwrap_or(0);
    if let Some(hart0_count) = counts.first_mut() {
        *hart0_count = hart0_count.saturating_add(artifact_count);
    }
    counts
}

fn instruction_counts_fit(counts: &[usize], budgets: &[usize]) -> bool {
    counts.len() == budgets.len()
        && counts
            .iter()
            .zip(budgets)
            .all(|(count, budget)| count <= budget)
}

/// Rebuild a randomized fragment at a smaller BODY size when its sampled
/// size does not fit the remaining per-hart ASM instruction budgets.
///
/// Only the randomized operation budget is reduced. The scenario builder still
/// emits the complete INIT/protocol/BODY/DONE capsule, and the exact rebuilt
/// fragment must pass the same validator as an unmodified candidate before it
/// can be admitted. This keeps long random samples from discarding otherwise
/// useful scenario coverage without ever truncating a sealed fragment.
fn shrink_candidate_to_budget(
    request: &FragmentProgramRequest,
    spec: &FragmentSpec,
    shape: VariantShape,
    private_bases: &[u64],
    first_control_word: u32,
    total_control_words: u32,
    instruction_budgets: &[usize],
) -> Result<Option<(FragmentSpec, PairFragment, Vec<usize>)>, FragmentValidationError> {
    if request.randomization != FragmentRandomization::On || spec.body_length == 0 {
        return Ok(None);
    }

    let mut minimum_body_length = request.body_length_range.min.max(1) as usize;
    // These topologies contain a defining operation graph, not optional
    // filler. Keep their smallest complete graph when shrinking.
    if spec.kind == FragmentKind::Reg && spec.variant == "dataflow-mesh" {
        minimum_body_length = minimum_body_length.max(5);
    }
    if request.focus_dataflow_relation == Some(DataflowRelationGoal::Chain)
        && spec.kind == FragmentKind::Reg
        && spec.variant == "register-chain"
    {
        minimum_body_length = minimum_body_length.max(2);
    }
    if minimum_body_length >= spec.body_length {
        return Ok(None);
    }

    type PackedCandidate = (FragmentSpec, PairFragment, Vec<usize>);
    let build_at = |body_length: usize| -> Result<PackedCandidate, FragmentValidationError> {
        let mut smaller_spec = spec.clone();
        smaller_spec.body_length = body_length;
        smaller_spec.vector_frozen_gpr_consumer_body_budget = smaller_spec
            .vector_frozen_gpr_consumer_body_budget
            .min(body_length);
        let fragment = build_candidate_fragment(
            request,
            &smaller_spec,
            shape,
            private_bases.to_vec(),
            first_control_word,
            total_control_words,
        )?;
        let instruction_count = fragment_instruction_counts(&fragment, request.xlen);
        Ok((smaller_spec, fragment, instruction_count))
    };

    // Check the minimum first. This cheaply rejects a candidate whose fixed
    // shell/protocol alone cannot fit and avoids repeatedly rebuilding a
    // large sampled BODY in that case.
    let mut fitting = match build_at(minimum_body_length) {
        Ok(candidate) if instruction_counts_fit(&candidate.2, instruction_budgets) => {
            Some(candidate)
        }
        // Increasing the operation budget cannot reduce a complete candidate's
        // fixed shell, so a built minimum that already exceeds the budget has
        // no smaller admissible point to pack.
        Ok(_) => return Ok(None),
        // Some scenario shapes impose a stronger minimum than the request's
        // generic lower bound. Search upward to find that complete topology.
        Err(_) => None,
    };

    // Emitted random BODY work is monotone in its requested operation budget
    // for the current shapes. Binary search finds the largest fitting sample,
    // preserving as much randomized work as the per-hart budgets allow.
    let mut low = minimum_body_length + 1;
    let mut high = spec.body_length - 1;
    while low <= high {
        let body_length = low + (high - low) / 2;
        match build_at(body_length) {
            Ok(candidate) if instruction_counts_fit(&candidate.2, instruction_budgets) => {
                fitting = Some(candidate);
                low = body_length.saturating_add(1);
            }
            Ok(_) => high = body_length.saturating_sub(1),
            Err(_) => low = body_length.saturating_add(1),
        }
    }

    let Some(fitting) = fitting else {
        return Ok(None);
    };

    if validate_pair_fragment_with_spec(&fitting.1, request, &request.layout, &fitting.0).is_ok() {
        return Ok(Some(fitting));
    }

    // A topology validator can impose a shape-specific lower bound beyond
    // the request's generic minimum. If the largest measured fit misses that
    // contract, retain the first smaller complete instance that validates.
    let mut body_length = fitting.0.body_length.saturating_sub(1);
    while body_length >= minimum_body_length {
        if let Ok(candidate) = build_at(body_length) {
            if instruction_counts_fit(&candidate.2, instruction_budgets)
                && validate_pair_fragment_with_spec(
                    &candidate.1,
                    request,
                    &request.layout,
                    &candidate.0,
                )
                .is_ok()
            {
                return Ok(Some(candidate));
            }
        }
        if body_length == minimum_body_length {
            break;
        }
        body_length -= 1;
    }
    Ok(None)
}

fn build_candidate_fragment(
    request: &FragmentProgramRequest,
    spec: &FragmentSpec,
    shape: VariantShape,
    private_bases: Vec<u64>,
    first_control_word: u32,
    total_control_words: u32,
) -> Result<PairFragment, FragmentValidationError> {
    let shared_rw_size = super::kinds::required_shared_bytes(&shape, request)
        .ok_or_else(|| {
            failure(format!(
                "variant `{}` has no shared-window requirement",
                shape.name
            ))
        })?
        .max(8);
    let mut context = FragmentBuildContext {
        request,
        spec,
        label_stem: format!(".Lfrag{}", spec.instance_id),
        registers: request.registers,
        private_bases,
        private_size: request.layout.private_size,
        shared_rw_base: request.layout.shared_rw_base,
        shared_rw_size,
        control_words: (first_control_word + 4..first_control_word + total_control_words).collect(),
        ready_words: [first_control_word, first_control_word + 1],
        done_words: [first_control_word + 2, first_control_word + 3],
        control_base: request.layout.control_base,
        rounds: spec.rounds,
        width_bytes: spec.access_widths[(spec.seed % spec.access_widths.len() as u64) as usize],
        stride_bytes: spec.stride_bytes,
        random_streams: std::cell::RefCell::new(Vec::new()),
    };
    build_fragment(&mut context)
}

fn composer_resource_permissions(
    request: &FragmentProgramRequest,
) -> Result<FragmentResourceAllocator, FragmentValidationError> {
    let mut permissions = ResourceCfg::empty(DATA_SYMBOL, request.hart_count);
    let ordinary = super::resource::RegSet::from_numbers(&request.registers.ordinary());
    permissions.private_regs = vec![ordinary.clone(); request.hart_count as usize];
    permissions.readonly_regs = vec![ordinary; request.hart_count as usize];
    permissions.temp_regs = vec![request.temp_registers.clone(); request.hart_count as usize];
    permissions.address_regs = vec![
        super::resource::RegSet::from_numbers(&[request.registers.address]);
        request.hart_count as usize
    ];
    for hart in 0..request.hart_count {
        if request.exchange_private_windows {
            for physical_hart in 0..request.hart_count {
                let (start, size) = request.layout.private_region(physical_hart);
                permissions.private_mem[hart as usize]
                    .insert(ByteRange::new(start, size));
            }
        } else {
            let (start, size) = request.layout.private_region(hart);
            permissions.private_mem[hart as usize].insert(ByteRange::new(start, size));
        }
    }
    let (shared_ro_start, shared_ro_size) = request.layout.shared_image_region();
    permissions.shared_ro_mem.insert(ByteRange::new(
        shared_ro_start,
        shared_ro_size,
    ));
    let (shared_rw_start, shared_rw_size) = request.layout.shared_rw_region();
    permissions.shared_rw_mem.insert(ByteRange::new(
        shared_rw_start,
        shared_rw_size,
    ));
    FragmentResourceAllocator::new(&permissions)
        .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))
}

fn reserve_candidate_resources(
    allocator: &mut FragmentResourceAllocator,
    resources: &ResourceCfg,
    hart_count: usize,
) -> Result<(), FragmentValidationError> {
    resources
        .validate_shape(hart_count, DATA_SYMBOL, u64::MAX)
        .map_err(|error| FragmentValidationError::ResourceViolation(error.into()))?;
    let mut transaction = allocator.transaction();
    let allocator = transaction.allocator_mut();
    for hart in 0..hart_count {
        let hart = hart as u32;
        let writable = resources.checked_writable(hart).ok_or_else(|| {
            FragmentValidationError::ResourceViolation(format!(
                "candidate has no complete writable-register permission for hart {hart}"
            ))
        })?;
        allocator
            .reserve_registers_with_alias_policy(
                hart,
                FragmentRegisterRole::Writable,
                format!("composer-hart-{hart}-writable"),
                &writable,
                FragmentResourceAliasPolicy::SameOwnerSameRole,
            )
            .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
        let readonly = resources.readonly_regs.get(hart as usize).ok_or_else(|| {
            FragmentValidationError::ResourceViolation(format!(
                "candidate has no read-only register permission for hart {hart}"
            ))
        })?;
        if !readonly.is_empty() {
            allocator
                .reserve_registers_with_alias_policy(
                    hart,
                    FragmentRegisterRole::ReadOnly,
                    format!("composer-hart-{hart}-readonly"),
                    readonly,
                    FragmentResourceAliasPolicy::SameOwnerSameRole,
                )
                .map_err(|error| {
                    FragmentValidationError::ResourceViolation(error.to_string())
                })?;
        }
        let temporaries = resources.temp_regs.get(hart as usize).ok_or_else(|| {
            FragmentValidationError::ResourceViolation(format!(
                "candidate has no temporary-register permission for hart {hart}"
            ))
        })?;
        if !temporaries.is_empty() {
            allocator
                .reserve_registers_with_alias_policy(
                    hart,
                    FragmentRegisterRole::Temporary,
                    format!("composer-hart-{hart}-temporary"),
                    temporaries,
                    FragmentResourceAliasPolicy::SameOwnerSameRole,
                )
                .map_err(|error| {
                    FragmentValidationError::ResourceViolation(error.to_string())
                })?;
        }
        let addresses = resources.address_regs.get(hart as usize).ok_or_else(|| {
            FragmentValidationError::ResourceViolation(format!(
                "candidate has no address-register permission for hart {hart}"
            ))
        })?;
        if !addresses.is_empty() {
            allocator
                .reserve_registers_with_alias_policy(
                    hart,
                    FragmentRegisterRole::Address,
                    format!("composer-hart-{hart}-address"),
                    addresses,
                    FragmentResourceAliasPolicy::SameOwnerSameRole,
                )
                .map_err(|error| {
                    FragmentValidationError::ResourceViolation(error.to_string())
                })?;
        }
        let private_memory = resources.private_mem.get(hart as usize).ok_or_else(|| {
            FragmentValidationError::ResourceViolation(format!(
                "candidate has no private-memory permission for hart {hart}"
            ))
        })?;
        for range in private_memory.ranges.iter() {
            let owner = format!("composer-private-window-{}-{}", range.start, range.end);
            allocator
                .reserve_bytes_with_alias_policy(
                    FragmentMemoryRole::Private(hart),
                    owner,
                    &private_memory.object_id,
                    *range,
                    FragmentResourceAliasPolicy::SameOwner,
                )
                .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
        }
    }
    for (role, owner, memory) in [
        (
            FragmentMemoryRole::SharedReadOnly,
            "composer-shared-read-only",
            &resources.shared_ro_mem,
        ),
        (
            FragmentMemoryRole::SharedReadWrite,
            "composer-shared-read-write",
            &resources.shared_rw_mem,
        ),
    ] {
        for range in memory.ranges.iter() {
            allocator
                .reserve_bytes_with_alias_policy(
                    role,
                    owner,
                    &memory.object_id,
                    *range,
                    FragmentResourceAliasPolicy::SameOwnerSameRole,
                )
                .map_err(|error| FragmentValidationError::ResourceViolation(error.to_string()))?;
        }
    }
    transaction.commit();
    Ok(())
}

pub fn compose_fragment_program(
    request: &FragmentProgramRequest,
) -> Result<ComposedFragmentProgram, FragmentValidationError> {
    request.validate().map_err(failure)?;
    let domain = selectable_variants_for_request(request);
    if domain.is_empty() {
        return Err(failure("no admitted fragment shape has a positive weight"));
    }
    let descriptor_seed = request.seed ^ 0x4445_5343_5249_5054;
    let shuffle_seed = request.seed ^ 0x5348_5546_464c_4500;
    let has_random_slot_budget =
        request.randomization == FragmentRandomization::On && request.body_length_range.max > 0;
    let mut rng = SplitMix64::new(descriptor_seed);
    let mut specs = Vec::new();
    // Schedule a randomized permutation without replacement before repeating
    // any shape. This gives each bounded ASM broad scenario coverage instead
    // of repeatedly drawing the same kind/variant, while a focused coverage
    // slot stays first. Additional passes may fill spare instruction budget
    // with another varied cycle.
    let focused_index = request.focus_variant.as_ref().and_then(|focus| {
        domain
            .iter()
            .position(|(kind, shape)| format!("{}::{}", kind.as_str(), shape.name) == *focus)
    });
    let separate_opcode_fragment = has_random_slot_budget
        && request.focus_alu_opcode.is_some()
        && !request.focus_variant.as_ref().is_some_and(|focus| {
            domain.iter().any(|(kind, shape)| {
                format!("{}::{}", kind.as_str(), shape.name) == *focus
                    && request.focus_alu_opcode.as_deref().is_some_and(|opcode| {
                        super::kinds::variant_has_alu_slot(request, *kind, shape.name, opcode)
                    })
            })
        });
    let separate_amo_fragment = has_random_slot_budget
        && request.focus_amo_opcode.is_some()
        && !request
            .focus_variant
            .as_deref()
            .is_some_and(|focus| focus == "PRIVATE_MEM::private-memory-mix");
    let separate_memory_fragment = has_random_slot_budget
        && request.focus_memory_opcode.is_some()
        && !request
            .focus_variant
            .as_deref()
            .is_some_and(|focus| focus == "PRIVATE_MEM::private-memory-mix");
    let separate_fp_fragment = has_random_slot_budget
        && request.focus_fp_opcode.is_some()
        && !request
            .focus_variant
            .as_deref()
            .is_some_and(|focus| focus == "ORDERED_SHARED::fp-rounding");
    let separate_vector_fragment = has_random_slot_budget
        && request.focus_vector_opcode.is_some()
        && !request
            .focus_variant
            .as_deref()
            .is_some_and(|focus| focus == "ORDERED_SHARED::vector-frozen");
    let focused_branch_target = request
        .focus_branch_opcode
        .as_deref()
        .and_then(|_| focused_branch_target_shape(request, &domain));
    let separate_branch_fragment = has_random_slot_budget && focused_branch_target.is_some();
    let mut variant_order = weighted_variant_order(&domain, request, &mut rng);
    if let Some(focused_index) = focused_index {
        let focused = domain[focused_index];
        variant_order.retain(|candidate| *candidate != focused);
        variant_order.insert(0, focused);
    }
    let fragment_count = request.fragment_count;
    let mut candidate_order = Vec::with_capacity(fragment_count);
    while candidate_order.len() < fragment_count {
        let mut pass = if candidate_order.is_empty() {
            variant_order.clone()
        } else {
            weighted_variant_order(&domain, request, &mut rng)
        };
        if !candidate_order.is_empty() {
            if let Some(focused_index) = focused_index {
                let focused = domain[focused_index];
                pass.retain(|candidate| *candidate != focused);
                pass.insert(0, focused);
            }
        }
        let remaining = fragment_count - candidate_order.len();
        candidate_order.extend(pass.into_iter().take(remaining));
    }
    // Reserve and prioritize a complete register fragment for an explicit
    // relationship goal so it cannot starve behind other eligible shapes.
    if let Some(goal) = request.focus_dataflow_relation {
        let (target_kind, target_shape) = goal.required_shape();
        let target = domain
            .iter()
            .copied()
            .find(|(kind, shape)| *kind == target_kind && shape.name == target_shape)
            .ok_or_else(|| {
                failure(format!(
                    "dataflow relationship goal {goal:?} has no admitted {}::{target_shape} shape",
                    target_kind.as_str()
                ))
            })?;
        if let Some(existing) = candidate_order
            .iter()
            .position(|candidate| *candidate == target)
        {
            candidate_order.remove(existing);
        } else {
            let replace = candidate_order
                .iter()
                .rposition(|candidate| !is_pinned_candidate(request, candidate, &domain))
                .ok_or_else(|| {
                    failure("fragment count cannot fit the requested dataflow relationship")
                })?;
            candidate_order.remove(replace);
        }
        candidate_order.insert(0, target);
    }
    // If the focused scenario has no compatible ALU slot, reserve a complete
    // target shape. Binary opcodes use the explicit producer/fan-in/fan-out
    // mesh when the request admits its five-operation minimum; source-free,
    // unary and otherwise unsupported forms keep the register-chain capsule.
    // Otherwise the opcode target is applied to the focused descriptor itself.
    if separate_opcode_fragment {
        let target = focused_alu_target_shape(request, &domain)
            .ok_or_else(|| failure("focused ALU opcode has no admitted target shape"))?;
        if !candidate_order.contains(&target) {
            let replace = candidate_order
                .iter()
                .rposition(|candidate| !is_pinned_candidate(request, candidate, &domain))
                .ok_or_else(|| {
                    failure("fragment count cannot fit both focused coverage targets")
                })?;
            candidate_order[replace] = target;
        }
    }
    if separate_amo_fragment {
        let target = domain
            .iter()
            .copied()
            .find(|(kind, shape)| {
                *kind == FragmentKind::PrivateMem && shape.name == "private-memory-mix"
            })
            .ok_or_else(|| {
                failure("focused AMO opcode has no admitted private-memory mix shape")
            })?;
        if !candidate_order.contains(&target) {
            let replace = candidate_order
                .iter()
                .rposition(|candidate| !is_pinned_candidate(request, candidate, &domain))
                .ok_or_else(|| {
                    failure("fragment count cannot fit both focused coverage targets")
                })?;
            candidate_order[replace] = target;
        }
    }
    if separate_memory_fragment {
        let target = domain
            .iter()
            .copied()
            .find(|(kind, shape)| {
                *kind == FragmentKind::PrivateMem && shape.name == "private-memory-mix"
            })
            .ok_or_else(|| {
                failure("focused scalar memory opcode has no admitted private-memory mix shape")
            })?;
        if !candidate_order.contains(&target) {
            let replace = candidate_order
                .iter()
                .rposition(|candidate| !is_pinned_candidate(request, candidate, &domain))
                .ok_or_else(|| {
                    failure("fragment count cannot fit both focused coverage targets")
                })?;
            candidate_order[replace] = target;
        }
    }
    for (required, target_variant) in [
        (separate_fp_fragment, "fp-rounding"),
        (separate_vector_fragment, "vector-frozen"),
    ] {
        if !required {
            continue;
        }
        let target = domain
            .iter()
            .copied()
            .find(|(kind, shape)| {
                *kind == FragmentKind::OrderedShared && shape.name == target_variant
            })
            .ok_or_else(|| {
                failure(format!(
                    "focused opcode has no admitted {target_variant} shape"
                ))
            })?;
        if !candidate_order.contains(&target) {
            let replace = candidate_order
                .iter()
                .rposition(|candidate| !is_pinned_candidate(request, candidate, &domain))
                .ok_or_else(|| {
                    failure("fragment count cannot fit both focused coverage targets")
                })?;
            candidate_order[replace] = target;
        }
    }
    if separate_branch_fragment {
        let target = focused_branch_target.expect("a branch target shape was resolved above");
        if !candidate_order.contains(&target) {
            let replace = candidate_order
                .iter()
                .rposition(|candidate| !is_pinned_candidate(request, candidate, &domain))
                .ok_or_else(|| {
                    failure("fragment count cannot fit both focused coverage targets")
                })?;
            candidate_order[replace] = target;
        }
    }
    for (index, (kind, shape)) in candidate_order.into_iter().enumerate() {
        // IsolatedV3 and later give each logical descriptor its own planning stream.
        // Adding a candidate or changing a sibling's resource rejection no
        // longer shifts this descriptor's randomized body budget, stride,
        // rounds, or window exchange decision. Older serialized schemes keep
        // consuming the original descriptor stream byte-for-byte.
        let mut isolated_descriptor_rng = SplitMix64::new(descriptor_stream_seed(
            request,
            index as u64,
            kind,
            shape.name,
        ));
        let spec_rng = if request.rng_scheme.uses_isolated_v3_behavior() {
            &mut isolated_descriptor_rng
        } else {
            &mut rng
        };
        // Reserve the exact focused opcode for its first eligible shape
        // instance. Repeated instances in the budget-fill pass remain ordinary
        // randomized ALU bodies instead of replaying the coverage target at
        // the minimum body length.
        let focused_alu = has_random_slot_budget
            && index < domain.len()
            && descriptor_has_focused_alu(request, kind, shape.name, &domain);
        let focused_amo = has_random_slot_budget
            && request.focus_amo_opcode.is_some()
            && kind == FragmentKind::PrivateMem
            && shape.name == "private-memory-mix"
            && index < domain.len();
        let focused_memory = has_random_slot_budget
            && request.focus_memory_opcode.is_some()
            && kind == FragmentKind::PrivateMem
            && shape.name == "private-memory-mix"
            && index < domain.len();
        let focused_fp = has_random_slot_budget
            && request.focus_fp_opcode.is_some()
            && kind == FragmentKind::OrderedShared
            && shape.name == "fp-rounding"
            && index < domain.len();
        let focused_vector = has_random_slot_budget
            && request.focus_vector_opcode.is_some()
            && kind == FragmentKind::OrderedShared
            && shape.name == "vector-frozen"
            && index < domain.len();
        let focused_branch = has_random_slot_budget
            && request.focus_branch_opcode.is_some()
            && focused_branch_target == Some((kind, shape))
            && index < domain.len();
        let focused_shape = request
            .focus_variant
            .as_ref()
            .is_some_and(|focus| focus == &format!("{}::{}", kind.as_str(), shape.name));
        let focused_relation = request
            .focus_dataflow_relation
            .is_some_and(|goal| goal.required_shape() == (kind, shape.name));
        let first_cycle_shape = focused_shape && index < domain.len();
        let sampled_body_length = if !has_random_slot_budget {
            0
        } else if shape.name == "dataflow-mesh" {
            let sampled = if focused_alu
                || focused_amo
                || focused_memory
                || focused_fp
                || focused_vector
                || focused_branch
                || focused_relation
                || first_cycle_shape
            {
                request.body_length_range.min.max(1) as usize
            } else if index < domain.len() {
                request.body_length_range.min as usize
            } else {
                spec_rng.range(request.body_length_range.min, request.body_length_range.max)
                    as usize
            };
            sampled.max(5)
        } else if shape.name == "forward-diamond" {
            let sampled = if focused_alu
                || focused_amo
                || focused_memory
                || focused_fp
                || focused_vector
                || focused_branch
                || focused_relation
                || first_cycle_shape
            {
                request.body_length_range.min.max(1) as usize
            } else if index < domain.len() {
                request.body_length_range.min as usize
            } else {
                spec_rng.range(request.body_length_range.min, request.body_length_range.max)
                    as usize
            };
            sampled.max(1)
        } else if focused_alu
            || focused_amo
            || focused_memory
            || focused_fp
            || focused_vector
            || focused_branch
            || focused_relation
            || first_cycle_shape
        {
            let sampled = request.body_length_range.min.max(1) as usize;
            if focused_relation
                && request.focus_dataflow_relation == Some(DataflowRelationGoal::Chain)
            {
                sampled.max(2)
            } else {
                sampled
            }
        } else if index < domain.len() {
            request.body_length_range.min as usize
        } else {
            spec_rng.range(request.body_length_range.min, request.body_length_range.max) as usize
        };
        let body_length = if let Some(reduction) = request.owner_random_body_reduction {
            if reduction.owner_instance_id == index as u64 {
                let (expected_kind, expected_variant) = reduction.shape.binding();
                if kind != expected_kind || shape.name != expected_variant {
                return Err(FragmentValidationError::Request(
                    "owner-local BODY reduction override does not select its designated ordinary shape".into(),
                ));
                }
                if sampled_body_length != reduction.original_body_length {
                return Err(FragmentValidationError::Request(
                    "owner-local BODY reduction override does not match the original sampled owner budget".into(),
                ));
                }
                if reduction.shape
                    == super::spec::OwnerRandomBodyReductionShape::S12Ppo13
                {
                    // This override trims only the S12 post-Probe consumer;
                    // retain the sampled descriptor budget for the fixed
                    // prelude and PPO13 producer/fold core.
                    reduction.original_body_length
                } else {
                    reduction.body_length
                }
            } else {
                sampled_body_length
            }
        } else if let Some(reduction) = request.b1_private_memory_mix_reduction {
            if reduction.owner_instance_id == index as u64 {
                if kind != FragmentKind::PrivateMem || shape.name != "private-memory-mix" {
                    return Err(FragmentValidationError::Request(
                        "B1 private-memory-mix reduction override does not select its designated PrivateMem shape".into(),
                    ));
                }
                if sampled_body_length != reduction.original_body_length {
                    return Err(FragmentValidationError::Request(
                        "B1 private-memory-mix reduction override does not match the original sampled owner budget".into(),
                    ));
                }
                reduction.body_length
            } else {
                sampled_body_length
            }
        } else if let Some(reduction) = request.shared_table_read_reduction {
            if reduction.owner_instance_id == index as u64 {
                if kind != FragmentKind::SharedRead || shape.name != "shared-table-read" {
                    return Err(FragmentValidationError::Request(
                        "B2 reduction override does not select SharedRead/shared-table-read".into(),
                    ));
                }
                if sampled_body_length != reduction.original_body_length {
                    return Err(FragmentValidationError::Request(
                        "B2 reduction override does not match the original sampled owner budget".into(),
                    ));
                }
                reduction.body_length
            } else {
                sampled_body_length
            }
        } else if let Some(reduction) = request.s02_store_merge_reduction {
            if reduction.owner_instance_id == index as u64 {
                if kind != FragmentKind::PrivateMem || shape.name != "store-merge" {
                    return Err(FragmentValidationError::Request(
                        "S02 reduction override does not select PrivateMem/store-merge".into(),
                    ));
                }
                reduction.body_length
            } else {
                sampled_body_length
            }
        } else if let Some(reduction) = request.b1_address_late_reduction {
            if reduction.owner_instance_id == index as u64 {
                if kind != FragmentKind::PrivateMem || shape.name != "private-memory-mix" {
                    return Err(FragmentValidationError::Request(
                        "B1 AddressLate reduction override does not select PrivateMem/private-memory-mix"
                            .into(),
                    ));
                }
                reduction.body_length
            } else {
                sampled_body_length
            }
        } else if let Some(reduction) = request.s06_false_sharing_reduction {
            if reduction.owner_instance_id == index as u64 {
                if kind != FragmentKind::OrderedShared || shape.name != "false-sharing" {
                    return Err(FragmentValidationError::Request(
                        "S06 reduction override does not select OrderedShared/false-sharing"
                            .into(),
                    ));
                }
                reduction.body_length
            } else {
                sampled_body_length
            }
        } else if let Some(reduction) = request.s07_known_image_reduction {
            if reduction.owner_instance_id == index as u64 {
                if kind != FragmentKind::StableUpdate || shape.name != "known-image-mirror" {
                    return Err(FragmentValidationError::Request(
                        "S07 known-image reduction override does not select StableUpdate/known-image-mirror"
                            .into(),
                    ));
                }
                reduction.body_length
            } else {
                sampled_body_length
            }
        } else if let Some(reduction) = request.s05_access_reduction {
            if reduction.owner_instance_id == index as u64 {
                if kind != FragmentKind::PrivateMem
                    || shape.name != reduction.variant.as_str()
                {
                    return Err(FragmentValidationError::Request(
                        "S05 access reduction override does not select its designated PrivateMem access variant"
                            .into(),
                    ));
                }
                reduction.body_length
            } else {
                sampled_body_length
            }
        } else if let Some(reduction) = request.s04_static_alias_reduction {
            if reduction.owner_instance_id == index as u64 {
                if kind != FragmentKind::OrderedShared || shape.name != "static-va-alias" {
                    return Err(FragmentValidationError::Request(
                        "S04 reduction override does not select its designated OrderedShared/static-va-alias instance"
                            .into(),
                    ));
                }
                reduction.body_length
            } else {
                sampled_body_length
            }
        } else if let Some(reduction) = request.s21_fp_rounding_reduction {
            if reduction.owner_instance_id == index as u64 {
                if kind != FragmentKind::OrderedShared || shape.name != "fp-rounding" {
                    return Err(FragmentValidationError::Request(
                        "S21 FP-rounding reduction override does not select OrderedShared/fp-rounding"
                            .into(),
                    ));
                }
                reduction.body_length
            } else {
                sampled_body_length
            }
        } else if let Some(reduction) = request.s15_lrsc_retry_reduction {
            if reduction.owner_instance_id == index as u64 {
                if kind != FragmentKind::PrivateMem || shape.name != "lr-sc-retry" {
                    return Err(FragmentValidationError::Request(
                        "S15 retry-unit reduction override does not select PrivateMem/lr-sc-retry"
                            .into(),
                    ));
                }
                reduction.body_length
            } else {
                sampled_body_length
            }
        } else if let Some(reduction) = request.s20_cmo_relation_reduction {
            if reduction.owner_instance_id == index as u64 {
                if kind != FragmentKind::OrderedShared || shape.name != "cmo-preserve" {
                    return Err(FragmentValidationError::Request(
                        "S20 CMO reduction override does not select OrderedShared/cmo-preserve"
                            .into(),
                    ));
                }
                if sampled_body_length != reduction.original_body_length {
                    return Err(FragmentValidationError::Request(
                        "S20 CMO reduction override does not match the original sampled owner budget"
                            .into(),
                    ));
                }
                reduction.body_length
            } else {
                sampled_body_length
            }
        } else {
            sampled_body_length
        };
        specs.push(FragmentSpec {
            instance_id: index as u64,
            kind,
            variant: shape.name.into(),
            resources: ResourceCfg::empty(DATA_SYMBOL, 2),
            body_length,
            lrsc_auxiliary_body_budget: if request.rng_scheme.uses_isolated_v28_behavior()
                && has_random_slot_budget
                && kind == FragmentKind::PrivateMem
                && shape.name == "lr-sc-retry"
            {
                request.lrsc_auxiliary_body_budget
            } else {
                0
            },
            // Filled from the request's owner-local reduction override below
            // once the descriptor's scene capabilities have been resolved.
            vector_frozen_gpr_consumer_body_budget: 0,
            focused_alu_opcode: focused_alu
                .then(|| request.focus_alu_opcode.clone())
                .flatten(),
            opcode_weights: if focused_alu {
                request
                    .alu_ops
                    .iter()
                    // The exact target is emitted first by the Scene/Slot
                    // plan. Keep the rest of the ISA-derived ALU domain live
                    // so the remaining BODY is still a mixed randomized
                    // workload instead of repeating one focused opcode.
                    .map(|operation| (operation.clone(), 1.0))
                    .collect()
            } else {
                BTreeMap::new()
            },
            focused_amo_opcode: focused_amo
                .then(|| request.focus_amo_opcode.clone())
                .flatten(),
            focused_memory_opcode: focused_memory
                .then(|| request.focus_memory_opcode.clone())
                .flatten(),
            focused_fp_opcode: focused_fp
                .then(|| request.focus_fp_opcode.clone())
                .flatten(),
            focused_vector_opcode: focused_vector
                .then(|| request.focus_vector_opcode.clone())
                .flatten(),
            focused_branch_opcode: focused_branch
                .then(|| request.focus_branch_opcode.clone())
                .flatten(),
            access_widths: request.width_bytes_domain.clone(),
            stride_bytes: *spec_rng.pick(&request.stride_bytes_domain),
            rounds: if index == 0
                || first_cycle_shape
                || focused_alu
                || focused_amo
                || focused_memory
                || focused_fp
                || focused_vector
                || focused_branch
            {
                request.rounds_range.min as u32
            } else {
                spec_rng.range(request.rounds_range.min, request.rounds_range.max) as u32
            },
            layout_policy: if request.exchange_private_windows && spec_rng.below(2) == 0 {
                LayoutPolicy::Exchangeable
            } else {
                LayoutPolicy::Fixed
            },
            seed: spec_rng.next_u64(),
            rng_scheme: request.rng_scheme,
        });
    }
    for spec in &mut specs {
        if request.supports_vector_frozen_gpr_consumer_tail(spec) {
            // The S22 tail has its own descriptor budget, initially matched
            // to this instance's vector BODY length. Its owner-local reducer
            // can shorten that tail without changing the protected vector core.
            spec.vector_frozen_gpr_consumer_body_budget = request
                .s22_vector_frozen_consumer_reduction
                .filter(|reduction| reduction.owner_instance_id == spec.instance_id)
                .map_or(spec.body_length, |reduction| reduction.consumer_budget);
        }
        let mut resources = ResourceCfg::empty(DATA_SYMBOL, 2);
        resources.private_regs =
            vec![super::resource::RegSet::from_numbers(&request.registers.ordinary()); 2];
        resources.temp_regs = vec![request.temp_registers.clone(); 2];
        resources.address_regs = vec![
            super::resource::RegSet::from_numbers(&[request.registers.address]); 2
        ];
        let mut bases = [
            request.layout.private_region(0).0,
            request.layout.private_region(1).0,
        ];
        if spec.layout_policy == LayoutPolicy::Exchangeable {
            bases.swap(0, 1);
        }
        for (hart, base) in bases.into_iter().enumerate() {
            resources.private_mem[hart].insert(super::resource::ByteRange::new(
                base,
                request.layout.private_size,
            ));
        }
        resources
            .shared_ro_mem
            .insert(super::resource::ByteRange::new(
                request.layout.shared_image_offset,
                request.layout.shared_image_size,
            ));
        let shape = domain
            .iter()
            .find(|(kind, shape)| *kind == spec.kind && shape.name == spec.variant)
            .expect("descriptor shape selected from the request-supported domain")
            .1;
        let shared_bytes = super::kinds::required_shared_bytes(&shape, request)
            .expect("request-supported shape has a shared-window requirement")
            .max(8);
        resources
            .shared_rw_mem
            .insert(super::resource::ByteRange::new(
                request.layout.shared_rw_base,
                shared_bytes,
            ));
        spec.resources = resources;
    }

    // Measure complete candidates before consuming the one-shot control pool.
    // Packing a very large shape first can otherwise strand most of a 400-op
    // ASM budget (for example, a guard-heavy split-access scenario may leave no
    // room for even a small register or shared-read fragment). Candidate
    // generation is deterministic from its spec, so rebuilding selected
    // candidates below with their final unique control words preserves their
    // exact instruction footprint.
    let mut ranked_specs = Vec::with_capacity(specs.len());
    let mut candidate_rejections = CandidateRejectionLog::default();
    for spec in specs {
        let shape = domain
            .iter()
            .find(|(kind, shape)| *kind == spec.kind && shape.name == spec.variant)
            .map(|(_, shape)| shape)
            .expect("descriptor shape selected from the request-supported domain");
        let needed = 4u32
            .checked_add(shape.control_words)
            .ok_or_else(|| failure("control-word count overflow"))?;
        let mut private_bases = vec![
            request.layout.private_region(0).0,
            request.layout.private_region(1).0,
        ];
        if spec.layout_policy == LayoutPolicy::Exchangeable {
            private_bases.swap(0, 1);
        }
        let shared_rw_size = super::kinds::required_shared_bytes(shape, request)
            .expect("request-supported shape has a shared-window requirement")
            .max(8);
        let mut context = FragmentBuildContext {
            request,
            spec: &spec,
            label_stem: format!(".Lfrag{}", spec.instance_id),
            registers: request.registers,
            private_bases,
            private_size: request.layout.private_size,
            shared_rw_base: request.layout.shared_rw_base,
            shared_rw_size,
            control_words: (4..needed).collect(),
            ready_words: [0, 1],
            done_words: [2, 3],
            control_base: request.layout.control_base,
            rounds: spec.rounds,
            width_bytes: spec.access_widths[(spec.seed % spec.access_widths.len() as u64) as usize],
            stride_bytes: spec.stride_bytes,
            random_streams: std::cell::RefCell::new(Vec::new()),
        };
        // Candidate construction is local to this descriptor: a rejected
        // optional shape must not abort composition before unrelated complete
        // shapes are considered. Explicitly pinned coverage candidates remain
        // fail-closed so a requested target cannot disappear silently.
        let fragment = match build_fragment(&mut context).and_then(|fragment| {
            validate_pair_fragment_with_spec(&fragment, request, &request.layout, &spec)?;
            Ok(fragment)
        }) {
            Ok(fragment) => fragment,
            Err(error) => {
                let candidate = (spec.kind, *shape);
                if is_pinned_instance(request, &spec, &candidate, &domain) {
                    return Err(error);
                }
                candidate_rejections.record(format!(
                    "preflight {}::{} instance {}: {error}",
                    spec.kind.as_str(),
                    spec.variant,
                    spec.instance_id
                ));
                continue;
            }
        };
        let instruction_counts = fragment_instruction_counts(&fragment, request.xlen);
        let instruction_count = instruction_counts.iter().sum::<usize>();
        let peak_hart_count = instruction_counts.iter().copied().max().unwrap_or(0);
        // Once mandatory targets are prioritized, try the cheapest complete
        // capsules first. The total is the dominant cost, while peak per-hart
        // count and internal control words break ties against candidates most
        // likely to strand one of the independent packing limits.
        ranked_specs.push((
            instruction_count,
            peak_hart_count,
            shape.control_words,
            spec.seed,
            spec,
        ));
    }
    let unique_cycle_len = domain.len().min(fragment_count) as u64;
    ranked_specs.sort_by_key(
        |(instruction_count, peak_hart_count, control_words, seed, spec)| {
            let first_cycle_spec = spec.instance_id < unique_cycle_len;
            let shape = domain
                .iter()
                .find(|(kind, shape)| *kind == spec.kind && shape.name == spec.variant)
                .map(|(_, shape)| *shape)
                .expect("ranked descriptor shape was preflighted");
            let mandatory = first_cycle_spec
                && is_pinned_instance(request, spec, &(spec.kind, shape), &domain);
            (
                // Reserve complete focused targets before packing optional
                // broad-coverage capsules. Otherwise an optional first-cycle
                // fragment can consume the room needed by a selected relation
                // such as dependent-branch, WAW/PPO12, or false-sharing.
                u64::from(!mandatory),
                // Repeated fill-pass descriptors remain last, even if the
                // first instance of the same shape is mandatory.
                u64::from(spec.instance_id >= unique_cycle_len),
                // If several requested targets are mandatory, try compact
                // complete capsules first to preserve room for the rest.
                *peak_hart_count,
                *instruction_count,
                *control_words,
                *seed,
            )
        },
    );
    let specs = ranked_specs
        .into_iter()
        .map(|(_, _, _, _, spec)| spec)
        .collect::<Vec<_>>();

    let fixed_machine_instructions = (0..request.hart_count as usize)
        .map(|_| 2 + request.registers.ordinary().len() + request.temp_registers.iter().count())
        .collect::<Vec<_>>();
    let resource_allocator = composer_resource_permissions(request)?;
    let mut committed = CommittedFragmentState {
        control: ControlAllocator::new(),
        resources: resource_allocator,
        instruction_totals: fixed_machine_instructions.clone(),
        instruction_budgets: vec![request.max_instruction_count; fixed_machine_instructions.len()],
        instances: Vec::new(),
    };
    for spec in &specs {
        let shape = domain
            .iter()
            .find(|(kind, shape)| *kind == spec.kind && shape.name == spec.variant)
            .map(|(_, shape)| shape)
            .expect("descriptor selected from the request-supported domain");
        let candidate_shape = (spec.kind, *shape);
        // Pin only the first no-replacement instance of a coverage shape.
        // Later budget-fill passes may revisit the same shape, but those
        // repeats are optional once the mandatory first instance has been
        // considered; treating every repeat as pinned can make a covered
        // target fail the whole composition when its extra copy no longer
        // fits the remaining per-hart instruction budget.
        let pinned = is_pinned_instance(request, spec, &candidate_shape, &domain);
        let Some(shared_bytes) = super::kinds::required_shared_bytes(shape, request) else {
            let error = failure(format!(
                "variant `{}` has no shared-window requirement",
                shape.name
            ));
            reject_candidate_or_fail(
                request,
                spec.kind,
                *shape,
                spec,
                "resource check",
                error,
                &mut candidate_rejections,
                &domain,
            )?;
            continue;
        };
        if shared_bytes > request.layout.shared_rw_size {
            let error = failure(format!(
                "variant `{}` requires {shared_bytes} shared bytes but the request provides {}",
                shape.name, request.layout.shared_rw_size
            ));
            reject_candidate_or_fail(
                request,
                spec.kind,
                *shape,
                spec,
                "resource check",
                error,
                &mut candidate_rejections,
                &domain,
            )?;
            continue;
        }
        let Some(needed) = 4u32.checked_add(shape.control_words) else {
            let error = failure("control-word count overflow");
            reject_candidate_or_fail(
                request,
                spec.kind,
                *shape,
                spec,
                "control allocation",
                error,
                &mut candidate_rejections,
                &domain,
            )?;
            continue;
        };
        if committed
            .control
            .allocated()
            .checked_add(needed)
            .is_none_or(|end| end > request.max_control_words)
        {
            // A later shape in this pass may need fewer internal words. Treat
            // the control area like the instruction budget: skip this whole
            // candidate and keep considering other complete shapes.
            let error = FragmentValidationError::CapabilityUnavailable(format!(
                "{}::{} needs {needed} control words with {} already allocated; limit is {}",
                spec.kind.as_str(),
                spec.variant,
                committed.control.allocated(),
                request.max_control_words
            ));
            reject_candidate_or_fail(
                request,
                spec.kind,
                *shape,
                spec,
                "control allocation",
                error,
                &mut candidate_rejections,
                &domain,
            )?;
            continue;
        }
        let mut candidate_control = committed.control.clone();
        let Some(first) = candidate_control.allocate(needed) else {
            let error = failure("one-shot control pool exhausted");
            reject_candidate_or_fail(
                request,
                spec.kind,
                *shape,
                spec,
                "control allocation",
                error,
                &mut candidate_rejections,
                &domain,
            )?;
            continue;
        };
        let mut private_bases = vec![
            request.layout.private_region(0).0,
            request.layout.private_region(1).0,
        ];
        if spec.layout_policy == LayoutPolicy::Exchangeable {
            private_bases.swap(0, 1);
        }
        let mut candidate_transaction =
            FragmentCandidateTransaction::new(
                candidate_control,
                committed.resources.clone(),
                private_bases.clone(),
            );
        let mut candidate_spec = spec.clone();
        let mut fragment = match build_candidate_fragment(
            request,
            &candidate_spec,
            *shape,
            private_bases.clone(),
            first,
            needed,
        ) {
            Ok(fragment) => fragment,
            Err(error) => {
                reject_candidate_or_fail(
                    request,
                    spec.kind,
                    *shape,
                    spec,
                    "final rebuild",
                    error,
                    &mut candidate_rejections,
                    &domain,
                )?;
                continue;
            }
        };
        let mut candidate_instruction_counts = fragment_instruction_counts(&fragment, request.xlen);
        let remaining_instruction_budgets = committed
            .instruction_totals
            .iter()
            .map(|used| request.max_instruction_count.saturating_sub(*used))
            .collect::<Vec<_>>();

        if !instruction_counts_fit(
            &candidate_instruction_counts,
            &remaining_instruction_budgets,
        ) {
            let shrink = shrink_candidate_to_budget(
                request,
                &candidate_spec,
                *shape,
                &private_bases,
                first,
                needed,
                &remaining_instruction_budgets,
            );
            match shrink {
                Ok(Some((packed_spec, packed_fragment, packed_counts))) => {
                    candidate_spec = packed_spec;
                    fragment = packed_fragment;
                    candidate_instruction_counts = packed_counts;
                }
                Ok(None) => {}
                Err(error) => {
                    reject_candidate_or_fail(
                        request,
                        spec.kind,
                        *shape,
                        spec,
                        "budget repack",
                        error,
                        &mut candidate_rejections,
                        &domain,
                    )?;
                    continue;
                }
            }
        }
        if let Err(error) =
            validate_pair_fragment_with_spec(&fragment, request, &request.layout, &candidate_spec)
        {
            reject_candidate_or_fail(
                request,
                spec.kind,
                *shape,
                spec,
                "final validation",
                error,
                &mut candidate_rejections,
                &domain,
            )?;
            continue;
        }
        if let Err(error) = reserve_candidate_resources(
            &mut candidate_transaction.resources,
            &candidate_spec.resources,
            request.hart_count as usize,
        ) {
            reject_candidate_or_fail(
                request,
                spec.kind,
                *shape,
                spec,
                "resource allocation",
                error,
                &mut candidate_rejections,
                &domain,
            )?;
            continue;
        }
        let first_cycle_spec = spec.instance_id < unique_cycle_len;
        let focused_shape = first_cycle_spec
            && request
                .focus_variant
                .as_ref()
                .is_some_and(|focus| focus == &format!("{}::{}", spec.kind.as_str(), spec.variant));
        let focused_alu = first_cycle_spec
            && descriptor_has_focused_alu(request, spec.kind, &spec.variant, &domain);
        let focused_amo = first_cycle_spec && spec.focused_amo_opcode.is_some();
        let focused_memory = first_cycle_spec && spec.focused_memory_opcode.is_some();
        let focused_fp = first_cycle_spec && spec.focused_fp_opcode.is_some();
        let focused_vector = first_cycle_spec && spec.focused_vector_opcode.is_some();
        let focused_branch = first_cycle_spec && spec.focused_branch_opcode.is_some();
        let focused_relation = first_cycle_spec
            && request
                .focus_dataflow_relation
                .is_some_and(|goal| goal.required_shape() == (spec.kind, spec.variant.as_str()));
        if focused_alu {
            let target = request.focus_alu_opcode.as_deref().unwrap();
            let emitted = fragment.code.iter().flatten().any(|instruction| {
                source_mnemonic(&instruction.to_string()).as_deref() == Some(target)
            });
            if !emitted {
                return Err(failure(format!(
                    "focused ALU opcode `{target}` was not emitted by its certified fragment slot"
                )));
            }
        }
        if focused_amo {
            let target = spec.focused_amo_opcode.as_deref().unwrap();
            let emitted = fragment.code.iter().flatten().any(|instruction| {
                source_mnemonic(&instruction.to_string()).as_deref() == Some(target)
            });
            if !emitted {
                return Err(failure(format!(
                    "focused AMO opcode `{target}` was not emitted by its private-memory slot"
                )));
            }
        }
        if focused_memory {
            let target = spec.focused_memory_opcode.as_deref().unwrap();
            let emitted = fragment.code.iter().flatten().any(|instruction| {
                source_mnemonic(&instruction.to_string()).as_deref() == Some(target)
            });
            if !emitted {
                return Err(failure(format!(
                    "focused scalar memory opcode `{target}` was not emitted by its private-memory slot"
                )));
            }
        }
        if focused_fp || focused_vector {
            let target = spec
                .focused_fp_opcode
                .as_deref()
                .or(spec.focused_vector_opcode.as_deref())
                .unwrap();
            let emitted = fragment.code.iter().flatten().any(|instruction| {
                source_mnemonic(&instruction.to_string()).as_deref() == Some(target)
            });
            if !emitted {
                return Err(failure(format!(
                    "focused extension opcode `{target}` was not emitted by its certified scene slot"
                )));
            }
        }
        if focused_branch {
            let target = spec.focused_branch_opcode.as_deref().unwrap();
            let emitted = fragment.code.iter().flatten().any(|instruction| {
                source_mnemonic(&instruction.to_string()).as_deref() == Some(target)
            });
            if !emitted {
                return Err(failure(format!(
                    "focused conditional branch `{target}` was not emitted by its closed REG branch site"
                )));
            }
        }
        let candidate_exceeds_hart_budget = !instruction_counts_fit(
            &candidate_instruction_counts,
            &remaining_instruction_budgets,
        );
        if candidate_exceeds_hart_budget {
            if pinned
                || focused_alu
                || focused_amo
                || focused_memory
                || focused_fp
                || focused_vector
                || focused_branch
                || focused_relation
                || focused_shape
            {
                return Err(FragmentValidationError::CapabilityUnavailable(format!(
                    "the focused `{}` fragment requires per-hart instruction counts {:?} with per-hart counts {:?} already used by {:?} (ALU target: {:?}, AMO target: {:?}, memory target: {:?}, FP target: {:?}, vector target: {:?}, branch target: {:?}), exceeding the per-ASM {}-instruction budget",
                    if focused_memory {
                        "scalar memory opcode"
                    } else if focused_amo {
                        "AMO opcode"
                    } else if focused_alu {
                        "ALU opcode"
                    } else if focused_fp {
                        "FP opcode"
                    } else if focused_vector {
                        "vector opcode"
                    } else if focused_branch {
                        "conditional branch opcode"
                    } else {
                        spec.variant.as_str()
                    },
                    candidate_instruction_counts,
                    committed.instruction_totals,
                    committed
                        .instances
                        .iter()
                        .map(|(prior_spec, _, _)| (
                            prior_spec.kind.as_str(),
                            prior_spec.variant.as_str(),
                        ))
                        .collect::<Vec<_>>(),
                    request.focus_alu_opcode,
                    request.focus_amo_opcode,
                    request.focus_memory_opcode,
                    request.focus_fp_opcode,
                    request.focus_vector_opcode,
                    request.focus_branch_opcode,
                    request.max_instruction_count,
                )));
            }
            // Large system scenarios can exceed the remaining space. Keep the
            // current complete program and try later, smaller variants; never
            // truncate a paired fragment to force it under the cap.
            let error = FragmentValidationError::CapabilityUnavailable(format!(
                "{}::{} requires per-hart instruction counts {:?}, but remaining per-hart budgets are {:?}",
                spec.kind.as_str(),
                spec.variant,
                candidate_instruction_counts,
                remaining_instruction_budgets
            ));
            reject_candidate_or_fail(
                request,
                spec.kind,
                *shape,
                spec,
                "instruction budget",
                error,
                &mut candidate_rejections,
                &domain,
            )?;
            continue;
        }
        candidate_transaction.stage(
            candidate_spec,
            fragment,
            candidate_instruction_counts,
        )?;
        candidate_transaction.commit(&mut committed)?;
    }
    if committed.instances.is_empty() {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "no complete supported fragment fits the {}-instruction ASM budget{}",
            request.max_instruction_count,
            candidate_rejections.error_context(),
        )));
    }
    if request.focus_alu_opcode.is_some()
        && !committed.instances.iter().any(|(spec, _, _)| {
            descriptor_has_focused_alu(request, spec.kind, &spec.variant, &domain)
        })
    {
        return Err(failure(format!(
            "focused ALU opcode `{}` could not fit under the {}-instruction ASM budget",
            request.focus_alu_opcode.as_deref().unwrap_or(""),
            request.max_instruction_count
        )));
    }
    if let Some(goal) = request.focus_dataflow_relation {
        let target_shape = goal.required_shape();
        if !committed
            .instances
            .iter()
            .any(|(spec, _, _)| target_shape == (spec.kind, spec.variant.as_str()))
        {
            return Err(FragmentValidationError::CapabilityUnavailable(format!(
                "focused dataflow relation {goal:?} could not be emitted in its mandatory {}::{} fragment under the {}-instruction ASM budget",
                target_shape.0.as_str(),
                target_shape.1,
                request.max_instruction_count
            )));
        }
    }
    if request.focus_amo_opcode.is_some()
        && !committed
            .instances
            .iter()
            .any(|(spec, _, _)| spec.focused_amo_opcode.is_some())
    {
        return Err(failure(format!(
            "focused AMO opcode `{}` could not fit under the {}-instruction ASM budget",
            request.focus_amo_opcode.as_deref().unwrap_or(""),
            request.max_instruction_count
        )));
    }
    if request.focus_memory_opcode.is_some()
        && !committed
            .instances
            .iter()
            .any(|(spec, _, _)| spec.focused_memory_opcode.is_some())
    {
        return Err(failure(format!(
            "focused scalar memory opcode `{}` could not fit under the {}-instruction ASM budget",
            request.focus_memory_opcode.as_deref().unwrap_or(""),
            request.max_instruction_count
        )));
    }
    if request.focus_fp_opcode.is_some()
        && !committed
            .instances
            .iter()
            .any(|(spec, _, _)| spec.focused_fp_opcode.is_some())
    {
        return Err(failure(format!(
            "focused FP opcode `{}` could not fit under the {}-instruction ASM budget",
            request.focus_fp_opcode.as_deref().unwrap_or(""),
            request.max_instruction_count
        )));
    }
    if request.focus_vector_opcode.is_some()
        && !committed
            .instances
            .iter()
            .any(|(spec, _, _)| spec.focused_vector_opcode.is_some())
    {
        return Err(failure(format!(
            "focused vector opcode `{}` could not fit under the {}-instruction ASM budget",
            request.focus_vector_opcode.as_deref().unwrap_or(""),
            request.max_instruction_count
        )));
    }
    if request.focus_branch_opcode.is_some()
        && !committed
            .instances
            .iter()
            .any(|(spec, _, _)| spec.focused_branch_opcode.is_some())
    {
        return Err(failure(format!(
            "focused conditional branch `{}` could not fit under the {}-instruction ASM budget",
            request.focus_branch_opcode.as_deref().unwrap_or(""),
            request.max_instruction_count
        )));
    }
    if let Some(focus) = &request.focus_variant {
        if !committed
            .instances
            .iter()
            .any(|(spec, _, _)| focus == &format!("{}::{}", spec.kind.as_str(), spec.variant))
        {
            return Err(failure(format!(
                "focused shape `{focus}` could not fit alongside the requested coverage targets"
            )));
        }
    }
    let mut order: Vec<_> = (0..committed.instances.len()).collect();
    let mut shuffle = SplitMix64::new(shuffle_seed);
    for index in (1..order.len()).rev() {
        let other = shuffle.index(index + 1);
        order.swap(index, other);
    }
    let mut harts: Vec<Vec<RiscvInstruction>> = vec![Vec::new(); 2];
    let mut effects = Vec::new();
    let mut ordinals = [0usize; 2];
    let mut records = Vec::new();
    for (order_index, selected) in order.into_iter().enumerate() {
        let (spec, fragment, private_bases) = &committed.instances[selected];
        records.push(instance_record(
            order_index,
            spec,
            fragment,
            private_bases,
            &ordinals,
            request,
        )?);
        for hart in 0..2 {
            harts[hart].extend(fragment.code[hart].iter().cloned());
            effects.extend(fragment.local_effects[hart].iter().map(|effect| {
                MultihartComparisonEffectRecord {
                    location: MultihartComparisonEffectLocation {
                        hart_id: hart as u32,
                        sequence_slot: 0,
                        phase: MultihartSequenceEffectPhase::Pre,
                        traceable_ordinal: ordinals[hart] + effect.ordinal,
                    },
                    destination_register: effect.destination,
                    effect: effect.effect.clone(),
                }
            }));
            ordinals[hart] += fragment.traceable_counts[hart];
        }
    }
    let mut data = vec![0u8; request.layout.total_size as usize];
    let mut immutable_inputs = SplitMix64::new(request.seed ^ 0x494d_4147_4500_0001);
    let image_start = request.layout.shared_image_offset as usize;
    let image_end = image_start + request.layout.shared_image_size as usize;
    for byte in &mut data[image_start..image_end] {
        *byte = immutable_inputs.next_u64() as u8;
    }
    append_data_section(&data, &mut harts[0]);
    append_system_code_artifacts(&records, &mut harts[0]);
    let actual_upper_bounds = harts
        .iter()
        .map(|instructions| machine_instruction_upper_bound(instructions, request.xlen))
        .zip(fixed_machine_instructions.iter())
        .map(|(instructions, fixed)| instructions.saturating_add(*fixed))
        .collect::<Vec<_>>();
    if actual_upper_bounds
        .iter()
        .any(|count| *count > request.max_instruction_count)
    {
        return Err(failure(format!(
            "composed per-hart ASM instruction counts {actual_upper_bounds:?} exceed the {}-instruction per-ASM budget",
            request.max_instruction_count
        )));
    }
    let mut streams = Vec::new();
    let decode = if request.xlen == riscv_instruction_types::XLen::X32 {
        IsaDecodeContext::RV32
    } else {
        IsaDecodeContext::RV64
    };
    for (hart, pre) in harts.into_iter().enumerate() {
        let target = RiscvInstruction::decode_asm_with_context(
            &format!("addi x{}, x0, 1", request.registers.result),
            decode,
        )
        .map_err(|e| failure(e.to_string()))?;
        effects.push(MultihartComparisonEffectRecord {
            location: MultihartComparisonEffectLocation {
                hart_id: hart as u32,
                sequence_slot: 0,
                phase: MultihartSequenceEffectPhase::Target,
                traceable_ordinal: 0,
            },
            destination_register: Some(request.registers.result),
            effect: MultihartComparisonEffect::ComparableRegister,
        });
        let mut cleanup =
            super::emitter::HartEmitter::new(hart as u32, request.xlen, request.registers);
        cleanup.set_permanent_temporaries(&request.temp_registers);
        for register in request
            .registers
            .ordinary()
            .into_iter()
            .chain(std::iter::once(request.registers.address))
            .chain(request.temp_registers.iter())
        {
            cleanup
                .li(register, 0, None)
                .map_err(|e| failure(e.to_string()))?;
        }
        let (post, local, _, _) = cleanup.into_fragment_parts();
        effects.extend(
            local
                .into_iter()
                .map(|effect| MultihartComparisonEffectRecord {
                    location: MultihartComparisonEffectLocation {
                        hart_id: hart as u32,
                        sequence_slot: 0,
                        phase: MultihartSequenceEffectPhase::Post,
                        traceable_ordinal: effect.ordinal,
                    },
                    destination_register: effect.destination,
                    effect: effect.effect,
                }),
        );
        streams.push(HartStream {
            pre_instructions: pre,
            instruction: target,
            post_instructions: post,
        });
    }
    let traceable_counts = streams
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
    let objects = vec![MultihartMemoryObject {
        object_id: DATA_SYMBOL.into(),
        virtual_address: request
            .execution_profile
            .system
            .as_ref()
            .map(|profile| profile.data_virtual_address),
        physical_address: request
            .execution_profile
            .system
            .as_ref()
            .map(|profile| profile.data_physical_address),
        size_bytes: data.len() as u64,
        alignment_bytes: 4096,
        pma: MultihartPmaDomain::CacheableCoherentMainMemory,
        ownership: MultihartMemoryOwnership::Shared,
        owner_hart: None,
        alias_relation: MultihartAliasRelation::NoAlias,
        readable: true,
        writable: true,
        executable: false,
        cacheable: true,
        coherent: true,
    }];
    let record = FragmentPlanRecord {
        schema_version: 3,
        xlen: request.xlen,
        hart_count: 2,
        shuffle_seed,
        descriptor_seed,
        generator_request: serde_json::to_string(request).map_err(|e| failure(e.to_string()))?,
        coverage_schedule: None,
        candidate_rejections: candidate_rejections.into_manifest(),
        fragments: records,
        boundaries: Vec::new(),
        objects,
        initial_data: data.clone(),
        control_word_count: committed.control.allocated(),
        control_base: request.layout.control_base,
        control_word_stride: CONTROL_WORD_STRIDE,
        temp_registers: request.temp_registers.iter().collect(),
        address_registers: vec![request.registers.address],
        hart_programs: streams.iter().map(hart_program_record).collect(),
        comparison_effects: effects.clone(),
    };
    let program = ComposedFragmentProgram {
        harts: streams,
        traceable_counts,
        data,
        comparison_effects: effects,
        record,
    };
    validate_composed_program(&program, request)?;
    Ok(program)
}

fn focused_branch_target_shape(
    request: &FragmentProgramRequest,
    domain: &[(FragmentKind, VariantShape)],
) -> Option<(FragmentKind, VariantShape)> {
    if request.focus_branch_opcode.is_none() {
        return None;
    }
    if let Some(focus) = request.focus_variant.as_deref() {
        if let Some(target) = domain.iter().copied().find(|(kind, shape)| {
            format!("{}::{}", kind.as_str(), shape.name) == focus
                && *kind == FragmentKind::Reg
                && matches!(shape.name, "dependent-branch" | "forward-diamond")
        }) {
            return Some(target);
        }
    }
    domain
        .iter()
        .copied()
        .find(|(kind, shape)| *kind == FragmentKind::Reg && shape.name == "dependent-branch")
        .or_else(|| {
            domain
                .iter()
                .copied()
                .find(|(kind, shape)| *kind == FragmentKind::Reg && shape.name == "forward-diamond")
        })
}

fn descriptor_has_focused_alu(
    request: &FragmentProgramRequest,
    kind: FragmentKind,
    variant: &str,
    domain: &[(FragmentKind, super::kinds::VariantShape)],
) -> bool {
    let Some(opcode) = request.focus_alu_opcode.as_deref() else {
        return false;
    };
    if request
        .focus_variant
        .as_deref()
        .is_some_and(|focus| focus == &format!("{}::{variant}", kind.as_str()))
    {
        return super::kinds::variant_has_alu_slot(request, kind, variant, opcode);
    }
    let focused_shape_has_slot = request.focus_variant.as_deref().is_some_and(|focus| {
        domain.iter().any(|(focused_kind, shape)| {
            format!("{}::{}", focused_kind.as_str(), shape.name) == focus
                && super::kinds::variant_has_alu_slot(request, *focused_kind, shape.name, opcode)
        })
    });
    if focused_shape_has_slot {
        false
    } else {
        focused_alu_target_shape(request, domain).is_some_and(|(target_kind, target_shape)| {
            kind == target_kind && variant == target_shape.name
        })
    }
}

fn is_pinned_candidate(
    request: &FragmentProgramRequest,
    candidate: &(FragmentKind, super::kinds::VariantShape),
    domain: &[(FragmentKind, super::kinds::VariantShape)],
) -> bool {
    let has_random_slot_budget =
        request.randomization == FragmentRandomization::On && request.body_length_range.max > 0;
    let matches = |target: Option<(FragmentKind, super::kinds::VariantShape)>| {
        target.is_some_and(|(kind, shape)| *candidate == (kind, shape))
    };
    request
        .focus_variant
        .as_ref()
        .is_some_and(|focus| format!("{}::{}", candidate.0.as_str(), candidate.1.name) == *focus)
        || request
            .focus_dataflow_relation
            .is_some_and(|goal| goal.required_shape() == (candidate.0, candidate.1.name))
        // Several explicit targets may need distinct descriptors. Keep every
        // already-reserved target pinned while adding the remaining targets;
        // otherwise a later (for example FP or branch) reservation can evict
        // an earlier ALU target and make a satisfiable request fail after
        // packing.
        || (has_random_slot_budget
            && request.focus_alu_opcode.is_some()
            && descriptor_has_focused_alu(request, candidate.0, candidate.1.name, domain)
            && matches(focused_alu_target_shape(request, domain)))
        || (has_random_slot_budget
            && (request.focus_amo_opcode.is_some() || request.focus_memory_opcode.is_some())
            && candidate.0 == FragmentKind::PrivateMem
            && candidate.1.name == "private-memory-mix")
        || (has_random_slot_budget
            && request.focus_fp_opcode.is_some()
            && candidate.0 == FragmentKind::OrderedShared
            && candidate.1.name == "fp-rounding")
        || (has_random_slot_budget
            && request.focus_vector_opcode.is_some()
            && candidate.0 == FragmentKind::OrderedShared
            && candidate.1.name == "vector-frozen")
        || (has_random_slot_budget
            && request.focus_branch_opcode.is_some()
            && matches(focused_branch_target_shape(request, domain)))
}

fn is_pinned_instance(
    request: &FragmentProgramRequest,
    spec: &FragmentSpec,
    candidate: &(FragmentKind, super::kinds::VariantShape),
    domain: &[(FragmentKind, super::kinds::VariantShape)],
) -> bool {
    // A shape reserved for explicit coverage is mandatory only for its first
    // no-replacement instance. Later copies are budget-fill candidates and
    // must not turn an already-covered goal into a false hard failure.
    let first_cycle_len = domain.len().min(request.fragment_count) as u64;
    spec.instance_id < first_cycle_len && is_pinned_candidate(request, candidate, domain)
}

fn reject_candidate_or_fail(
    request: &FragmentProgramRequest,
    kind: FragmentKind,
    shape: VariantShape,
    spec: &FragmentSpec,
    stage: &str,
    error: FragmentValidationError,
    rejections: &mut CandidateRejectionLog,
    domain: &[(FragmentKind, VariantShape)],
) -> Result<(), FragmentValidationError> {
    let candidate = (kind, shape);
    if is_pinned_instance(request, spec, &candidate, domain) {
        return Err(error);
    }
    rejections.record(format!(
        "{stage} {}::{} instance {}: {error}",
        spec.kind.as_str(),
        spec.variant,
        spec.instance_id
    ));
    Ok(())
}

fn focused_alu_target_shape(
    request: &FragmentProgramRequest,
    domain: &[(FragmentKind, super::kinds::VariantShape)],
) -> Option<(FragmentKind, super::kinds::VariantShape)> {
    let opcode = request.focus_alu_opcode.as_deref()?;
    // A width-state relation is a producer/consumer capsule whose target must
    // be the register-chain's exact first operation. Keep the ALU focus on
    // that same descriptor even when a binary opcode would normally prefer
    // the fan-in/fan-out mesh for standalone opcode coverage.
    if request.focus_dataflow_relation == Some(DataflowRelationGoal::WidthStateTransition) {
        let (required_kind, required_variant) =
            DataflowRelationGoal::WidthStateTransition.required_shape();
        return domain
            .iter()
            .find(|(kind, shape)| {
                *kind == required_kind
                    && shape.name == required_variant
                    && super::kinds::variant_has_alu_slot_unchecked(
                        request, *kind, shape.name, opcode, domain,
                    )
            })
            .map(|(kind, shape)| (*kind, *shape));
    }
    let binary = matches!(
        super::spec::integer_alu_shape(opcode, request.xlen),
        Some(super::spec::IntegerAluShape::Binary)
    );
    // Keep the established REG target shapes first when they are available,
    // but do not make an unrelated REG sampling weight a prerequisite for an
    // exact ALU target. Every scene with a certified post-body ALU slot can
    // carry the target in that sealed slot; shapes whose ALU slot is inside
    // their core (the diamond and bounded loop) are also valid target sites.
    let preferred = if binary {
        ["dataflow-mesh", "register-chain"]
    } else {
        ["register-chain", "dataflow-mesh"]
    };
    for preferred_name in preferred {
        if let Some(candidate) = domain.iter().find(|(kind, shape)| {
            *kind == FragmentKind::Reg
                && shape.name == preferred_name
                && super::kinds::variant_has_alu_slot_unchecked(
                    request, *kind, shape.name, opcode, domain,
                )
        }) {
            return Some(*candidate);
        }
    }
    // If the caller disabled all REG shapes, route the mandatory target into
    // the first enabled scene whose catalog-derived slot contract supports
    // this exact opcode. The regular scene tail preserves the same compared
    // producer/target/consumer chain and leaves the scenario's protected
    // window untouched.
    domain
        .iter()
        .find(|(kind, shape)| {
            super::kinds::variant_has_alu_slot_unchecked(request, *kind, shape.name, opcode, domain)
        })
        .copied()
}

/// Produce a weighted permutation of all currently supported shapes. The
/// request's kind weights influence their relative position, while sampling
/// without replacement guarantees one pass cannot be monopolized by one
/// scenario kind or variant.
fn weighted_variant_order(
    domain: &[(FragmentKind, super::kinds::VariantShape)],
    request: &FragmentProgramRequest,
    rng: &mut SplitMix64,
) -> Vec<(FragmentKind, super::kinds::VariantShape)> {
    let mut by_kind = BTreeMap::<FragmentKind, Vec<super::kinds::VariantShape>>::new();
    for (kind, shape) in domain {
        by_kind.entry(*kind).or_default().push(*shape);
    }
    for variants in by_kind.values_mut() {
        for index in (1..variants.len()).rev() {
            let other = rng.index(index + 1);
            variants.swap(index, other);
        }
    }

    // First weight a permutation of the active kinds. Interleave their
    // variants round-robin so a kind with many templates (for example
    // ORDERED_SHARED) cannot crowd every other kind out of a small ASM.
    let mut remaining_kinds: Vec<_> = by_kind.keys().copied().collect();
    let scale = remaining_kinds
        .iter()
        .map(|kind| request.kind_weights[kind.as_str()])
        .fold(0.0, f64::max);
    let mut kind_order = Vec::with_capacity(remaining_kinds.len());
    while !remaining_kinds.is_empty() {
        let total = remaining_kinds
            .iter()
            .map(|kind| request.kind_weights[kind.as_str()] / scale)
            .sum::<f64>();
        let mut point = (rng.next_u64() as f64 / (u64::MAX as f64 + 1.0)) * total;
        let mut selected = remaining_kinds.len() - 1;
        for (index, kind) in remaining_kinds.iter().enumerate() {
            point -= request.kind_weights[kind.as_str()] / scale;
            if point < 0.0 {
                selected = index;
                break;
            }
        }
        kind_order.push(remaining_kinds.remove(selected));
    }

    let max_variants = by_kind.values().map(Vec::len).max().unwrap_or(0);
    let mut order = Vec::with_capacity(domain.len());
    for round in 0..max_variants {
        for kind in &kind_order {
            if let Some(shape) = by_kind.get(kind).and_then(|variants| variants.get(round)) {
                order.push((*kind, *shape));
            }
        }
    }
    order
}

pub(crate) fn hart_program_record(stream: &HartStream) -> FragmentHartProgramRecord {
    FragmentHartProgramRecord {
        pre: stream
            .pre_instructions
            .iter()
            .map(ToString::to_string)
            .collect(),
        target: stream.instruction.to_string(),
        post: stream
            .post_instructions
            .iter()
            .map(ToString::to_string)
            .collect(),
    }
}

fn instance_record(
    index: usize,
    spec: &FragmentSpec,
    fragment: &PairFragment,
    private_bases: &[u64],
    starts: &[usize; 2],
    request: &FragmentProgramRequest,
) -> Result<FragmentInstanceRecord, FragmentValidationError> {
    let shared_access = if fragment.has_internal_join() {
        FragmentSharedAccess::ClosedProtocol
    } else {
        match fragment.kind {
            FragmentKind::Reg | FragmentKind::PrivateMem => FragmentSharedAccess::None,
            FragmentKind::SharedRead => FragmentSharedAccess::StableRead,
            FragmentKind::StableUpdate => FragmentSharedAccess::InvariantUpdate,
            FragmentKind::OrderedShared => FragmentSharedAccess::ClosedProtocol,
        }
    };
    let table = |sets: &[super::resource::ByteSet]| {
        sets.iter()
            .map(|set| {
                set.iter()
                    .map(|range| (DATA_SYMBOL.to_string(), range.start, range.end))
                    .collect()
            })
            .collect()
    };
    let accesses = fragment
        .local_accesses
        .iter()
        .enumerate()
        .flat_map(|(hart, accesses)| {
            accesses
                .iter()
                .filter(|access| access.dynamic.is_none())
                .map(move |access| FragmentAccessRecord {
                    hart_id: hart as u32,
                    fragment_index: index,
                    local_order: access.local_order,
                    traceable_ordinal: access.ordinal,
                    object_id: DATA_SYMBOL.into(),
                    byte_offset: access.offset,
                    width_bytes: access.width_bytes,
                    write: access.write,
                    poll: access.poll,
                    invariant: access.invariant,
                })
        })
        .collect();
    let dynamic_accesses = fragment
        .local_accesses
        .iter()
        .enumerate()
        .flat_map(|(hart, accesses)| {
            accesses.iter().filter_map(move |access| {
                access.dynamic.map(|dynamic| FragmentDynamicAccessRecord {
                    record_version: riscv_instruction_types::FRAGMENT_DYNAMIC_ACCESS_RECORD_VERSION,
                    hart_id: hart as u32,
                    fragment_index: index,
                    local_order: access.local_order,
                    traceable_ordinal: access.ordinal,
                    object_id: DATA_SYMBOL.into(),
                    base_register: dynamic.base_register,
                    displacement: dynamic.displacement,
                    width_bytes: access.width_bytes,
                    write: access.write,
                    poll: access.poll,
                    invariant: access.invariant,
                    address_minimum_offset: dynamic.domain.minimum_offset,
                    address_maximum_offset: dynamic.domain.maximum_offset,
                    address_step_bytes: dynamic.domain.step_bytes,
                    ownership_start: dynamic.envelope.start,
                    ownership_end: dynamic.envelope.end,
                })
            })
        })
        .collect();
    let scene_ir_json =
        super::scene_ir::fragment_scene_annotation(fragment.kind, &fragment.variant)
            .ok_or_else(|| {
                FragmentValidationError::Request(format!(
                    "missing Scene/Slot IR annotation for {}:{}",
                    fragment.kind.as_str(),
                    fragment.variant
                ))
            })
            .and_then(|annotation| {
                let access_ordinals = fragment
                    .local_accesses
                    .iter()
                    .map(|accesses| {
                        accesses
                            .iter()
                            .filter(|access| !access.poll)
                            .map(|access| access.ordinal)
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let instance = super::scene_ir::scene_instance_annotation_with_dataflow_versions(
                    annotation,
                    request,
                    spec,
                    &fragment.code,
                    &fragment.seals,
                    &fragment.instruction_roles,
                    &access_ordinals,
                    &fragment.scene_spans,
                    &fragment.retries,
                    fragment.system.as_ref(),
                    &fragment.local_accesses,
                )
                .map_err(FragmentValidationError::Request)?;
                serde_json::to_string(&instance).map_err(|error| {
                    FragmentValidationError::Request(format!(
                        "cannot serialize Scene/Slot IR annotation: {error}"
                    ))
                })
            })?;
    Ok(FragmentInstanceRecord {
        instance_id: fragment.instance_id,
        order_index: index,
        kind: fragment.kind,
        variant: fragment.variant.clone(),
        scene_ir_json: Some(scene_ir_json),
        seed: spec.seed,
        random_streams: fragment.random_streams.clone(),
        body_length: spec.body_length,
        rounds: spec.rounds,
        descriptor_json: serde_json::to_string(spec).map_err(|e| failure(e.to_string()))?,
        private_bases: private_bases.to_vec(),
        shared_rw_base: request.layout.shared_rw_base,
        shared_rw_size: super::kinds::required_shared_bytes(
            &super::kinds::resolve_variant(fragment.kind, &fragment.variant),
            request,
        )
        .ok_or_else(|| {
            failure(format!(
                "variant `{}` has no shared-window requirement",
                fragment.variant
            ))
        })?
        .max(8),
        shared_access,
        interleaving: if fragment.has_internal_join() {
            riscv_instruction_types::FragmentInterleaving::ProtocolOrdered
        } else {
            super::spec::interleaving_for_kind(fragment.kind)
        },
        internal_join: fragment.has_internal_join(),
        control_words: fragment.control_words.clone(),
        ready_words: fragment.ready_words,
        done_words: fragment.done_words,
        writable_registers: fragment
            .effects
            .normal_register_writes
            .iter()
            .map(|set| set.iter().collect())
            .collect(),
        readonly_registers: vec![Vec::new(); 2],
        temp_registers: fragment
            .effects
            .temp_clobbers
            .iter()
            .map(|set| set.iter().collect())
            .collect(),
        address_registers: fragment
            .effects
            .address_register_writes
            .iter()
            .map(|set| set.iter().collect())
            .collect(),
        memory_writes: table(&fragment.effects.memory_writes),
        memory_reads: table(&fragment.effects.memory_reads),
        accesses,
        dynamic_accesses,
        traceable_instructions: fragment.traceable_counts.clone(),
        start_ordinals: starts.to_vec(),
        seals: fragment.seals.clone(),
        instruction_manifest: fragment
            .code
            .iter()
            .map(|code| code.iter().map(ToString::to_string).collect())
            .collect(),
        instruction_roles: fragment.instruction_roles.clone(),
        polls: fragment.polls.clone(),
        retries: fragment.retries.clone(),
        system: fragment.system.clone(),
    })
}

/// Reference assembly is linked into a separate section and never executes.
/// The runtime disassembles it with the existing toolchain to verify each blob
/// before trusting dynamic slot identities.
pub(crate) fn append_system_code_artifacts(
    records: &[FragmentInstanceRecord],
    instructions: &mut Vec<RiscvInstruction>,
) {
    let mut emitted = std::collections::BTreeSet::new();
    for version in records
        .iter()
        .filter_map(|record| record.system.as_ref())
        .flat_map(|system| &system.code_versions)
    {
        if emitted.insert(version.artifact_symbol.clone()) {
            instructions.push(RiscvInstruction::Pseudo(
                PseudoInstruction::FragmentCodeArtifact {
                    symbol: version.artifact_symbol.clone(),
                    instructions: version.instructions.clone(),
                },
            ));
        }
    }
}

pub(crate) fn append_data_section(data: &[u8], instructions: &mut Vec<RiscvInstruction>) {
    instructions.push(RiscvInstruction::Pseudo(
        PseudoInstruction::PushSyncDataSection,
    ));
    instructions.push(RiscvInstruction::Pseudo(PseudoInstruction::Align {
        bytes: 4096,
    }));
    instructions.push(RiscvInstruction::Pseudo(PseudoInstruction::Label {
        name: DATA_SYMBOL.into(),
    }));
    for chunk in data.chunks(16) {
        instructions.push(RiscvInstruction::Pseudo(PseudoInstruction::LiteralBytes {
            bytes: chunk.to_vec(),
        }));
    }
    instructions.push(RiscvInstruction::Pseudo(PseudoInstruction::PopSection));
}

pub trait FragmentEffectIndex {
    fn records(&self) -> &[MultihartComparisonEffectRecord];
}
impl FragmentEffectIndex for ComposedFragmentProgram {
    fn records(&self) -> &[MultihartComparisonEffectRecord] {
        &self.comparison_effects
    }
}
