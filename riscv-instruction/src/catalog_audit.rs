//! Stable, catalog-wide execution-audit planning and report types.
//!
//! The planner deliberately operates on every checked-in Unified DB instruction.  It does not
//! consult a provider allow-list, silently complete a caller's generation request, or drop an
//! instruction when no generation strategy or external-tool capability exists.  Tool-facing
//! runners consume the explicit extension plan and turn every catalog row into exactly one final
//! [`CatalogAuditStatus`].

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write as _;
use std::sync::OnceLock;

use enum_iterator::all;
pub use riscv_instruction_schema::{
    ExtensionCatalog, ISABase, Instruction, MemoryAccessKind, OperandKind, OperandUsage,
    RegisterBank, UnifiedDbSource,
};
use riscv_instruction_types::{
    AtomicInstructionProfile, AtomicRegisterPlan, AtomicTransitionPlan, CsrAccessKind, CsrBehavior,
    CsrReadResultPortability, CsrValuePattern,
};
use serde::{Deserialize, Serialize};

use crate::{RV32Extensions, RV64Extensions};

/// Version 6 adds portable-vs-record-only CSR read-result evidence and the
/// exact common seed used before comparable pure reads.
pub const CATALOG_AUDIT_SCHEMA_VERSION: u32 = 6;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Reproducible plan covering every checked-in instruction record.
pub struct CatalogAuditPlan {
    pub schema_version: u32,
    pub source: UnifiedDbSource,
    pub catalog_total: usize,
    pub seed: u64,
    pub instructions: Vec<CatalogInstructionAuditPlan>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Planned strategies and operands for one catalog instruction.
pub struct CatalogInstructionAuditPlan {
    pub catalog_index: usize,
    pub trace_id: u64,
    pub instruction_name: String,
    pub extension: String,
    pub availability: Vec<ISABase>,
    pub variants: Vec<CatalogVariantAuditPlan>,
    pub operands: Vec<CatalogOperandAuditPlan>,
    pub integer_register_operands: Vec<String>,
    pub floating_register_operands: Vec<String>,
    pub vector_register_operands: Vec<String>,
    pub immediate_operands: Vec<ImmediateOperandAuditPlan>,
    pub memory: Option<MemoryAuditPlan>,
    pub csr_operands: Vec<String>,
    pub privilege_state_requirements: Vec<String>,
    pub control_flow: ControlFlowClassification,
    pub expected_exception_policy: ExpectedExceptionPolicy,
    pub selected_generation_strategy: GenerationStrategy,
    pub automatic_boundaries: AutomaticBoundaryPlan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// One ISA-base expansion of a catalog instruction.
pub struct CatalogVariantAuditPlan {
    pub isa_base: ISABase,
    /// Complete extension set selected by the audit planner and passed to generation verbatim.
    /// The generator must validate this set and must not add anything to it.
    pub exact_requested_extension_set: Vec<String>,
    pub generation_seed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Normalized operand metadata retained in an audit plan.
pub struct CatalogOperandAuditPlan {
    pub name: String,
    pub kind: String,
    pub usage: String,
    pub encoded_widths: BTreeMap<ISABase, u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Immediate-specific widths and restrictions retained for audit coverage.
pub struct ImmediateOperandAuditPlan {
    pub name: String,
    pub kind: String,
    pub encoded_widths: BTreeMap<ISABase, u8>,
    pub restrictions: BTreeMap<ISABase, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Addressing and footprint information for an audited memory target.
pub struct MemoryAuditPlan {
    pub footprint_class: String,
    pub fixed_bytes: Option<u16>,
    pub addressing_class: String,
    pub base_register_operand: Option<String>,
    pub base_register_fixed: Option<String>,
    pub offset_operand: Option<String>,
    pub index_register_operand: Option<String>,
    pub index_scale_log2: u8,
    pub index_zero_extend_32: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
/// Control-flow family that determines execution-capsule topology.
pub enum ControlFlowClassification {
    Linear,
    ConditionalBranch,
    DirectJump,
    IndirectJump,
    PrivilegedReturn,
    TrapOrEnvironmentCall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
/// Whether an exception is legal and whether execution must resume.
pub enum ExpectedExceptionPolicy {
    Forbidden,
    AllowedAndMustResume,
    RequiredAndMustResume,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "family", rename_all = "SCREAMING_SNAKE_CASE")]
/// Generator adapter selected for a catalog instruction.
pub enum GenerationStrategy {
    GenericOperandMetadata,
    Family(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
/// Boundary domains automatically scheduled for one target family.
pub struct AutomaticBoundaryPlan {
    pub integer_values: Vec<String>,
    pub integer_register_relationships: Vec<String>,
    pub immediate_values: Vec<String>,
    pub addresses: Vec<String>,
    pub csr_cases: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
/// Mutually exclusive final status for a catalog record.
pub enum CatalogAuditStatus {
    Pass,
    MissingStrategy,
    GenerationFailed,
    DependencyRejected,
    AssemblerUnsupported,
    SpikeUnsupported,
    UnexpectedException,
    ExpectedExceptionNotRaised,
    MarkerNotReached,
    TimeoutOrHang,
    TraceMappingFailed,
    AtomicOracleMismatch,
    NormalExitFailed,
}

impl CatalogAuditStatus {
    pub const ALL: [Self; 13] = [
        Self::Pass,
        Self::MissingStrategy,
        Self::GenerationFailed,
        Self::DependencyRejected,
        Self::AssemblerUnsupported,
        Self::SpikeUnsupported,
        Self::UnexpectedException,
        Self::ExpectedExceptionNotRaised,
        Self::MarkerNotReached,
        Self::TimeoutOrHang,
        Self::TraceMappingFailed,
        Self::AtomicOracleMismatch,
        Self::NormalExitFailed,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
/// Result of one intermediate generation/tool/execution stage.
pub enum StageValidationResult {
    NotRun,
    Pass,
    Unsupported,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
/// Encoding class of the source used by a CSR operation.
pub enum CatalogCsrSourceKind {
    Register,
    Immediate,
}

/// Typed CSR access and readback evidence for one generated attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogCsrAttemptObservation {
    pub address: String,
    /// Numeric 12-bit CSR encoding. This remains present even when GNU does
    /// not know the Unified DB symbolic name.
    #[serde(default)]
    pub address_number: Option<u16>,
    pub access_kind: CsrAccessKind,
    pub source_kind: CatalogCsrSourceKind,
    pub source_encoded_value: u8,
    pub source_value_hex: Option<String>,
    pub pure_read: bool,
    pub write_attempted: bool,
    pub architecturally_read_only: bool,
    /// Whether a raw target `rd` value participates in ordinary equality
    /// comparison, or is recorded only because conforming CPUs may differ.
    pub read_result_portability: CsrReadResultPortability,
    /// `true` means the target `rd` was allocated from the dedicated
    /// implementation-dynamic CSR result register range.
    pub result_register_record_only: bool,
    pub result_register: Option<String>,
    pub result_register_range: Option<(u8, u8)>,
    /// Pure comparable reads may install this common pre-target seed and
    /// restore the incoming CSR state after the original opcode.
    pub pure_read_seed_pattern: Option<CsrValuePattern>,
    pub pure_read_seed_value_hex: Option<String>,
    pub selected_value_pattern: Option<CsrValuePattern>,
    pub behavior: Option<CsrBehavior>,
    pub readback_register: Option<String>,
    pub readback_value_hex: Option<String>,
    pub restore_instruction: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Full evidence for one ISA-base/seed attempt.
pub struct CatalogAuditAttempt {
    pub isa_base: ISABase,
    pub exact_requested_extension_set: Vec<String>,
    pub generation_seed: u64,
    /// Deterministic semantic coverage-cycle index, or `None` for ordinary random sampling.
    #[serde(default)]
    pub value_coverage_cycle_index: Option<u64>,
    /// Stable description of the value/state domains enabled for this attempt.
    #[serde(default)]
    pub planned_value_coverage: Vec<String>,
    pub generated_instruction_sequence: Vec<String>,
    pub original_typed_opcode: Option<String>,
    pub assembler_validation: StageValidationResult,
    pub spike_capability_validation: StageValidationResult,
    pub spike_execution: StageValidationResult,
    pub target_trace_identity: Option<String>,
    pub target_pc: Option<u64>,
    pub last_committed_pc: Option<u64>,
    pub target_exception_result: Vec<String>,
    /// Register values reconstructed immediately before the target instruction executes.
    /// Vector values can remain unavailable when the provider trace does not expose vector writes;
    /// their deterministic staging pattern is still recorded in `planned_value_coverage`.
    #[serde(default)]
    pub target_operand_values: Vec<CatalogObservedOperandValue>,
    /// AMO/CAS-specific transition evidence. Non-AMO/CAS catalog attempts
    /// serialize this as `null` rather than fabricating a semantic result.
    #[serde(default)]
    pub atomic_observation: Option<CatalogAtomicExecutionObservation>,
    /// Typed CSR access, value class, post-write readback, and restoration
    /// evidence. Non-CSR attempts serialize this as `null`.
    #[serde(default)]
    pub csr_observation: Option<CatalogCsrAttemptObservation>,
    pub continuation_marker: String,
    pub continuation_marker_reached: bool,
    pub final_normal_exit: bool,
    pub final_status: CatalogAuditStatus,
    pub failure_detail: Option<String>,
    pub artifact_paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Operand value reconstructed at target retirement time.
pub struct CatalogObservedOperandValue {
    pub operand_name: String,
    pub register: String,
    pub register_bank: String,
    /// Full architectural raw value rendered as hexadecimal, without JSON number truncation.
    pub raw_value_hex: Option<String>,
    #[serde(default)]
    pub value_classes: Vec<String>,
}

/// Result of the optional single-hart AMO/CAS semantic adapter.  This is kept
/// independent of the catalog execution status: a GNU/Spike execution can be
/// structurally valid while the extra semantic adapter is not selected, has an
/// unsatisfiable explicitly requested alias relationship, or detects an oracle
/// mismatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AtomicExecutionResult {
    NotRun,
    Pass,
    UnsatisfiableConfiguration,
    OracleMismatch,
    NotExecuted,
}

/// Typed values, register assignment, and observed evidence for one AMO/CAS
/// transition.  The bit-vector fields remain strings so the report preserves
/// AMOCAS.Q's full 128-bit state without JSON number truncation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogAtomicExecutionObservation {
    pub profile: AtomicInstructionProfile,
    pub transition: AtomicTransitionPlan,
    pub registers: AtomicRegisterPlan,
    pub address_hex: String,
    pub expected_old_value_hex: String,
    pub expected_final_memory_hex: String,
    pub observed_old_value_hex: Option<String>,
    pub observed_final_memory_hex: Option<String>,
    pub result: AtomicExecutionResult,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Plan plus all attempts and the final classification for one catalog row.
pub struct CatalogAuditRecord {
    #[serde(flatten)]
    pub plan: CatalogInstructionAuditPlan,
    pub attempts: Vec<CatalogAuditAttempt>,
    pub generated_success: bool,
    pub final_status: CatalogAuditStatus,
    pub failure_category: CatalogAuditStatus,
    pub reproducible_artifact_paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Denominator and mutually exclusive status totals for an audit report.
pub struct CatalogAuditSummary {
    pub catalog_total: usize,
    pub reported_total: usize,
    pub silently_omitted: usize,
    pub generated_success: usize,
    pub generation_failed: usize,
    pub missing_strategy: usize,
    pub dependency_rejected: usize,
    pub assembler_unsupported: usize,
    pub spike_unsupported: usize,
    pub unexpected_exception: usize,
    pub expected_exception_not_raised: usize,
    pub marker_not_reached: usize,
    pub timeout_or_hang: usize,
    pub trace_mapping_failed: usize,
    pub atomic_oracle_mismatch: usize,
    pub normal_exit_failed: usize,
    pub normal_exit: usize,
    pub mutually_exclusive_status_total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Complete catalog execution report.
pub struct CatalogAuditReport {
    pub schema_version: u32,
    pub source: UnifiedDbSource,
    pub seed: u64,
    pub summary: CatalogAuditSummary,
    pub records: Vec<CatalogAuditRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Failure of report denominator or exclusivity invariants.
pub enum CatalogAuditInvariantError {
    CatalogTotalMismatch { expected: usize, actual: usize },
    ReportedTotalMismatch { expected: usize, actual: usize },
    DuplicateInstruction(String),
    SilentlyOmitted(usize),
    StatusTotalMismatch { expected: usize, actual: usize },
}

impl std::fmt::Display for CatalogAuditInvariantError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CatalogTotalMismatch { expected, actual } => {
                write!(f, "catalog_total must be {expected}, got {actual}")
            }
            Self::ReportedTotalMismatch { expected, actual } => {
                write!(f, "reported_total must be {expected}, got {actual}")
            }
            Self::DuplicateInstruction(name) => {
                write!(
                    f,
                    "instruction `{name}` appears more than once in the audit report"
                )
            }
            Self::SilentlyOmitted(count) => write!(f, "silently_omitted must be zero, got {count}"),
            Self::StatusTotalMismatch { expected, actual } => write!(
                f,
                "mutually exclusive final-status count must be {expected}, got {actual}"
            ),
        }
    }
}

impl std::error::Error for CatalogAuditInvariantError {}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Failure to construct an exact extension plan for a catalog variant.
pub enum CatalogExtensionPlanError {
    InstructionUnavailable {
        instruction: String,
        isa_base: ISABase,
    },
    UnknownExtension(String),
    Unsatisfiable {
        extension: String,
        isa_base: ISABase,
    },
    UnknownRuntimeExtension {
        extension: String,
        isa_base: ISABase,
    },
}

impl std::fmt::Display for CatalogExtensionPlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InstructionUnavailable {
                instruction,
                isa_base,
            } => write!(
                f,
                "instruction `{instruction}` is unavailable for {isa_base}"
            ),
            Self::UnknownExtension(extension) => {
                write!(f, "catalog references unknown extension `{extension}`")
            }
            Self::Unsatisfiable {
                extension,
                isa_base,
            } => write!(
                f,
                "extension `{extension}` has no satisfiable explicit requirement branch for {isa_base}"
            ),
            Self::UnknownRuntimeExtension {
                extension,
                isa_base,
            } => write!(
                f,
                "extension `{extension}` has no generated runtime enum variant for {isa_base}"
            ),
        }
    }
}

impl std::error::Error for CatalogExtensionPlanError {}

pub fn checked_in_instruction_catalog() -> &'static [Instruction] {
    static CATALOG: OnceLock<Vec<Instruction>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("../../assets/riscv_instructions.json"))
            .expect("parse checked-in instruction catalog")
    })
}

pub fn checked_in_extension_catalog() -> &'static ExtensionCatalog {
    static CATALOG: OnceLock<ExtensionCatalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("../../assets/riscv_extensions.json"))
            .expect("parse checked-in extension catalog")
    })
}

pub fn build_catalog_audit_plan(seed: u64) -> Result<CatalogAuditPlan, CatalogExtensionPlanError> {
    let catalog = checked_in_instruction_catalog();
    let extension_catalog = checked_in_extension_catalog();
    let instructions = catalog
        .iter()
        .enumerate()
        .map(|(catalog_index, instruction)| {
            build_instruction_plan(catalog_index, instruction, extension_catalog, seed)
        })
        .collect::<Result<Vec<_>, _>>()?;

    Ok(CatalogAuditPlan {
        schema_version: CATALOG_AUDIT_SCHEMA_VERSION,
        source: extension_catalog.source.clone(),
        catalog_total: catalog.len(),
        seed,
        instructions,
    })
}

fn build_instruction_plan(
    catalog_index: usize,
    instruction: &Instruction,
    extension_catalog: &ExtensionCatalog,
    seed: u64,
) -> Result<CatalogInstructionAuditPlan, CatalogExtensionPlanError> {
    let trace_id = catalog_index as u64 + 1;
    let variants = instruction
        .isa_bases
        .iter()
        .copied()
        .map(|isa_base| {
            Ok(CatalogVariantAuditPlan {
                isa_base,
                exact_requested_extension_set: explicit_extension_plan(
                    instruction,
                    isa_base,
                    extension_catalog,
                )?,
                generation_seed: derive_variant_seed(seed, trace_id, isa_base),
            })
        })
        .collect::<Result<Vec<_>, CatalogExtensionPlanError>>()?;

    let operands = instruction
        .operands
        .iter()
        .map(|operand| CatalogOperandAuditPlan {
            name: operand.name.clone(),
            kind: operand.kind.to_string(),
            usage: format!("{:?}", operand.usage(instruction)),
            encoded_widths: operand
                .bit_lengths
                .iter()
                .map(|(base, width)| (*base, *width))
                .collect(),
        })
        .collect();
    let register_operands = |bank| {
        instruction
            .operands
            .iter()
            .filter_map(|operand| match operand.kind {
                OperandKind::Register(spec) if spec.bank == bank => Some(operand.name.clone()),
                OperandKind::RegisterPair(spec) if spec.bank == bank => Some(operand.name.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let immediate_operands = instruction
        .operands
        .iter()
        .filter_map(|operand| {
            let OperandKind::Immediate(spec) = operand.kind else {
                return None;
            };
            let restrictions = instruction
                .isa_bases
                .iter()
                .copied()
                .map(|base| {
                    let rendered = operand.restrictions_for(base).map_or_else(
                        || "unrestricted encoded domain".to_string(),
                        |restriction| format!("{restriction:?}"),
                    );
                    (base, rendered)
                })
                .collect();
            Some(ImmediateOperandAuditPlan {
                name: operand.name.clone(),
                kind: spec.kind.to_string(),
                encoded_widths: operand
                    .bit_lengths
                    .iter()
                    .map(|(base, width)| (*base, *width))
                    .collect(),
                restrictions,
            })
        })
        .collect::<Vec<_>>();
    let csr_operands = instruction
        .operands
        .iter()
        .filter(|operand| matches!(operand.kind, OperandKind::Csr(_)))
        .map(|operand| operand.name.clone())
        .collect::<Vec<_>>();
    let control_flow = classify_control_flow(instruction);
    let selected_generation_strategy = select_generation_strategy(instruction, control_flow);
    let expected_exception_policy = expected_exception_policy(instruction, control_flow);
    let memory = instruction.memory_access.as_ref().map(|memory| {
        let (footprint_class, fixed_bytes) = match memory.access {
            MemoryAccessKind::Fixed { bytes } => ("FIXED".to_string(), Some(bytes)),
            MemoryAccessKind::Vector => ("VECTOR_STATE_DEPENDENT".to_string(), None),
            MemoryAccessKind::CacheBlock => ("CACHE_BLOCK".to_string(), None),
            MemoryAccessKind::Prefetch => ("PREFETCH_HINT".to_string(), None),
        };
        let addressing_class = if memory.index_register_operand.is_some() {
            if memory.index_scale_log2 == 0 {
                "BASE_PLUS_INDEX"
            } else {
                "BASE_PLUS_SCALED_INDEX"
            }
        } else {
            match (
                memory.base_register_operand.as_ref(),
                memory.base_register_fixed.as_ref(),
                memory.offset_operand.as_ref(),
            ) {
                (Some(_), _, Some(_)) => "BASE_PLUS_OFFSET",
                (Some(_), _, None) => "BASE_REGISTER",
                (_, Some(_), Some(_)) => "FIXED_BASE_PLUS_OFFSET",
                (_, Some(_), None) => "FIXED_BASE_REGISTER",
                _ => "IMPLICIT_OR_STATE_DEPENDENT",
            }
        }
        .to_string();
        MemoryAuditPlan {
            footprint_class,
            fixed_bytes,
            addressing_class,
            base_register_operand: memory.base_register_operand.clone(),
            base_register_fixed: memory.base_register_fixed.clone(),
            offset_operand: memory.offset_operand.clone(),
            index_register_operand: memory.index_register_operand.clone(),
            index_scale_log2: memory.index_scale_log2,
            index_zero_extend_32: memory.index_zero_extend_32,
        }
    });

    let integer_register_operands = register_operands(RegisterBank::Integer);
    let floating_register_operands = register_operands(RegisterBank::FloatingPoint);
    let vector_register_operands = register_operands(RegisterBank::Vector);
    let automatic_boundaries = automatic_boundaries(
        !integer_register_operands.is_empty(),
        !immediate_operands.is_empty(),
        memory.is_some(),
        !csr_operands.is_empty(),
    );

    Ok(CatalogInstructionAuditPlan {
        catalog_index,
        trace_id,
        instruction_name: instruction.name.clone(),
        extension: instruction.extension.to_string(),
        availability: instruction.isa_bases.clone(),
        variants,
        operands,
        integer_register_operands,
        floating_register_operands,
        vector_register_operands,
        immediate_operands,
        memory,
        csr_operands,
        privilege_state_requirements: privilege_state_requirements(instruction),
        control_flow,
        expected_exception_policy,
        selected_generation_strategy,
        automatic_boundaries,
    })
}

fn derive_variant_seed(seed: u64, trace_id: u64, isa_base: ISABase) -> u64 {
    let base_tag = match isa_base {
        ISABase::RV32 => 0x5256_3332_0000_0000,
        ISABase::RV64 => 0x5256_3634_0000_0000,
    };
    seed ^ base_tag ^ trace_id.wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

fn explicit_extension_plan(
    instruction: &Instruction,
    isa_base: ISABase,
    extension_catalog: &ExtensionCatalog,
) -> Result<Vec<String>, CatalogExtensionPlanError> {
    if !instruction.isa_bases.contains(&isa_base) {
        return Err(CatalogExtensionPlanError::InstructionUnavailable {
            instruction: instruction.name.clone(),
            isa_base,
        });
    }

    let mut selected = BTreeSet::new();
    let primary = instruction.extension.to_string();
    if primary == "E" {
        selected.insert("E".to_string());
    } else {
        selected.insert("I".to_string());
    }
    selected.insert(primary);
    // The executable audit harness installs mtvec and resumes recoverable traps.  Zicsr is an
    // explicit harness requirement and is therefore part of the reported request, never a hidden
    // addition by generation or the Spike wrapper.
    selected.insert("Zicsr".to_string());
    // Execution capsules have their own architectural requirements.  Keep those requirements
    // in the exact reported request so neither generation nor Spike silently changes the ISA.
    //
    // The directed WFI/WRS.NTO capsule enters S-mode with mstatus.TW set and returns through an
    // M-mode trap handler.  The runtime contract therefore requires Sm, S, U, and Zicsr even when
    // the target instruction itself only belongs to Sm or Zawrs.
    if matches!(instruction.name.as_str(), "wfi" | "wrs.nto") {
        selected.extend(["Sm".to_string(), "S".to_string(), "U".to_string()]);
    }
    // Vector crypto operations work on element groups of at least 128 bits.  The generic audit
    // vector configuration deliberately uses VLEN=128, so make that implementation capability
    // explicit.  Zvl* is a minimum-VLEN contract, not an opcode substitution or an inferred
    // instruction dependency.
    if vector_crypto_requires_vlen_128(&instruction.name) {
        selected.insert("Zvl128b".to_string());
    }
    selected.extend(
        instruction
            .required_extensions_for(isa_base)
            .iter()
            .map(ToString::to_string),
    );

    solve_extension_requirements(selected, isa_base, extension_catalog, 0)
        .map(|values| values.into_iter().collect())
}

fn vector_crypto_requires_vlen_128(name: &str) -> bool {
    ["vaes", "vghsh", "vgmul", "vsha2", "vsm3", "vsm4"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

fn solve_extension_requirements(
    selected: BTreeSet<String>,
    isa_base: ISABase,
    extension_catalog: &ExtensionCatalog,
    depth: usize,
) -> Result<BTreeSet<String>, CatalogExtensionPlanError> {
    if depth > extension_catalog.extensions.len().saturating_mul(2) {
        return Err(CatalogExtensionPlanError::Unsatisfiable {
            extension: "requirement recursion limit".to_string(),
            isa_base,
        });
    }

    for extension_name in selected.iter() {
        let metadata = extension_catalog
            .extensions
            .iter()
            .find(|metadata| metadata.name.as_str() == extension_name)
            .ok_or_else(|| CatalogExtensionPlanError::UnknownExtension(extension_name.clone()))?;
        if !metadata.supported_bases.contains(&isa_base) {
            return Err(CatalogExtensionPlanError::Unsatisfiable {
                extension: extension_name.clone(),
                isa_base,
            });
        }
        let branches = metadata.requirements.get(&isa_base);
        let Some(branches) = branches else {
            continue;
        };
        if branches.iter().any(|branch| {
            branch
                .all_of
                .iter()
                .all(|required| selected.contains(required.as_str()))
                && branch
                    .none_of
                    .iter()
                    .all(|forbidden| !selected.contains(forbidden.as_str()))
        }) {
            continue;
        }

        let mut candidates = branches
            .iter()
            .filter(|branch| {
                branch
                    .none_of
                    .iter()
                    .all(|forbidden| !selected.contains(forbidden.as_str()))
            })
            .collect::<Vec<_>>();
        candidates.sort_by_key(|branch| {
            let missing = branch
                .all_of
                .iter()
                .filter(|required| !selected.contains(required.as_str()))
                .count();
            let names = branch
                .all_of
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            (missing, names)
        });

        for branch in candidates {
            let mut next = selected.clone();
            next.extend(branch.all_of.iter().map(ToString::to_string));
            if next == selected {
                continue;
            }
            if let Ok(solution) =
                solve_extension_requirements(next, isa_base, extension_catalog, depth + 1)
            {
                return Ok(solution);
            }
        }
        return Err(CatalogExtensionPlanError::Unsatisfiable {
            extension: extension_name.clone(),
            isa_base,
        });
    }

    Ok(selected)
}

pub fn rv32_extensions_from_names(
    names: &[String],
) -> Result<Vec<RV32Extensions>, CatalogExtensionPlanError> {
    names
        .iter()
        .map(|name| {
            all::<RV32Extensions>()
                .find(|extension| extension.to_string() == *name)
                .ok_or_else(|| CatalogExtensionPlanError::UnknownRuntimeExtension {
                    extension: name.clone(),
                    isa_base: ISABase::RV32,
                })
        })
        .collect()
}

pub fn rv64_extensions_from_names(
    names: &[String],
) -> Result<Vec<RV64Extensions>, CatalogExtensionPlanError> {
    names
        .iter()
        .map(|name| {
            all::<RV64Extensions>()
                .find(|extension| extension.to_string() == *name)
                .ok_or_else(|| CatalogExtensionPlanError::UnknownRuntimeExtension {
                    extension: name.clone(),
                    isa_base: ISABase::RV64,
                })
        })
        .collect()
}

fn classify_control_flow(instruction: &Instruction) -> ControlFlowClassification {
    if matches!(
        instruction.name.as_str(),
        "mret" | "sret" | "mnret" | "dret"
    ) {
        return ControlFlowClassification::PrivilegedReturn;
    }
    if instruction.name.starts_with("ecall")
        || matches!(instruction.name.as_str(), "ebreak" | "c.ebreak")
    {
        return ControlFlowClassification::TrapOrEnvironmentCall;
    }
    let Some(control_flow) = instruction.semantics.control_flow.as_ref() else {
        return ControlFlowClassification::Linear;
    };
    if control_flow.branches {
        ControlFlowClassification::ConditionalBranch
    } else if control_flow.target_register_operand.is_some()
        || control_flow.target_fixed_register.is_some()
    {
        ControlFlowClassification::IndirectJump
    } else if control_flow.jumps {
        ControlFlowClassification::DirectJump
    } else {
        ControlFlowClassification::Linear
    }
}

fn select_generation_strategy(
    instruction: &Instruction,
    control_flow: ControlFlowClassification,
) -> GenerationStrategy {
    let name = instruction.name.as_str();
    let family = if matches!(control_flow, ControlFlowClassification::ConditionalBranch) {
        Some("branch")
    } else if matches!(control_flow, ControlFlowClassification::DirectJump) {
        Some("direct_jump")
    } else if matches!(control_flow, ControlFlowClassification::IndirectJump) {
        Some("indirect_jump")
    } else if matches!(control_flow, ControlFlowClassification::PrivilegedReturn) {
        Some("privileged_return")
    } else if matches!(
        control_flow,
        ControlFlowClassification::TrapOrEnvironmentCall
    ) {
        Some("intentional_fault")
    } else if name.starts_with("aes32") {
        Some("aes32_byte_select")
    } else if name == "aes64ks1i" || name == "aes64ks2" {
        Some("aes64_key_schedule")
    } else if name.starts_with("sm4") {
        Some("sm4")
    } else if name.starts_with("div") || name.starts_with("rem") {
        Some("division_remainder")
    } else if name.starts_with("lr.") || name.starts_with("sc.") {
        Some("lr_sc")
    } else if name.starts_with("amo") {
        Some("amo")
    } else if instruction.semantics.csr.is_some() {
        Some("csr")
    } else if instruction.uses_vector_registers() && instruction.memory_access.is_some() {
        Some("vector_memory")
    } else if instruction.uses_vector_registers() {
        Some("vector")
    } else if instruction.uses_floating_point_registers() {
        Some("floating_rounding_fflags")
    } else {
        None
    };

    family.map_or(GenerationStrategy::GenericOperandMetadata, |family| {
        GenerationStrategy::Family(family.to_string())
    })
}

fn expected_exception_policy(
    instruction: &Instruction,
    control_flow: ControlFlowClassification,
) -> ExpectedExceptionPolicy {
    // The bounded wait capsule deliberately runs WFI/WRS.NTO in S-mode with mstatus.TW=1.
    // A timeout illegal-instruction trap is therefore an accepted outcome and must resume at the
    // capsule's exact continuation.  WRS.STO has its own bounded behavior and does not use this
    // policy.
    if matches!(instruction.name.as_str(), "wfi" | "wrs.nto") {
        return ExpectedExceptionPolicy::AllowedAndMustResume;
    }
    if matches!(
        control_flow,
        ControlFlowClassification::TrapOrEnvironmentCall
    ) {
        return ExpectedExceptionPolicy::RequiredAndMustResume;
    }
    if matches!(control_flow, ControlFlowClassification::PrivilegedReturn)
        || instruction.semantics.csr.is_some()
        || instruction.extension.as_str() == "Zicfiss"
        || instruction.extension.as_str().starts_with('S')
        || instruction.extension.as_str() == "H"
    {
        return ExpectedExceptionPolicy::AllowedAndMustResume;
    }
    ExpectedExceptionPolicy::Forbidden
}

fn privilege_state_requirements(instruction: &Instruction) -> Vec<String> {
    let mut requirements = BTreeSet::new();
    let extension = instruction.extension.as_str();
    if extension.starts_with("Sm") || matches!(extension, "M" | "Zicsr") {
        requirements.insert("machine-mode architectural access");
    }
    if extension.starts_with("Ss")
        || extension.starts_with("Sv")
        || extension.starts_with("Sh")
        || matches!(extension, "S" | "H")
    {
        requirements.insert("supervisor/privileged execution state");
    }
    if instruction.uses_floating_point_registers() {
        requirements.insert("floating-point state enabled (mstatus.FS)");
    }
    if instruction.uses_vector_registers() {
        requirements.insert("vector state enabled and initialized (mstatus.VS, vtype, vl)");
    }
    if instruction.semantics.csr.is_some() {
        requirements.insert("selected CSR must exist and satisfy privilege/read-write policy");
    }
    requirements.into_iter().map(str::to_string).collect()
}

fn automatic_boundaries(
    has_integer_registers: bool,
    has_immediates: bool,
    has_memory: bool,
    has_csrs: bool,
) -> AutomaticBoundaryPlan {
    AutomaticBoundaryPlan {
        integer_values: has_integer_registers
            .then(|| {
                [
                    "ZERO",
                    "ONE",
                    "NEGATIVE_ONE",
                    "ALL_ONES",
                    "SIGNED_MINIMUM",
                    "SIGNED_MAXIMUM",
                    "SIGNED_BOUNDARY_NEIGHBORS",
                    "LEAST_SIGNIFICANT_ONE",
                    "MOST_SIGNIFICANT_ONE",
                    "ALTERNATING_BITS_LOW",
                    "ALTERNATING_BITS_HIGH",
                    "SPARSE_BITS",
                    "DENSE_BITS",
                    "POWER_OF_TWO_NEIGHBORHOOD",
                    "SEEDED_HIGH_ENTROPY",
                    "RV64_LOW_WORD_WITH_HIGH_WORD_NOISE",
                ]
                .into_iter()
                .map(str::to_string)
                .collect()
            })
            .unwrap_or_default(),
        integer_register_relationships: has_integer_registers
            .then(|| {
                [
                    "ALL_DISTINCT",
                    "DESTINATION_ALIASES_SOURCE_1",
                    "DESTINATION_ALIASES_SOURCE_2",
                    "SOURCES_ALIAS_DESTINATION_DISTINCT",
                    "ALL_ALIAS",
                    "SOURCE_1_IS_X0",
                    "SOURCE_2_IS_X0",
                    "MINIMUM_CONFIGURED_REGISTER",
                    "MAXIMUM_CONFIGURED_REGISTER",
                ]
                .into_iter()
                .map(str::to_string)
                .collect()
            })
            .unwrap_or_default(),
        immediate_values: has_immediates
            .then(|| {
                [
                    "MINIMUM_LEGAL",
                    "ZERO",
                    "ONE",
                    "MIDDLE_NON_BOUNDARY",
                    "MAXIMUM_MINUS_ONE",
                    "MAXIMUM",
                    "SIGNED_MINIMUM",
                    "NEGATIVE_ONE",
                    "SIGN_BOUNDARY",
                    "RESERVED_INTENTIONAL_EXCEPTION_ONLY",
                ]
                .into_iter()
                .map(str::to_string)
                .collect()
            })
            .unwrap_or_default(),
        addresses: has_memory
            .then(|| {
                [
                    "ALIGNED_INTERIOR",
                    "LOWEST_VALID",
                    "HIGHEST_VALID",
                    "NATURAL_ALIGNMENT_BOUNDARY",
                    "MISALIGNED",
                    "CACHE_LINE_EDGE",
                    "CACHE_LINE_SPLIT",
                    "PAGE_EDGE",
                    "PAGE_SPLIT",
                    "XLEN_WRAPAROUND",
                    "MAPPED_OUTSIDE",
                    "EXPLICIT_FAULT",
                ]
                .into_iter()
                .map(str::to_string)
                .collect()
            })
            .unwrap_or_default(),
        csr_cases: has_csrs
            .then(|| {
                [
                    "PRESENT",
                    "ABSENT",
                    "PURE_READ",
                    "WRITE",
                    "ZERO",
                    "ALL_WRITABLE_BITS",
                    "WALKING_ONE",
                    "WALKING_ZERO",
                    "ALTERNATING_BITS_LOW",
                    "ALTERNATING_BITS_HIGH",
                    "LEAST_FIELD_BOUNDARY",
                    "GREATEST_FIELD_BOUNDARY",
                    "XLEN_MOST_SIGNIFICANT_BIT",
                    "SEEDED_LEGAL",
                    "WARL_LEGAL",
                    "WARL_COERCION_EXPLICIT_ONLY",
                    "WLRL_LEGAL",
                    "WPRI_PRESERVED",
                    "POST_WRITE_READBACK",
                    "SAVE_RESTORE",
                    "PRIVILEGE_VIOLATION",
                    "STATEEN_DELEGATION_GATING",
                ]
                .into_iter()
                .map(str::to_string)
                .collect()
            })
            .unwrap_or_default(),
    }
}

impl CatalogAuditReport {
    pub fn from_records(plan: &CatalogAuditPlan, records: Vec<CatalogAuditRecord>) -> Self {
        let summary = summarize(plan.catalog_total, &records);
        Self {
            schema_version: CATALOG_AUDIT_SCHEMA_VERSION,
            source: plan.source.clone(),
            seed: plan.seed,
            summary,
            records,
        }
    }

    pub fn validate_invariants(
        &self,
        expected_catalog_total: usize,
    ) -> Result<(), CatalogAuditInvariantError> {
        if self.summary.catalog_total != expected_catalog_total {
            return Err(CatalogAuditInvariantError::CatalogTotalMismatch {
                expected: expected_catalog_total,
                actual: self.summary.catalog_total,
            });
        }
        if self.summary.reported_total != expected_catalog_total {
            return Err(CatalogAuditInvariantError::ReportedTotalMismatch {
                expected: expected_catalog_total,
                actual: self.summary.reported_total,
            });
        }
        let mut names = HashSet::with_capacity(self.records.len());
        for record in &self.records {
            if !names.insert(record.plan.instruction_name.clone()) {
                return Err(CatalogAuditInvariantError::DuplicateInstruction(
                    record.plan.instruction_name.clone(),
                ));
            }
        }
        if self.summary.silently_omitted != 0 {
            return Err(CatalogAuditInvariantError::SilentlyOmitted(
                self.summary.silently_omitted,
            ));
        }
        if self.summary.mutually_exclusive_status_total != expected_catalog_total {
            return Err(CatalogAuditInvariantError::StatusTotalMismatch {
                expected: expected_catalog_total,
                actual: self.summary.mutually_exclusive_status_total,
            });
        }
        Ok(())
    }

    pub fn render_markdown(&self) -> String {
        let mut output = String::new();
        let summary = &self.summary;
        writeln!(output, "# RISC-V Full Catalog Execution Audit\n").unwrap();
        writeln!(
            output,
            "- Unified DB: `{}` / `{}` / `{}`",
            self.source.repository, self.source.branch, self.source.commit
        )
        .unwrap();
        writeln!(output, "- Seed: `{}`", self.seed).unwrap();
        writeln!(output, "- Catalog total: `{}`", summary.catalog_total).unwrap();
        writeln!(output, "- Reported total: `{}`", summary.reported_total).unwrap();
        writeln!(
            output,
            "- Silently omitted: `{}`\n",
            summary.silently_omitted
        )
        .unwrap();
        writeln!(output, "| Final status | Count |").unwrap();
        writeln!(output, "| --- | ---: |").unwrap();
        for (label, count) in [
            ("PASS", summary.normal_exit),
            ("MISSING_STRATEGY", summary.missing_strategy),
            ("GENERATION_FAILED", summary.generation_failed),
            ("DEPENDENCY_REJECTED", summary.dependency_rejected),
            ("ASSEMBLER_UNSUPPORTED", summary.assembler_unsupported),
            ("SPIKE_UNSUPPORTED", summary.spike_unsupported),
            ("UNEXPECTED_EXCEPTION", summary.unexpected_exception),
            (
                "EXPECTED_EXCEPTION_NOT_RAISED",
                summary.expected_exception_not_raised,
            ),
            ("MARKER_NOT_REACHED", summary.marker_not_reached),
            ("TIMEOUT_OR_HANG", summary.timeout_or_hang),
            ("TRACE_MAPPING_FAILED", summary.trace_mapping_failed),
            ("ATOMIC_ORACLE_MISMATCH", summary.atomic_oracle_mismatch),
            ("NORMAL_EXIT_FAILED", summary.normal_exit_failed),
        ] {
            writeln!(output, "| `{label}` | {count} |").unwrap();
        }
        writeln!(output, "\n## Per-instruction result\n").unwrap();
        writeln!(
            output,
            "| # | Instruction | Extension | XLEN | Strategy | Final status |"
        )
        .unwrap();
        writeln!(output, "| ---: | --- | --- | --- | --- | --- |").unwrap();
        for record in &self.records {
            let xlen = record
                .plan
                .availability
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            writeln!(
                output,
                "| {} | `{}` | `{}` | {} | `{:?}` | `{:?}` |",
                record.plan.trace_id,
                record.plan.instruction_name,
                record.plan.extension,
                xlen,
                record.plan.selected_generation_strategy,
                record.final_status,
            )
            .unwrap();
        }
        output
    }
}

fn summarize(catalog_total: usize, records: &[CatalogAuditRecord]) -> CatalogAuditSummary {
    let count = |status| {
        records
            .iter()
            .filter(|record| record.final_status == status)
            .count()
    };
    let status_total = CatalogAuditStatus::ALL
        .iter()
        .map(|status| count(*status))
        .sum();
    CatalogAuditSummary {
        catalog_total,
        reported_total: records.len(),
        silently_omitted: catalog_total.saturating_sub(records.len()),
        generated_success: records
            .iter()
            .filter(|record| record.generated_success)
            .count(),
        generation_failed: count(CatalogAuditStatus::GenerationFailed),
        missing_strategy: count(CatalogAuditStatus::MissingStrategy),
        dependency_rejected: count(CatalogAuditStatus::DependencyRejected),
        assembler_unsupported: count(CatalogAuditStatus::AssemblerUnsupported),
        spike_unsupported: count(CatalogAuditStatus::SpikeUnsupported),
        unexpected_exception: count(CatalogAuditStatus::UnexpectedException),
        expected_exception_not_raised: count(CatalogAuditStatus::ExpectedExceptionNotRaised),
        marker_not_reached: count(CatalogAuditStatus::MarkerNotReached),
        timeout_or_hang: count(CatalogAuditStatus::TimeoutOrHang),
        trace_mapping_failed: count(CatalogAuditStatus::TraceMappingFailed),
        atomic_oracle_mismatch: count(CatalogAuditStatus::AtomicOracleMismatch),
        normal_exit_failed: count(CatalogAuditStatus::NormalExitFailed),
        normal_exit: count(CatalogAuditStatus::Pass),
        mutually_exclusive_status_total: status_total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_catalog_plan_has_every_instruction_exactly_once() {
        let plan = build_catalog_audit_plan(0x4155_4449_545f_5345).unwrap();
        assert_eq!(plan.source.branch, "main");
        assert_eq!(
            plan.source.commit,
            "79922bb4fdf987be018cd3279a0bef1052ca67ad"
        );
        assert_eq!(plan.catalog_total, 1_377);
        assert_eq!(plan.instructions.len(), 1_377);
        let names = plan
            .instructions
            .iter()
            .map(|instruction| instruction.instruction_name.as_str())
            .collect::<HashSet<_>>();
        assert_eq!(names.len(), 1_377);
        assert_eq!(plan.instructions[0].trace_id, 1);
        assert_eq!(plan.instructions.last().unwrap().trace_id, 1_377);
    }

    #[test]
    fn zvabd_plan_keeps_dependency_explicit_without_promoting_to_v() {
        let plan = build_catalog_audit_plan(7).unwrap();
        let vabd = plan
            .instructions
            .iter()
            .find(|instruction| instruction.instruction_name == "vabd.vv")
            .unwrap();
        for variant in &vabd.variants {
            assert!(
                variant
                    .exact_requested_extension_set
                    .contains(&"Zvabd".to_string())
            );
            assert!(
                variant
                    .exact_requested_extension_set
                    .contains(&"Zve32x".to_string())
            );
            assert!(
                variant
                    .exact_requested_extension_set
                    .contains(&"Zvl32b".to_string())
            );
            assert!(
                variant
                    .exact_requested_extension_set
                    .contains(&"Zicsr".to_string())
            );
            assert!(
                !variant
                    .exact_requested_extension_set
                    .contains(&"V".to_string())
            );
        }
    }

    #[test]
    fn rv32_ld_sd_plans_require_zilsd_without_changing_rv64_i() {
        let plan = build_catalog_audit_plan(8).unwrap();
        for name in ["ld", "sd"] {
            let instruction = plan
                .instructions
                .iter()
                .find(|instruction| instruction.instruction_name == name)
                .unwrap();
            let rv32 = instruction
                .variants
                .iter()
                .find(|variant| variant.isa_base == ISABase::RV32)
                .unwrap();
            let rv64 = instruction
                .variants
                .iter()
                .find(|variant| variant.isa_base == ISABase::RV64)
                .unwrap();
            assert!(
                rv32.exact_requested_extension_set
                    .contains(&"Zilsd".to_string()),
                "{name} RV32 must request the register-pair extension"
            );
            assert!(
                !rv64
                    .exact_requested_extension_set
                    .contains(&"Zilsd".to_string()),
                "{name} RV64 remains owned by I"
            );
        }
    }

    #[test]
    fn rv32_compressed_pair_plans_require_zclsd_and_zilsd() {
        let plan = build_catalog_audit_plan(81).unwrap();
        for name in ["c.ld", "c.sd", "c.ldsp", "c.sdsp"] {
            let instruction = plan
                .instructions
                .iter()
                .find(|instruction| instruction.instruction_name == name)
                .unwrap_or_else(|| panic!("missing {name}"));
            let rv32 = instruction
                .variants
                .iter()
                .find(|variant| variant.isa_base == ISABase::RV32)
                .unwrap_or_else(|| panic!("missing RV32 {name}"));
            let rv64 = instruction
                .variants
                .iter()
                .find(|variant| variant.isa_base == ISABase::RV64)
                .unwrap_or_else(|| panic!("missing RV64 {name}"));

            for extension in ["Zclsd", "Zilsd"] {
                assert!(
                    rv32.exact_requested_extension_set
                        .contains(&extension.to_string()),
                    "{name} RV32 must request {extension}"
                );
                assert!(
                    !rv64
                        .exact_requested_extension_set
                        .contains(&extension.to_string()),
                    "{name} RV64 must retain scalar Zca semantics"
                );
            }
        }
    }

    #[test]
    fn non_temporal_hint_plans_preserve_compressed_companion_extensions() {
        let plan = build_catalog_audit_plan(82).unwrap();
        for name in [
            "ntl.p1",
            "ntl.pall",
            "ntl.s1",
            "ntl.all",
            "c.ntl.p1",
            "c.ntl.pall",
            "c.ntl.s1",
            "c.ntl.all",
        ] {
            let instruction = plan
                .instructions
                .iter()
                .find(|instruction| instruction.instruction_name == name)
                .unwrap_or_else(|| panic!("missing {name}"));
            for variant in &instruction.variants {
                assert!(
                    variant
                        .exact_requested_extension_set
                        .contains(&"Zihintntl".to_string()),
                    "{name} {:?} omitted Zihintntl",
                    variant.isa_base
                );
                if name.starts_with("c.") {
                    assert!(
                        variant
                            .exact_requested_extension_set
                            .contains(&"Zca".to_string()),
                        "{name} {:?} omitted Zca",
                        variant.isa_base
                    );
                }
            }
        }
    }

    #[test]
    fn wait_capsules_report_every_privilege_capability_they_use() {
        let plan = build_catalog_audit_plan(11).unwrap();
        for name in ["wfi", "wrs.nto"] {
            let instruction = plan
                .instructions
                .iter()
                .find(|instruction| instruction.instruction_name == name)
                .unwrap();
            for variant in &instruction.variants {
                for extension in ["Sm", "S", "U", "Zicsr"] {
                    assert!(
                        variant
                            .exact_requested_extension_set
                            .contains(&extension.to_string()),
                        "{name} {:?} omitted runtime capability {extension}",
                        variant.isa_base
                    );
                }
            }
        }
    }

    #[test]
    fn wait_capsules_allow_only_resumable_timeout_exceptions() {
        let plan = build_catalog_audit_plan(12).unwrap();
        for name in ["wfi", "wrs.nto"] {
            let instruction = plan
                .instructions
                .iter()
                .find(|instruction| instruction.instruction_name == name)
                .unwrap();
            assert_eq!(
                instruction.expected_exception_policy,
                ExpectedExceptionPolicy::AllowedAndMustResume
            );
        }
        let wrs_sto = plan
            .instructions
            .iter()
            .find(|instruction| instruction.instruction_name == "wrs.sto")
            .unwrap();
        assert_eq!(
            wrs_sto.expected_exception_policy,
            ExpectedExceptionPolicy::Forbidden
        );
    }

    #[test]
    fn vector_crypto_plan_reports_the_configured_minimum_vlen() {
        let plan = build_catalog_audit_plan(13).unwrap();
        for name in ["vaesef.vv", "vgmul.vv", "vsha2ch.vv", "vsm4r.vv"] {
            let instruction = plan
                .instructions
                .iter()
                .find(|instruction| instruction.instruction_name == name)
                .unwrap();
            for variant in &instruction.variants {
                assert!(
                    variant
                        .exact_requested_extension_set
                        .contains(&"Zvl128b".to_string()),
                    "{name} {:?} omitted the VLEN=128 execution capability",
                    variant.isa_base
                );
            }
        }
    }

    #[test]
    fn report_invariants_reject_omission_instead_of_shrinking_the_denominator() {
        let plan = build_catalog_audit_plan(9).unwrap();
        let report = CatalogAuditReport::from_records(&plan, Vec::new());
        assert_eq!(report.summary.catalog_total, 1_377);
        assert_eq!(report.summary.reported_total, 0);
        assert_eq!(report.summary.silently_omitted, 1_377);
        assert!(matches!(
            report.validate_invariants(1_377),
            Err(CatalogAuditInvariantError::ReportedTotalMismatch { .. })
        ));
    }
}
