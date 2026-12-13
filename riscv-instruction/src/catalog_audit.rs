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
    AssemblySyntax, ExtensionCatalog, ISABase, Instruction, MemoryAccessKind,
    MemoryConcurrencyClass, OperandKind, OperandUsage, RegisterBank, UnifiedDbSource,
};
use riscv_instruction_types::{
    AtomicInstructionProfile, AtomicRegisterPlan, AtomicTransitionPlan, CsrAccessKind, CsrBehavior,
    CsrReadResultPortability, CsrValuePattern,
};
use serde::{Deserialize, Serialize};

use crate::{RV32Extensions, RV64Extensions};

/// Version 9 makes stack-derived results explicitly witness-normalized rather
/// than classifying a compressed destination as an unconditional write filter.
pub const CATALOG_AUDIT_SCHEMA_VERSION: u32 = 9;

/// Version of the provider-facing exact-opcode denominator.  This is kept
/// separate from [`CATALOG_AUDIT_SCHEMA_VERSION`] because the catalog audit
/// records execution attempts while this plan only partitions the frozen
/// catalog against one caller-supplied, exact capability set.
pub const EXACT_INSTRUCTION_COVERAGE_SCHEMA_VERSION: u32 = 1;

/// One catalog opcode that must be generated when auditing a CPU capability
/// profile.  The primary extension is retained so callers can feed the target
/// directly into [`crate::sequence_generator::GenerationPlan`] without
/// recovering ownership from a mnemonic string.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExactInstructionCoverageTarget {
    pub catalog_index: usize,
    pub instruction_name: String,
    pub primary_extension: String,
    pub required_extensions: Vec<String>,
}

/// Why one catalog row is outside a particular CPU's exact capability
/// denominator.  Excluded rows remain explicit so `eligible + ineligible`
/// can be checked against the complete catalog rather than silently treating
/// a filtered iterator as proof of coverage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExactInstructionCoverageExclusion {
    IsaUnavailable,
    PrimaryExtensionNotEnabled { extension: String },
    MissingRequiredExtensions { extensions: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExactInstructionCoverageExcludedRow {
    pub catalog_index: usize,
    pub instruction_name: String,
    pub primary_extension: String,
    pub reason: ExactInstructionCoverageExclusion,
}

/// Complete catalog partition for one XLEN and one exact extension set.
///
/// No dependency is inserted and no unsupported opcode is removed from the
/// eligible side after this plan is built.  An execution runner may classify
/// an eligible target as generation-, assembler-, Spike-, or provider-
/// unsupported, but must still report the target exactly once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExactInstructionCoveragePlan {
    pub schema_version: u32,
    pub source: UnifiedDbSource,
    pub isa_base: ISABase,
    pub exact_supported_extension_set: Vec<String>,
    pub catalog_total: usize,
    pub eligible_total: usize,
    pub ineligible_total: usize,
    pub silently_omitted: usize,
    pub eligible_targets: Vec<ExactInstructionCoverageTarget>,
    pub ineligible_rows: Vec<ExactInstructionCoverageExcludedRow>,
}

/// Source-complete export of the checked-in real-instruction catalog. Unlike
/// a request-scoped coverage plan, this directory includes every catalog row
/// and expands each row into one explicit entry for every applicable XLEN.
/// The original normalized source record is retained verbatim in each row so
/// aliases, operand metadata, effects, and forms absent from a selected XLEN
/// are not silently reconstructed or dropped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionCatalogDirectory {
    pub schema_version: u32,
    pub source: UnifiedDbSource,
    pub catalog_record_count: usize,
    pub distinct_mnemonic_count: usize,
    pub isa_form_count: usize,
    pub missing_encoding_form_count: usize,
    pub malformed_encoding_pattern_count: usize,
    pub silently_omitted: usize,
    pub records: Vec<InstructionCatalogDirectoryRecord>,
}

/// One true normalized instruction row. Identical names are deliberately
/// retained as separate catalog indices; `forms` expands the row by XLEN.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionCatalogDirectoryRecord {
    pub catalog_index: usize,
    pub instruction: Instruction,
    pub forms: Vec<InstructionCatalogDirectoryForm>,
}

/// One exact XLEN-specific form, including explicit missing/malformed status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionCatalogDirectoryForm {
    /// Stable identity within the frozen source revision.
    pub form_id: String,
    pub isa_base: ISABase,
    pub primary_extension: String,
    pub required_extensions: Vec<String>,
    pub primary_extension_version: Option<String>,
    pub encoding_status: InstructionCatalogEncodingStatus,
    pub encoding_bit_width: Option<u16>,
    pub encoding_match_pattern: Option<String>,
    pub encoding_variables: Option<Vec<riscv_instruction_schema::InstructionEncodingVariable>>,
}

/// Exact source encoding availability for one instruction/XLEN form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InstructionCatalogEncodingStatus {
    Available,
    Missing,
    MalformedPattern,
}

impl InstructionCatalogDirectory {
    /// Current schema for the source-complete instruction/form directory.
    pub const CURRENT_SCHEMA_VERSION: u32 = 1;

    /// Verify that every source row and every applicable XLEN form is present
    /// exactly once. Malformed or absent encodings stay visible and are never
    /// treated as aliases or inferred from another form.
    pub fn validate_closure(&self) -> Result<(), String> {
        let source_catalog = checked_in_instruction_catalog();
        let extension_catalog = checked_in_extension_catalog();
        if self.schema_version != Self::CURRENT_SCHEMA_VERSION
            || self.source.repository.is_empty()
            || self.source.branch.is_empty()
            || self.source.commit.is_empty()
        {
            return Err("instruction catalog directory has an unknown schema or incomplete source revision".into());
        }
        if self.source != extension_catalog.source {
            return Err("instruction catalog directory source revision differs from the checked-in extension catalog".into());
        }
        if self.catalog_record_count != self.records.len()
            || self.catalog_record_count != source_catalog.len()
        {
            return Err(format!(
                "instruction catalog directory has {} records, declares {}, checked-in source has {}",
                self.records.len(), self.catalog_record_count, source_catalog.len()
            ));
        }
        if self.silently_omitted != 0 {
            return Err(format!(
                "instruction catalog directory silently omitted {} source rows",
                self.silently_omitted
            ));
        }
        let mut form_count = 0usize;
        let mut missing_count = 0usize;
        let mut malformed_count = 0usize;
        let mut seen_form_ids = BTreeSet::new();
        let mut seen_mnemonics = BTreeSet::new();
        let declared_extensions = extension_catalog
            .extensions
            .iter()
            .map(|extension| extension.name.as_str())
            .collect::<BTreeSet<_>>();
        for (expected_index, record) in self.records.iter().enumerate() {
            if record.catalog_index != expected_index {
                return Err(format!(
                    "catalog directory row ordinal {expected_index} carries catalog index {}",
                    record.catalog_index
                ));
            }
            let Some(source_instruction) = source_catalog.get(expected_index) else {
                return Err(format!("catalog directory row {expected_index} has no checked-in source record"));
            };
            if &record.instruction != source_instruction {
                return Err(format!(
                    "catalog directory row {} ('{}') differs from its checked-in source instruction",
                    record.catalog_index, record.instruction.name
                ));
            }
            seen_mnemonics.insert(record.instruction.name.as_str());
            let expected_bases = record.instruction.isa_bases.iter().copied().collect::<BTreeSet<_>>();
            let actual_bases = record.forms.iter().map(|form| form.isa_base).collect::<BTreeSet<_>>();
            if expected_bases.len() != record.instruction.isa_bases.len()
                || actual_bases != expected_bases
                || record.forms.len() != expected_bases.len()
            {
                return Err(format!(
                    "catalog row {} ('{}') has {} form rows for {} applicable ISA bases",
                    record.catalog_index,
                    record.instruction.name,
                    record.forms.len(),
                    expected_bases.len()
                ));
            }
            for form in &record.forms {
                form_count += 1;
                if !seen_form_ids.insert(form.form_id.as_str()) {
                    return Err(format!("duplicate instruction form id `{}`", form.form_id));
                }
                if form.form_id != format!("{}:{}:{}", self.source.commit, record.catalog_index, form.isa_base) {
                    return Err(format!(
                        "catalog row {} form id `{}` is not bound to the directory source revision and XLEN",
                        record.catalog_index, form.form_id
                    ));
                }
                let expected_primary_extension =
                    record.instruction.primary_extension_for(form.isa_base).to_string();
                let expected_required_extensions = record
                    .instruction
                    .required_extensions_for(form.isa_base)
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                if !declared_extensions.contains(expected_primary_extension.as_str()) {
                    return Err(format!(
                        "catalog row {} form {} names undeclared primary extension `{expected_primary_extension}`",
                        record.catalog_index, form.isa_base
                    ));
                }
                if let Some(undeclared) = expected_required_extensions
                    .iter()
                    .find(|required| !declared_extensions.contains(required.as_str()))
                {
                    return Err(format!(
                        "catalog row {} form {} requires undeclared extension `{undeclared}`",
                        record.catalog_index, form.isa_base
                    ));
                }
                let expected_primary_extension_version = extension_catalog
                    .extensions
                    .iter()
                    .find(|extension| extension.name.as_str() == expected_primary_extension)
                    .and_then(|extension| extension.version.clone());
                if form.primary_extension != expected_primary_extension
                    || form.required_extensions != expected_required_extensions
                    || form.primary_extension_version != expected_primary_extension_version
                {
                    return Err(format!(
                        "catalog row {} form {} has extension/version metadata inconsistent with its exact source form",
                        record.catalog_index, form.isa_base
                    ));
                }
                let expected_encoding = record
                    .instruction
                    .encoding
                    .as_ref()
                    .and_then(|encoding| encoding.form_for(form.isa_base));
                let expected_status = match expected_encoding {
                    None => InstructionCatalogEncodingStatus::Missing,
                    Some(source_form)
                        if !source_form.match_pattern.is_empty()
                            && source_form.match_pattern.len() <= usize::from(u16::MAX)
                            && source_form.match_pattern.len() % 8 == 0
                            && source_form
                                .match_pattern
                                .bytes()
                                .all(|bit| matches!(bit, b'0' | b'1' | b'-')) =>
                    {
                        InstructionCatalogEncodingStatus::Available
                    }
                    Some(_) => InstructionCatalogEncodingStatus::MalformedPattern,
                };
                let expected_pattern = expected_encoding.map(|source_form| source_form.match_pattern.clone());
                let expected_variables = expected_encoding.and_then(|source_form| source_form.variables.clone());
                let expected_width = expected_encoding
                    .filter(|_| expected_status == InstructionCatalogEncodingStatus::Available)
                    .and_then(|source_form| u16::try_from(source_form.match_pattern.len()).ok());
                if form.encoding_status != expected_status
                    || form.encoding_match_pattern != expected_pattern
                    || form.encoding_variables != expected_variables
                    || form.encoding_bit_width != expected_width
                {
                    return Err(format!(
                        "catalog row {} form {} has encoding status/data inconsistent with its exact source form",
                        record.catalog_index, form.isa_base
                    ));
                }
                match expected_status {
                    InstructionCatalogEncodingStatus::Available => {}
                    InstructionCatalogEncodingStatus::Missing => missing_count += 1,
                    InstructionCatalogEncodingStatus::MalformedPattern => {
                        malformed_count += 1
                    }
                }
            }
        }
        if seen_mnemonics.len() != self.distinct_mnemonic_count
            || form_count != self.isa_form_count
            || missing_count != self.missing_encoding_form_count
            || malformed_count != self.malformed_encoding_pattern_count
        {
            return Err(format!(
                "instruction catalog directory aggregate mismatch: mnemonics={}/{}, forms={}/{}, missing={}/{}, malformed={}/{}",
                seen_mnemonics.len(),
                self.distinct_mnemonic_count,
                form_count,
                self.isa_form_count,
                missing_count,
                self.missing_encoding_form_count,
                malformed_count,
                self.malformed_encoding_pattern_count,
            ));
        }
        Ok(())
    }

    /// Serialize the complete source directory for local archiving or
    /// inspection tooling without lossy mnemonic de-duplication.
    pub fn render_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}

/// Export every checked-in instruction record and both applicable XLEN forms.
/// A missing per-XLEN encoding remains a directory row with `MISSING`; no
/// sibling XLEN form or mnemonic alias is used as a fallback.
pub fn build_instruction_catalog_directory() -> Result<InstructionCatalogDirectory, String> {
    let catalog = checked_in_instruction_catalog();
    let extensions = checked_in_extension_catalog();
    let mut missing_encoding_form_count = 0usize;
    let mut malformed_encoding_pattern_count = 0usize;
    let records = catalog
        .iter()
        .enumerate()
        .map(|(catalog_index, instruction)| {
            let forms = instruction
                .isa_bases
                .iter()
                .copied()
                .map(|isa_base| {
                    let encoding_form = instruction
                        .encoding
                        .as_ref()
                        .and_then(|encoding| encoding.form_for(isa_base));
                    let (encoding_status, encoding_match_pattern, encoding_variables, encoding_bit_width) =
                        match encoding_form {
                            None => {
                                missing_encoding_form_count += 1;
                                (InstructionCatalogEncodingStatus::Missing, None, None, None)
                            }
                            Some(form) => {
                                let valid_pattern = !form.match_pattern.is_empty()
                                    && form.match_pattern.len() <= usize::from(u16::MAX)
                                    && form.match_pattern.len() % 8 == 0
                                    && form.match_pattern.bytes().all(|bit| matches!(bit, b'0' | b'1' | b'-'));
                                if valid_pattern {
                                    (
                                        InstructionCatalogEncodingStatus::Available,
                                        Some(form.match_pattern.clone()),
                                        form.variables.clone(),
                                        u16::try_from(form.match_pattern.len()).ok(),
                                    )
                                } else {
                                    malformed_encoding_pattern_count += 1;
                                    (
                                        InstructionCatalogEncodingStatus::MalformedPattern,
                                        Some(form.match_pattern.clone()),
                                        form.variables.clone(),
                                        None,
                                    )
                                }
                            }
                        };
                    let primary_extension = instruction.primary_extension_for(isa_base).to_string();
                    let required_extensions = instruction
                        .required_extensions_for(isa_base)
                        .iter()
                        .map(ToString::to_string)
                        .collect();
                    let primary_extension_version = extensions
                        .extensions
                        .iter()
                        .find(|extension| extension.name.as_str() == primary_extension)
                        .and_then(|extension| extension.version.clone());
                    InstructionCatalogDirectoryForm {
                        form_id: format!("{}:{catalog_index}:{isa_base}", extensions.source.commit),
                        isa_base,
                        primary_extension,
                        required_extensions,
                        primary_extension_version,
                        encoding_status,
                        encoding_bit_width,
                        encoding_match_pattern,
                        encoding_variables,
                    }
                })
                .collect();
            InstructionCatalogDirectoryRecord {
                catalog_index,
                instruction: instruction.clone(),
                forms,
            }
        })
        .collect::<Vec<_>>();
    let directory = InstructionCatalogDirectory {
        schema_version: InstructionCatalogDirectory::CURRENT_SCHEMA_VERSION,
        source: extensions.source.clone(),
        catalog_record_count: records.len(),
        distinct_mnemonic_count: catalog
            .iter()
            .map(|instruction| instruction.name.as_str())
            .collect::<BTreeSet<_>>()
            .len(),
        isa_form_count: records.iter().map(|record| record.forms.len()).sum(),
        missing_encoding_form_count,
        malformed_encoding_pattern_count,
        silently_omitted: catalog.len().saturating_sub(records.len()),
        records,
    };
    directory.validate_closure()?;
    Ok(directory)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExactInstructionCoveragePlanError {
    EmptyExtensionName,
    DuplicateExtension(String),
    UnknownExtension(String),
    ExtensionUnavailable {
        extension: String,
        isa_base: ISABase,
    },
    UnsatisfiedRequirement {
        extension: String,
        alternatives: Vec<String>,
    },
    ConflictingRequirement {
        extension: String,
        forbidden: Vec<String>,
    },
    CatalogPartition {
        catalog_total: usize,
        eligible_total: usize,
        ineligible_total: usize,
    },
}

impl std::fmt::Display for ExactInstructionCoveragePlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyExtensionName => write!(f, "exact extension set contains an empty name"),
            Self::DuplicateExtension(extension) => {
                write!(f, "exact extension set contains duplicate `{extension}`")
            }
            Self::UnknownExtension(extension) => {
                write!(f, "exact extension set contains unknown `{extension}`")
            }
            Self::ExtensionUnavailable {
                extension,
                isa_base,
            } => write!(f, "extension `{extension}` is unavailable for {isa_base}"),
            Self::UnsatisfiedRequirement {
                extension,
                alternatives,
            } => write!(
                f,
                "extension `{extension}` has no satisfied requirement branch in the exact set: {}",
                alternatives.join(" or ")
            ),
            Self::ConflictingRequirement {
                extension,
                forbidden,
            } => write!(
                f,
                "extension `{extension}` conflicts with explicitly selected {}",
                forbidden.join(", ")
            ),
            Self::CatalogPartition {
                catalog_total,
                eligible_total,
                ineligible_total,
            } => write!(
                f,
                "catalog partition mismatch: catalog={catalog_total}, eligible={eligible_total}, ineligible={ineligible_total}"
            ),
        }
    }
}

impl std::error::Error for ExactInstructionCoveragePlanError {}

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
    pub assembly_syntax_kind: String,
    pub assembly_syntax: String,
    pub result_comparison_policy: CatalogResultComparisonPolicy,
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
/// Cross-execution treatment of scalar results for one catalog instruction.
pub enum CatalogResultComparisonPolicy {
    /// No implementation-varying scalar result is exposed by the syntax.
    Ordinary,
    /// The named mutable integer destination must be selected from the
    /// configured record-only register range.
    RecordOnlyRegister {
        operand: String,
        reason: RecordOnlyResultReason,
    },
    /// The instruction encoding fixes the destination outside the configurable
    /// record-only range; the comparison layer must suppress that write.
    RecordOnlyFixedEncoding {
        operand: String,
        reason: RecordOnlyResultReason,
    },
    /// The exact typed operation must write the value derived from the
    /// witnessed pre-state of this register. Only then may the comparison
    /// layer canonicalize the provider-relative result; absent or incorrect
    /// evidence leaves the architectural write observable.
    StackPointerDerived {
        operand: String,
        source_register: String,
    },
    /// CSR result portability depends on the selected CSR and access scenario,
    /// so the typed CSR sequence policy decides whether the destination is
    /// record-only.
    CsrPolicyDependent { operand: Option<String> },
    /// A link value is PC-derived. Mutable link operands are routed to the
    /// record-only range; fixed links stay in their architecturally fixed
    /// private register.
    ControlFlowLink {
        operand: Option<String>,
        fixed_register: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RecordOnlyResultReason {
    ProgramCounterAddress,
    StoreConditionalStatus,
    SelectedVectorLength,
    ShadowStackPointer,
    RelocatedStackPointer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// One ISA-base expansion of a catalog instruction.
pub struct CatalogVariantAuditPlan {
    pub isa_base: ISABase,
    /// Primary extension that owns this instruction on `isa_base` (per-XLEN
    /// instructions such as `ld` are `Zilsd` on RV32 and `I` on RV64).
    pub primary_extension: String,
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
    NormalExitFailed,
}

impl CatalogAuditStatus {
    pub const ALL: [Self; 12] = [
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

/// Observation status for the optional single-hart AMO/CAS catalog capture.
/// The adapter records provider values but does not validate them against
/// generator-side arithmetic; execution correctness is established by
/// differential comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AtomicExecutionResult {
    NotRun,
    Observed,
    UnsatisfiableConfiguration,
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
    CatalogTotalMismatch {
        expected: usize,
        actual: usize,
    },
    ReportedTotalMismatch {
        expected: usize,
        actual: usize,
    },
    CatalogIndexOutOfRange {
        index: usize,
        catalog_total: usize,
    },
    DuplicateCatalogIndex(usize),
    /// Retained for compatibility with reports validated by older versions.
    /// Current validation identifies records by `catalog_index`, since a
    /// catalog may contain distinct forms that share a mnemonic.
    DuplicateInstruction(String),
    SilentlyOmitted(usize),
    StatusTotalMismatch {
        expected: usize,
        actual: usize,
    },
    /// A serialized report summary does not describe its actual records.
    SummaryDoesNotMatchRecords,
    /// A report row, attempt, or provenance field differs from the frozen plan.
    PlanBindingMismatch(String),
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
            Self::CatalogIndexOutOfRange {
                index,
                catalog_total,
            } => write!(
                f,
                "catalog index {index} is outside the expected range 0..{catalog_total}"
            ),
            Self::DuplicateCatalogIndex(index) => {
                write!(
                    f,
                    "catalog row index {index} appears more than once in the audit report"
                )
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
            Self::SummaryDoesNotMatchRecords => {
                write!(f, "catalog audit summary does not match the serialized records")
            }
            Self::PlanBindingMismatch(reason) => {
                write!(f, "catalog audit report is not bound to its frozen plan: {reason}")
            }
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

/// Partition every checked-in catalog row against an exact CPU capability
/// set.  This function validates the supplied set as-is: it never inserts a
/// dependency, expands a bundle, substitutes an extension, or consults an
/// assembler/provider allow-list.
pub fn build_exact_instruction_coverage_plan<I, S>(
    isa_base: ISABase,
    exact_supported_extensions: I,
) -> Result<ExactInstructionCoveragePlan, ExactInstructionCoveragePlanError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let extension_catalog = checked_in_extension_catalog();
    let mut selected = BTreeSet::new();
    let mut selected_lower = BTreeSet::new();

    for supplied in exact_supported_extensions {
        let supplied = supplied.as_ref().trim();
        if supplied.is_empty() {
            return Err(ExactInstructionCoveragePlanError::EmptyExtensionName);
        }
        let Some(metadata) = extension_catalog
            .extensions
            .iter()
            .find(|metadata| metadata.name.as_str().eq_ignore_ascii_case(supplied))
        else {
            return Err(ExactInstructionCoveragePlanError::UnknownExtension(
                supplied.to_string(),
            ));
        };
        let canonical = metadata.name.to_string();
        if !selected_lower.insert(canonical.to_ascii_lowercase()) {
            return Err(ExactInstructionCoveragePlanError::DuplicateExtension(
                canonical,
            ));
        }
        if !metadata.supported_bases.contains(&isa_base) {
            return Err(ExactInstructionCoveragePlanError::ExtensionUnavailable {
                extension: canonical,
                isa_base,
            });
        }
        selected.insert(canonical);
    }

    for extension in &selected {
        let metadata = extension_catalog
            .extensions
            .iter()
            .find(|metadata| metadata.name.as_str() == extension)
            .expect("selected extensions were resolved from this catalog");
        let Some(branches) = metadata.requirements.get(&isa_base) else {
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

        let viable = branches
            .iter()
            .filter(|branch| {
                branch
                    .none_of
                    .iter()
                    .all(|forbidden| !selected.contains(forbidden.as_str()))
            })
            .collect::<Vec<_>>();
        if viable.is_empty() {
            let forbidden = branches
                .iter()
                .flat_map(|branch| branch.none_of.iter())
                .filter(|name| selected.contains(name.as_str()))
                .map(ToString::to_string)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            return Err(ExactInstructionCoveragePlanError::ConflictingRequirement {
                extension: extension.clone(),
                forbidden,
            });
        }

        let alternatives = viable
            .into_iter()
            .map(|branch| {
                let missing = branch
                    .all_of
                    .iter()
                    .filter(|required| !selected.contains(required.as_str()))
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                if missing.is_empty() {
                    "<satisfied positive requirements but blocked by an unknown constraint>"
                        .to_string()
                } else {
                    missing.join(" + ")
                }
            })
            .collect();
        return Err(ExactInstructionCoveragePlanError::UnsatisfiedRequirement {
            extension: extension.clone(),
            alternatives,
        });
    }

    let catalog = checked_in_instruction_catalog();
    let mut eligible_targets = Vec::new();
    let mut ineligible_rows = Vec::new();
    for (catalog_index, instruction) in catalog.iter().enumerate() {
        // Per-XLEN ownership: RV32 ld/sd are Zilsd, RV64 are I. Using the
        // per-base primary makes them ineligible for any RV32 profile without
        // Zilsd, so no downstream toolchain filter is needed.
        let primary_extension = instruction.primary_extension_for(isa_base).to_string();
        let reason = if !instruction.isa_bases.contains(&isa_base) {
            Some(ExactInstructionCoverageExclusion::IsaUnavailable)
        } else if !selected.contains(&primary_extension) {
            Some(
                ExactInstructionCoverageExclusion::PrimaryExtensionNotEnabled {
                    extension: primary_extension.clone(),
                },
            )
        } else {
            let missing = instruction
                .required_extensions_for(isa_base)
                .iter()
                .filter(|required| !selected.contains(required.as_str()))
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            (!missing.is_empty()).then_some(
                ExactInstructionCoverageExclusion::MissingRequiredExtensions {
                    extensions: missing,
                },
            )
        };

        if let Some(reason) = reason {
            ineligible_rows.push(ExactInstructionCoverageExcludedRow {
                catalog_index,
                instruction_name: instruction.name.clone(),
                primary_extension,
                reason,
            });
        } else {
            eligible_targets.push(ExactInstructionCoverageTarget {
                catalog_index,
                instruction_name: instruction.name.clone(),
                primary_extension,
                required_extensions: instruction
                    .required_extensions_for(isa_base)
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
            });
        }
    }

    let eligible_total = eligible_targets.len();
    let ineligible_total = ineligible_rows.len();
    if eligible_total.saturating_add(ineligible_total) != catalog.len() {
        return Err(ExactInstructionCoveragePlanError::CatalogPartition {
            catalog_total: catalog.len(),
            eligible_total,
            ineligible_total,
        });
    }

    Ok(ExactInstructionCoveragePlan {
        schema_version: EXACT_INSTRUCTION_COVERAGE_SCHEMA_VERSION,
        source: extension_catalog.source.clone(),
        isa_base,
        exact_supported_extension_set: selected.into_iter().collect(),
        catalog_total: catalog.len(),
        eligible_total,
        ineligible_total,
        silently_omitted: catalog
            .len()
            .saturating_sub(eligible_total.saturating_add(ineligible_total)),
        eligible_targets,
        ineligible_rows,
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
    let (assembly_syntax_kind, assembly_syntax) = match &instruction.assembly_syntax {
        AssemblySyntax::Format(pattern) => ("FORMAT".to_string(), pattern.clone()),
        AssemblySyntax::RustCode(code) => ("RUST_CODE".to_string(), code.clone()),
    };
    let result_comparison_policy = classify_result_comparison_policy(instruction);
    let variants = instruction
        .isa_bases
        .iter()
        .copied()
        .map(|isa_base| {
            Ok(CatalogVariantAuditPlan {
                isa_base,
                primary_extension: instruction.primary_extension_for(isa_base).to_string(),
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
        assembly_syntax_kind,
        assembly_syntax,
        result_comparison_policy,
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

fn classify_result_comparison_policy(instruction: &Instruction) -> CatalogResultComparisonPolicy {
    if let Some(operand) = instruction.record_only_result_operand_name() {
        let reason = match instruction.name.as_str() {
            "auipc" => RecordOnlyResultReason::ProgramCounterAddress,
            "ssrdp" => RecordOnlyResultReason::ShadowStackPointer,
            "vsetivli" | "vsetvl" | "vsetvli" => RecordOnlyResultReason::SelectedVectorLength,
            _ => {
                debug_assert_eq!(
                    instruction
                        .semantics
                        .concurrency
                        .as_ref()
                        .map(|semantics| semantics.class),
                    Some(MemoryConcurrencyClass::StoreConditional)
                );
                RecordOnlyResultReason::StoreConditionalStatus
            }
        };
        return CatalogResultComparisonPolicy::RecordOnlyRegister {
            operand: operand.to_string(),
            reason,
        };
    }

    if matches!(instruction.name.as_str(), "c.addi4spn" | "c.addi16sp") {
        return CatalogResultComparisonPolicy::StackPointerDerived {
            operand: if instruction.name == "c.addi4spn" {
                "xd"
            } else {
                "x2"
            }
            .to_string(),
            source_register: "x2".to_string(),
        };
    }

    let integer_destination = instruction.operands.iter().find_map(|operand| {
        (operand.usage(instruction) == OperandUsage::Destination
            && matches!(
                operand.kind,
                OperandKind::Register(riscv_instruction_schema::RegisterSpec {
                    bank: RegisterBank::Integer
                })
            ))
        .then_some(operand.name.clone())
    });

    if instruction.semantics.csr.is_some() {
        return CatalogResultComparisonPolicy::CsrPolicyDependent {
            operand: integer_destination,
        };
    }

    if instruction.control_flow_link_operand_name().is_some()
        || instruction
            .control_flow_link_fixed_register()
            .is_some_and(|register| register != "x0")
    {
        return CatalogResultComparisonPolicy::ControlFlowLink {
            operand: instruction
                .control_flow_link_operand_name()
                .map(str::to_string),
            fixed_register: instruction
                .control_flow_link_fixed_register()
                .map(str::to_string),
        };
    }

    CatalogResultComparisonPolicy::Ordinary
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
    let primary = instruction.primary_extension_for(isa_base).to_string();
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

pub(crate) fn classify_control_flow(instruction: &Instruction) -> ControlFlowClassification {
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
        if self.records.len() != expected_catalog_total {
            return Err(CatalogAuditInvariantError::ReportedTotalMismatch {
                expected: expected_catalog_total,
                actual: self.records.len(),
            });
        }
        let mut catalog_indices = HashSet::with_capacity(self.records.len());
        for record in &self.records {
            let index = record.plan.catalog_index;
            if index >= expected_catalog_total {
                return Err(CatalogAuditInvariantError::CatalogIndexOutOfRange {
                    index,
                    catalog_total: expected_catalog_total,
                });
            }
            if !catalog_indices.insert(index) {
                return Err(CatalogAuditInvariantError::DuplicateCatalogIndex(index));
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
        if self.summary != summarize(expected_catalog_total, &self.records) {
            return Err(CatalogAuditInvariantError::SummaryDoesNotMatchRecords);
        }
        Ok(())
    }

    /// Validate that an archived execution report still describes the exact
    /// frozen source plan that produced it. Denominator-only validation cannot
    /// detect a report row whose mnemonic/operands were edited while retaining
    /// a valid catalog index, nor a self-consistent but fabricated summary.
    /// Rebuilding the canonical plan binds every report row to the checked-in
    /// Unified DB revision and checks every attempt against that row's exact
    /// XLEN and extension request.
    pub fn validate_against_plan(
        &self,
        plan: &CatalogAuditPlan,
    ) -> Result<(), CatalogAuditInvariantError> {
        let canonical = build_catalog_audit_plan(plan.seed).map_err(|error| {
            CatalogAuditInvariantError::PlanBindingMismatch(format!(
                "could not rebuild canonical catalog plan: {error}"
            ))
        })?;
        if plan.schema_version != CATALOG_AUDIT_SCHEMA_VERSION
            || plan != &canonical
        {
            return Err(CatalogAuditInvariantError::PlanBindingMismatch(
                "input plan differs from the current checked-in catalog plan".into(),
            ));
        }
        if self.schema_version != CATALOG_AUDIT_SCHEMA_VERSION
            || self.source != plan.source
            || self.seed != plan.seed
        {
            return Err(CatalogAuditInvariantError::PlanBindingMismatch(
                "report schema, source revision, or root seed differs from the frozen plan".into(),
            ));
        }
        self.validate_invariants(plan.catalog_total)?;

        for record in &self.records {
            let Some(expected_plan) = plan.instructions.get(record.plan.catalog_index) else {
                return Err(CatalogAuditInvariantError::PlanBindingMismatch(format!(
                    "catalog index {} is absent from the frozen plan",
                    record.plan.catalog_index
                )));
            };
            if &record.plan != expected_plan {
                return Err(CatalogAuditInvariantError::PlanBindingMismatch(format!(
                    "catalog row {} differs from the frozen instruction plan",
                    record.plan.catalog_index
                )));
            }
            if record.failure_category != record.final_status {
                return Err(CatalogAuditInvariantError::PlanBindingMismatch(format!(
                    "catalog row {} reports different final and failure categories",
                    record.plan.catalog_index
                )));
            }
            if record.final_status != aggregate_catalog_attempt_status(&record.attempts) {
                return Err(CatalogAuditInvariantError::PlanBindingMismatch(format!(
                    "catalog row {} final status does not match its attempt statuses",
                    record.plan.catalog_index
                )));
            }
            let expected_generated_success = !record.attempts.is_empty()
                && record.attempts.iter().all(|attempt| {
                    !attempt.generated_instruction_sequence.is_empty()
                        && !matches!(
                            attempt.final_status,
                            CatalogAuditStatus::MissingStrategy
                                | CatalogAuditStatus::GenerationFailed
                                | CatalogAuditStatus::DependencyRejected
                        )
                });
            if record.generated_success != expected_generated_success {
                return Err(CatalogAuditInvariantError::PlanBindingMismatch(format!(
                    "catalog row {} has a generated-success flag inconsistent with its attempts",
                    record.plan.catalog_index
                )));
            }
            for attempt in &record.attempts {
                let Some(variant) = expected_plan
                    .variants
                    .iter()
                    .find(|variant| variant.isa_base == attempt.isa_base)
                else {
                    return Err(CatalogAuditInvariantError::PlanBindingMismatch(format!(
                        "catalog row {} has an attempt for unavailable {}",
                        record.plan.catalog_index, attempt.isa_base
                    )));
                };
                if attempt.exact_requested_extension_set != variant.exact_requested_extension_set {
                    return Err(CatalogAuditInvariantError::PlanBindingMismatch(format!(
                        "catalog row {} {} attempt changed its exact extension set",
                        record.plan.catalog_index, attempt.isa_base
                    )));
                }
            }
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
        normal_exit_failed: count(CatalogAuditStatus::NormalExitFailed),
        normal_exit: count(CatalogAuditStatus::Pass),
        mutually_exclusive_status_total: status_total,
    }
}

fn aggregate_catalog_attempt_status(attempts: &[CatalogAuditAttempt]) -> CatalogAuditStatus {
    if attempts
        .iter()
        .all(|attempt| attempt.final_status == CatalogAuditStatus::Pass)
    {
        return CatalogAuditStatus::Pass;
    }
    for status in [
        CatalogAuditStatus::DependencyRejected,
        CatalogAuditStatus::MissingStrategy,
        CatalogAuditStatus::GenerationFailed,
        CatalogAuditStatus::AssemblerUnsupported,
        CatalogAuditStatus::SpikeUnsupported,
        CatalogAuditStatus::TimeoutOrHang,
        CatalogAuditStatus::TraceMappingFailed,
        CatalogAuditStatus::UnexpectedException,
        CatalogAuditStatus::ExpectedExceptionNotRaised,
        CatalogAuditStatus::MarkerNotReached,
        CatalogAuditStatus::NormalExitFailed,
    ] {
        if attempts
            .iter()
            .any(|attempt| attempt.final_status == status)
        {
            return status;
        }
    }
    CatalogAuditStatus::NormalExitFailed
}

