//! Request-scoped inventory and fail-closed admission policy for every real
//! instruction record and XLEN-specific form in the embedded catalog.
//!
//! Every checked-in catalog row remains visible, including unsupported,
//! aliased, overlapping, incomplete, and unmodelled forms. A `DIRECT` result
//! is a request-scoped admission category only after exact encoding fields and
//! typed effects are complete; all emitted instances still require the local
//! slot/effect verifier.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use riscv_instruction_schema::{
    AssemblySyntax, ISABase, Instruction, InstructionResultContractEvidence,
    InstructionResultDataflowStatus, InstructionResultUniquenessClass, InstructionSemantics,
    MemoryAddressInfo, MemoryConcurrencyClass, OperandKind, OperandUsage, RegisterBank,
};
use riscv_instruction_types::{checked_in_standard_csr_catalog, XLen};
use serde::{Deserialize, Serialize};

use crate::{catalog_audit, fragments::FragmentProgramRequest};

/// Request-scoped admission category for one exact checked-in catalog form.
/// Categories other than `ProfileUnsupported` describe the additional proof
/// needed before a form may enter a randomized slot; they are not blanket
/// approval for every instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InstructionPolicyStatus {
    /// Metadata suggests use in a normal dataflow slot after ordinary operand
    /// and effect validation.
    Direct,
    /// A deterministic input domain or relation must be established first.
    DomainRestricted,
    /// A local setup/protocol capsule and restoration are needed.
    CapsuleRequired,
    /// A platform or architectural environment fact must be controlled.
    EnvControlled,
    /// The unconstrained form can produce optional or non-comparable events.
    EventConflict,
    /// Current metadata is insufficient to classify the instruction safely.
    Unmodelled,
    /// The instruction is outside the active request's XLEN/extension set.
    ProfileUnsupported,
}

/// Provenance for a per-instruction release/version field in the pinned
/// instruction source. This is separate from the owning extension version:
/// the current normalized instruction schema has no per-instruction version
/// member, so generated rows state that absence explicitly instead of making
/// a null value carry both "not declared" and "unknown" meanings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InstructionPolicyVersionProvenance {
    /// A legacy or otherwise incomplete inventory did not record provenance.
    Unknown,
    /// The source instruction row explicitly supplied the version.
    SourceDeclared,
    /// The pinned source schema has no per-instruction release/version field.
    NotDeclaredBySourceSchema,
}

impl Default for InstructionPolicyVersionProvenance {
    fn default() -> Self {
        Self::Unknown
    }
}

/// Metadata-derived instruction family used to keep catalog coverage visible
/// even when a family has no randomized slot in the current generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InstructionPolicyFamily {
    GprArithmetic,
    ScalarMemory,
    /// Cache-block instructions operate on a profile-sized block, not the
    /// scalar width implied by their address operand.
    CacheManagement,
    Atomic,
    BranchJump,
    FloatingPoint,
    Vector,
    Csr,
    SystemOrMultiRegister,
    Other,
}

/// Count of supported catalog records assigned to one admission category for
/// the active request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyStatusCount {
    pub status: InstructionPolicyStatus,
    pub supported_instruction_count: usize,
}

/// Complete per-family status partition for the active request. Unsupported
/// catalog records remain counted under `PROFILE_UNSUPPORTED`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyFamilyStatusCount {
    pub family: InstructionPolicyFamily,
    pub status: InstructionPolicyStatus,
    pub instruction_count: usize,
}

/// Current address-level observation boundary for a direct CSR target.
///
/// FP and vector status targets are recorded as observable only under their
/// respective complete-state gates. Their alias groups describe the exact
/// fields modeled by the abstract transfer; arbitrary CSR addresses and fields
/// remain outside the effect model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InstructionPolicyCsrTargetStatus {
    /// The named CSR value is included when the existing complete FP-state
    /// observation gate is active. Only fields listed by a CSR alias group
    /// have modeled bit-level effects.
    ObservableUnderCompleteFpStateGate,
    /// The address is observable under the complete FP-state gate, but its
    /// write effects are admitted only when the resulting FRM field is known
    /// to use one of the defined rounding modes 0..=4. Reserved encodings may
    /// be WARL-coerced differently across implementations.
    DomainRestrictedUnderCompleteFpStateGate,
    /// The named vector CSR is included when the complete vector-state
    /// observation gate is active. Writable status aliases and the read-only
    /// `vl`/`vtype`/`vlenb` views have separate exact access rules.
    ObservableUnderCompleteVectorStateGate,
    /// The exact address is present in the pinned standard CSR catalog, but
    /// this crate has no complete field, alias, or access-effect model for
    /// it. Catalog presence is descriptive only and must not admit accesses.
    CataloguedButEffectsUnmodelled,
    /// No address/field-specific observation or effect contract is registered.
    Unmodelled,
}

/// Address-level CSR observation entry. `address == None` and `name == None`
/// denotes every other or unregistered address; it is an explicit fail-closed
/// remainder, not an architectural CSR definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyCsrTargetPolicy {
    #[serde(default)]
    pub address: Option<u16>,
    #[serde(default)]
    pub name: Option<String>,
    /// Catalog-declared ordinary write permission. This is metadata only;
    /// WARL/WLRL, privilege, side effects, and access suppression still need
    /// their own effect contract before a target can be admitted.
    #[serde(default)]
    pub catalog_writable: Option<bool>,
    /// Catalog-declared privilege mode, when the address is in the pinned
    /// standard CSR catalog. Platform-specific addresses remain `None`.
    #[serde(default)]
    pub catalog_privilege_mode: Option<String>,
    /// Source-declared width expression. Expressions such as `MXLEN` remain
    /// verbatim and are not interpreted as a field-level semantic model.
    #[serde(default)]
    pub catalog_length: Option<String>,
    /// Extensions that define this address in the pinned standard CSR
    /// catalog. This is distinct from the active request's extension support.
    #[serde(default)]
    pub defined_by_extensions: Vec<String>,
    pub status: InstructionPolicyCsrTargetStatus,
    pub reason: String,
}

/// One architecturally defined field within a wider CSR alias group. Bit
/// positions are relative to the group container CSR, and the field's own CSR
/// number names the same storage through a narrower view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyCsrAliasField {
    pub name: String,
    pub address: u16,
    pub lsb: u8,
    pub width: u8,
}

/// Explicit CSR storage aliasing understood by the current effect model.
/// Missing groups in older inventory JSON mean that alias semantics were not
/// recorded, not that the listed CSR addresses are independent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyCsrAliasGroup {
    pub name: String,
    pub container_name: String,
    pub container_address: u16,
    pub container_width: u8,
    pub fields: Vec<InstructionPolicyCsrAliasField>,
}

/// FP CSR target forms whose field effects are modeled by the fragment
/// abstract state. Other targets deliberately remain unmodelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModeledFpCsrTarget {
    Fflags,
    Frm,
    Fcsr,
}

pub(crate) fn modeled_fp_csr_target(token: &str) -> Option<ModeledFpCsrTarget> {
    let token = token.trim().trim_end_matches(',');
    let address = match token.to_ascii_lowercase().as_str() {
        "fflags" => 0x001,
        "frm" => 0x002,
        "fcsr" => 0x003,
        numeric => {
            let value = numeric
                .strip_prefix("0x")
                .map(|hex| u16::from_str_radix(hex, 16).ok())
                .unwrap_or_else(|| numeric.parse::<u16>().ok());
            value?
        }
    };
    match address {
        0x001 => Some(ModeledFpCsrTarget::Fflags),
        0x002 => Some(ModeledFpCsrTarget::Frm),
        0x003 => Some(ModeledFpCsrTarget::Fcsr),
        _ => None,
    }
}

/// Request-independent count of exact/remainder CSR target policy entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyCsrTargetStatusCount {
    pub status: InstructionPolicyCsrTargetStatus,
    pub target_count: usize,
}

/// Per-instruction direct CSR access binding. Catalog instruction forms carry
/// a generic CSR address operand; the selected concrete address is supplied at
/// generation time and must be checked against `csr_target_policies`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyCsrAccessPolicy {
    pub address_operand: String,
    pub reads: bool,
    pub writes: bool,
    pub status: InstructionPolicyCsrAccessStatus,
    pub reason: String,
}

/// Whether the instruction row exposes a typed dynamic CSR address binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InstructionPolicyCsrAccessStatus {
    /// Resolve the concrete address operand first, then apply the address-level
    /// target policy. This does not assert that any particular address is safe.
    RequiresConcreteTargetPolicy,
    /// A CSR-shaped row lacks enough typed metadata to resolve its target.
    Unmodelled,
}

/// Explicitly states the granularity of the request-scoped catalog report.
///
/// `catalog_record_count` counts normalized Unified DB records, while
/// `distinct_mnemonic_count` collapses records by mnemonic. The two form
/// form-signature counters count distinct signatures made from the mnemonic,
/// per-XLEN extensions/syntax/encoding fields, complete operands, pseudonyms,
/// fixed operands, and typed architectural effects. The alias counters
/// collapse only rows with identical fixed encoding constraints and
/// equivalent typed operands/effects; mere encoding overlap is not enough.
/// Rows without source encoding data remain explicitly unknown and are not
/// collapsed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyCoverageGranularity {
    pub catalog_record_count: usize,
    pub distinct_mnemonic_count: usize,
    pub distinct_catalog_form_signature_count: usize,
    /// Distinct instruction identities after collapsing only rows with the
    /// same exact encoding and equivalent catalog operands/effects. Encoding
    /// overlap by itself is not treated as an alias.
    /// `None` in schema-v3 inventories, which only recorded encoding aliases
    /// and therefore cannot establish semantic alias identity.
    #[serde(default)]
    pub alias_deduplicated_instruction_count: Option<usize>,
    pub supported_catalog_record_count: usize,
    pub supported_distinct_mnemonic_count: usize,
    pub supported_distinct_catalog_form_signature_count: usize,
    /// `None` in schema-v3 inventories for the same reason as the total count.
    #[serde(default)]
    pub supported_alias_deduplicated_instruction_count: Option<usize>,
    /// True only when every instruction record that applies to the requested
    /// XLEN has a parseable exact encoding identity. See
    /// `encoding_identity_status_counts` for per-row omission reasons.
    pub exact_encoding_identity_available: bool,
    /// Explicit request-scoped reason partition for exact encoding identity.
    /// Counts include every catalog form; the supported sub-counts use the
    /// active XLEN and extension request. Missing metadata is never inferred
    /// from a mnemonic or from another form with the same spelling.
    #[serde(default)]
    pub encoding_identity_status_counts: Vec<InstructionPolicyEncodingIdentityCount>,
}

/// Why one catalog record does or does not have an exact encoding identity
/// for the active XLEN. This describes source metadata completeness only; it
/// does not gate instruction generation or imply that a supported form is
/// executable on a particular external toolchain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InstructionPolicyEncodingIdentityStatus {
    /// This serialized row predates explicit encoding identity reporting.
    Unknown,
    /// The form applies to this XLEN and its exact match pattern is parseable.
    Available,
    /// The instruction record does not apply to the active XLEN.
    NotApplicableToXlen,
    /// The record applies to this XLEN, but the catalog has no encoding form.
    FormMissing,
    /// A form exists, but its match pattern is empty or contains unsupported
    /// characters, so a fixed-bit mask cannot be derived.
    PatternMalformed,
}

/// Completeness of the source encoding-variable map for one XLEN-specific
/// form. A fixed encoding with no variable bits is complete without a
/// variable list. Explicit aliases are kept separate because they require
/// operand equality constraints in any raw-field reconstruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InstructionPolicyEncodingFieldMapStatus {
    /// This form does not apply to the active XLEN.
    NotApplicableToXlen,
    /// Every variable bit is described exactly once by non-aliased variables.
    Complete,
    /// All variable bits are covered and overlaps are explicitly catalogued
    /// aliases with identical bit locations.
    CompleteWithAliases,
    /// This form has no source match pattern.
    FormMissing,
    /// The source match pattern is empty or contains invalid symbols.
    PatternMalformed,
    /// Variable bits exist but no variable list is declared.
    VariableMapMissing,
    /// A source location is malformed or extends beyond its instruction word.
    VariableLocationMalformed,
    /// Two source variables claim the same name.
    DuplicateVariableName,
    /// An alias target is absent or does not identify the same bit locations.
    AliasTargetInvalid,
    /// Two variables overlap without a matching explicit alias declaration.
    UnaliasedVariableOverlap,
    /// A variable location covers fixed bits in the catalog pattern.
    VariableCoversFixedBit,
    /// The union of variable locations differs from the pattern's `-` bits.
    VariableCoverageMismatch,
}

impl Default for InstructionPolicyEncodingFieldMapStatus {
    fn default() -> Self {
        Self::PatternMalformed
    }
}

/// Aggregate count for one exact encoding-variable-map status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyEncodingFieldMapCount {
    pub status: InstructionPolicyEncodingFieldMapStatus,
    pub catalog_record_count: usize,
    pub supported_catalog_record_count: usize,
}

/// Aggregate admission category count over the complete catalog denominator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyCatalogAdmissionCount {
    pub status: InstructionPolicyStatus,
    pub catalog_record_count: usize,
    pub supported_catalog_record_count: usize,
}

impl Default for InstructionPolicyEncodingIdentityStatus {
    fn default() -> Self {
        Self::Unknown
    }
}

/// Aggregate catalog and request-supported counts for one encoding identity
/// status. These counts expose metadata omissions without filtering records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyEncodingIdentityCount {
    pub status: InstructionPolicyEncodingIdentityStatus,
    pub catalog_record_count: usize,
    pub supported_catalog_record_count: usize,
}

/// Operand facts copied into the inventory so downstream tools can inspect
/// the actual per-XLEN catalog form without reparsing assembly text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyOperand {
    pub name: String,
    pub kind: String,
    pub usage: String,
    pub encoded_width: Option<u8>,
    /// `true` only when this operand is represented as syntax-only in the
    /// normalized catalog. The source syntax is retained on the parent row
    /// because the schema has no separate fixed-literal operand structure.
    pub syntax_only: bool,
    pub constraints: Option<InstructionPolicyOperandConstraints>,
}

/// Concrete value restrictions preserved from the per-XLEN operand metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyOperandConstraints {
    pub multiple_of: Option<u64>,
    pub min_max: Option<(i64, i64)>,
    pub forbidden_values: Vec<i64>,
    pub odd_only: bool,
}

/// Source variable in an exact Unified DB encoding form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyEncodingVariable {
    pub name: String,
    pub location: String,
    pub alias: Option<String>,
}

/// A pseudoinstruction mapping explicitly declared by Unified DB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyPseudoinstruction {
    pub condition: String,
    pub target_assembly: String,
}

/// Fixed register effects explicitly represented by normalized catalog
/// semantics. Literal syntax fields remain visible in `assembly_syntax`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyFixedOperand {
    pub role: String,
    pub register: String,
}

/// One row for one normalized Unified DB instruction record. Mnemonics are not
/// synthesized from extension families; distinct catalog rows remain distinct.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyInventoryRow {
    pub catalog_index: usize,
    /// Canonical, serialization-stable identity of the complete source form.
    /// The catalog index remains the unique source-row key; this signature
    /// distinguishes same-name rows with different operands/effects/forms.
    #[serde(default)]
    pub catalog_form_signature: String,
    pub mnemonic: String,
    pub isa_bases: Vec<ISABase>,
    pub primary_extension: String,
    pub required_extensions: Vec<String>,
    /// Catalog-provided assembly form. This preserves operand ordering and
    /// fixed syntax fields without attempting to encode the instruction again.
    pub assembly_syntax_kind: String,
    pub assembly_syntax: String,
    /// Width of the catalog encoding form, using the same compressed-form
    /// metadata convention as the library's assembler audit.
    pub encoding_bytes: Option<u8>,
    /// Per-instruction release/version when explicitly declared by the source.
    /// `None` alone is not enough to establish why it is absent; consult
    /// `instruction_version_provenance`.
    #[serde(default)]
    pub instruction_version: Option<String>,
    /// States whether the source declared the instruction version or the
    /// current source schema has no such field. Older serialized rows default
    /// to `Unknown` and cannot be treated as having proven absence.
    #[serde(default)]
    pub instruction_version_provenance: InstructionPolicyVersionProvenance,
    /// Exact version recorded for the selected primary extension, if present
    /// in the checked-in extension catalog. This is not an instruction version.
    #[serde(default)]
    pub primary_extension_version: Option<String>,
    /// Exact upstream `encoding.match` pattern selected for this XLEN.
    /// `0`, `1`, and `-` preserve source bit positions without re-encoding.
    #[serde(default)]
    pub encoding_match_pattern: Option<String>,
    /// Fixed-bit mask derived mechanically from `encoding_match_pattern`:
    /// `1` means fixed and `0` means variable. `None` means unavailable or
    /// malformed source metadata, never an inferred encoding.
    #[serde(default)]
    pub encoding_mask_pattern: Option<String>,
    #[serde(default)]
    pub encoding_bit_width: Option<u16>,
    /// Explicit status for this row's exact encoding metadata under the
    /// active XLEN. `encoding_match_pattern` and `encoding_mask_pattern`
    /// remain the source-derived payload; this field explains why they may be
    /// unavailable.
    #[serde(default)]
    pub encoding_identity_status: InstructionPolicyEncodingIdentityStatus,
    /// Independent completeness status for the source variable locations.
    /// A parseable match pattern alone does not prove that its variable fields
    /// have all been named or that operand fields do not overlap silently.
    #[serde(default)]
    pub encoding_field_map_status: InstructionPolicyEncodingFieldMapStatus,
    #[serde(default)]
    pub encoding_field_map_reason: String,
    /// Other catalog record indices with exactly the same fixed match/mask
    /// and equivalent normalized operand/effect metadata. `None` means
    /// identity was unavailable; an empty vector means checked and no exact
    /// semantic alias was found. Encoding overlap alone is not sufficient.
    /// This field has a distinct schema-v4 name because schema v3 used
    /// `encoding_alias_catalog_indices` for encoding equality alone, which is
    /// not enough to establish a semantic alias.
    #[serde(default)]
    pub semantic_alias_catalog_indices: Option<Vec<usize>>,
    /// Other catalog record indices whose fixed-bit constraints are
    /// compatible and therefore may overlap. Includes exact semantic aliases
    /// and overlaps with different operands or architectural effects.
    /// `None` means identity was unavailable; an empty vector means checked
    /// and no overlap was found.
    #[serde(default)]
    pub encoding_overlap_catalog_indices: Option<Vec<usize>>,
    /// Per-form variable metadata from Unified DB, including explicit bit
    /// variable aliases only where the source declares them.
    #[serde(default)]
    pub encoding_variables: Option<Vec<InstructionPolicyEncodingVariable>>,
    /// Source-declared assembler pseudoinstructions, copied verbatim.
    #[serde(default)]
    pub pseudoinstructions: Vec<InstructionPolicyPseudoinstruction>,
    pub family: InstructionPolicyFamily,
    pub supported_by_request: bool,
    pub policy_status: InstructionPolicyStatus,
    /// Human-readable fail-closed reason for this admission category.
    pub policy_reason: String,
    /// Address-binding policy for direct CSR instruction forms. Older reports
    /// omit this field and deserialize it as unknown (`None`).
    #[serde(default)]
    pub csr_access_policy: Option<InstructionPolicyCsrAccessPolicy>,
    /// Complete normalized architectural effect metadata, including implicit
    /// register dependencies, CSR/control behavior, result contracts, and
    /// typed concurrency semantics. Keeping the source object makes absent
    /// effects distinguishable from effects inferred by this policy layer.
    /// `None` means the source inventory predates typed architectural effects
    /// (schema v3). `Some(empty)` means schema v4 recorded an explicitly empty
    /// effect object. When this is `None`, `memory_access` must also be treated
    /// as unknown rather than as proof that the instruction is non-memory.
    #[serde(default)]
    pub semantics: Option<InstructionSemantics>,
    /// Typed address/effect contract for memory forms, including when the
    /// assembly syntax alone would not expose the complete access footprint.
    /// This value is authoritative only when `semantics` is `Some`.
    #[serde(default)]
    pub memory_access: Option<MemoryAddressInfo>,
    pub operands: Vec<InstructionPolicyOperand>,
    pub fixed_operands: Vec<InstructionPolicyFixedOperand>,
}

impl InstructionPolicyInventoryRow {
    /// True only for a request-supported form classified for direct use in an
    /// ordinary random slot. The caller must still verify each generated
    /// instruction's actual operands and effects.
    pub fn admits_plain_dataflow_slot(&self) -> bool {
        self.supported_by_request && self.policy_status == InstructionPolicyStatus::Direct
    }

    /// Whether the form is explicitly denied by default because its result or
    /// effects are unmodelled, event-conflicting, or outside the active profile.
    pub fn rejects_unconstrained_use(&self) -> bool {
        matches!(
            self.policy_status,
            InstructionPolicyStatus::EventConflict
                | InstructionPolicyStatus::Unmodelled
                | InstructionPolicyStatus::ProfileUnsupported
        )
    }
}

/// Complete inventory for the checked-in instruction catalog under one active
/// multi-hart request. It includes unsupported rows rather than filtering them
/// out, so denominator and profile gaps remain visible.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPolicyInventory {
    pub schema_version: u32,
    pub catalog_repository: String,
    pub catalog_branch: String,
    pub catalog_commit: String,
    pub xlen: XLen,
    pub enabled_extensions: Vec<String>,
    /// Debug-stable name of the selected execution profile used by the
    /// request-scoped capsule/domain classifications.
    #[serde(default)]
    pub execution_profile: String,
    /// Describes the source and derivation of exact encoding/alias metadata.
    pub encoding_metadata_scope: String,
    pub catalog_total: usize,
    pub supported_total: usize,
    pub unsupported_total: usize,
    /// Explicitly zero for a closed inventory; retained in serialized reports
    /// so consumers do not infer completeness from vector length alone.
    #[serde(default)]
    pub silently_omitted: usize,
    /// Record-, mnemonic-, and metadata-form counts for this exact request.
    /// Capability selection remains derived only from XLEN and the caller's
    /// enabled extension set.
    pub coverage_granularity: InstructionPolicyCoverageGranularity,
    pub supported_policy_status_counts: Vec<InstructionPolicyStatusCount>,
    /// Full catalog partition by admission category, including unsupported
    /// forms and their `PROFILE_UNSUPPORTED` status.
    #[serde(default)]
    pub catalog_admission_status_counts: Vec<InstructionPolicyCatalogAdmissionCount>,
    #[serde(default)]
    pub encoding_field_map_status_counts: Vec<InstructionPolicyEncodingFieldMapCount>,
    pub family_status_counts: Vec<InstructionPolicyFamilyStatusCount>,
    /// Address-level observation table built from the pinned standard CSR
    /// catalog. Every known address is listed with catalog metadata; only the
    /// narrow FP alias subset has modeled field effects. The unmodelled
    /// remainder covers all other and platform-specific addresses.
    #[serde(default)]
    pub csr_target_policies: Vec<InstructionPolicyCsrTargetPolicy>,
    #[serde(default)]
    pub csr_target_policy_status_counts: Vec<InstructionPolicyCsrTargetStatusCount>,
    /// Explicit shared-storage fields for the modeled FP CSR subset. Older
    /// inventories omit this field and therefore carry no usable alias proof.
    #[serde(default)]
    pub csr_alias_groups: Vec<InstructionPolicyCsrAliasGroup>,
    pub rows: Vec<InstructionPolicyInventoryRow>,
}

/// The row-level policy input needed by the fragment generation catalog.
/// Unlike [`InstructionPolicyInventory`], this view deliberately does not
/// compute pairwise encoding relations: both relation vectors on each row
/// remain `None` (unknown), and the scope is exposed to downstream reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InstructionPolicyGenerationRows {
    pub catalog_repository: String,
    pub catalog_branch: String,
    pub catalog_commit: String,
    pub relation_metadata_scope: &'static str,
    pub rows: Vec<InstructionPolicyInventoryRow>,
}

impl InstructionPolicyGenerationRows {
    /// Build request-supported instruction metadata without the inventory's
    /// quadratic alias/overlap analysis. Row construction is shared with the
    /// complete public inventory, so support decisions and source metadata
    /// retain the same derivation.
    pub(crate) fn for_request(request: &FragmentProgramRequest) -> Result<Self, String> {
        request.validate()?;
        let (_, catalog_repository, catalog_branch, catalog_commit, rows) =
            request_inventory_rows(request);
        Ok(Self {
            catalog_repository,
            catalog_branch,
            catalog_commit,
            relation_metadata_scope: "Pairwise semantic-alias and encoding-overlap relations are intentionally not computed for the fragment generation catalog; metadata.semantic_alias_catalog_indices and metadata.encoding_overlap_catalog_indices remain null (unknown).",
            rows,
        })
    }
}

fn status_count_tuples<K: Copy + Ord>(
    counts: BTreeMap<K, (usize, usize)>,
) -> Vec<(K, usize, usize)> {
    counts
        .into_iter()
        .map(|(status, (catalog_count, supported_count))| {
            (status, catalog_count, supported_count)
        })
        .collect()
}

impl InstructionPolicyInventory {
    /// Current inventory schema. Schema v4 added semantic alias counts and
    /// typed architectural effects; v5 adds exact-encoding identity status;
    /// v6 records the narrow CSR observation boundary; v7 adds the explicit
    /// fflags/frm/fcsr alias-field contract consumed by the abstract effects;
    /// v8 expands CSR policy rows to all addresses in the pinned standard CSR
    /// catalog; v9 adds complete source form signatures, field-map closure,
    /// explicit admission partitions, and checked report rendering; v10 binds
    /// those signatures and row checks to the exact owning extension version;
    /// v11 records the explicitly modeled vector CSR targets and `vcsr` field
    /// aliases alongside the FP alias contract; v13 makes the absence of a
    /// per-instruction version field explicit instead of relying on null.
    pub const CURRENT_SCHEMA_VERSION: u32 = 13;

    /// Whether this inventory carries the schema-v4/v5 facts used for
    /// semantic alias counts and typed architectural effect inspection. Older
    /// and future inventories remain deserializable, but unsupported facts
    /// stay unknown.
    pub fn has_current_effect_metadata(&self) -> bool {
        (4..=Self::CURRENT_SCHEMA_VERSION).contains(&self.schema_version)
            && self
                .coverage_granularity
                .alias_deduplicated_instruction_count
                .is_some()
            && self
                .coverage_granularity
                .supported_alias_deduplicated_instruction_count
                .is_some()
            && self.rows.iter().all(|row| row.semantics.is_some())
    }

    /// Reject a legacy inventory before a consumer relies on the schema-v4
    /// semantic alias/effect fields. Schema-v3 remains readable for archival
    /// and replay metadata, but its new fields are explicitly unknown.
    pub fn require_current_effect_metadata(&self) -> Result<(), String> {
        if self.has_current_effect_metadata() {
            Ok(())
        } else {
            Err(format!(
                "instruction policy inventory schema {} does not provide complete schema-v4 semantic alias/effect metadata",
                self.schema_version,
            ))
        }
    }

    /// Require the closed, source-form-level admission directory introduced
    /// by schema v9 and extension-version binding introduced by schema v10.
    /// Older serialized reports remain readable, but missing
    /// form identities and field-map statuses are unknown and cannot be used
    /// to admit candidates.
    pub fn require_current_admission_metadata(&self) -> Result<(), String> {
        if self.schema_version == Self::CURRENT_SCHEMA_VERSION
            && self.rows.iter().all(|row| {
                !row.catalog_form_signature.is_empty()
                    && !row.encoding_field_map_reason.is_empty()
            })
        {
            self.validate_catalog_closure()
        } else {
            Err(format!(
                "instruction policy inventory schema {} lacks the closed schema-v10 admission/form metadata",
                self.schema_version
            ))
        }
    }

    /// Check row identity, source-catalog closure, profile partitioning,
    /// aggregate counts, and symmetric alias/overlap relations. Consumers
    /// should call this before treating the serialized admission table as a
    /// complete directory.
    pub fn validate_catalog_closure(&self) -> Result<(), String> {
        if self.schema_version > Self::CURRENT_SCHEMA_VERSION {
            return Err(format!(
                "instruction policy inventory schema {} is newer than supported schema {}; admission metadata remains unknown",
                self.schema_version,
                Self::CURRENT_SCHEMA_VERSION,
            ));
        }
        let source_catalog = catalog_audit::checked_in_instruction_catalog();
        let extension_catalog = catalog_audit::checked_in_extension_catalog();
        if self.catalog_repository != extension_catalog.source.repository
            || self.catalog_branch != extension_catalog.source.branch
            || self.catalog_commit != extension_catalog.source.commit
        {
            return Err("instruction policy report source revision differs from the checked-in catalog".into());
        }
        if self.catalog_total != source_catalog.len() || self.rows.len() != source_catalog.len() {
            return Err(format!(
                "instruction policy catalog closure mismatch: source={}, declared={}, rows={}",
                source_catalog.len(), self.catalog_total, self.rows.len()
            ));
        }
        if self.silently_omitted != 0
            || self.catalog_total != self.supported_total + self.unsupported_total
        {
            return Err(format!(
                "instruction policy catalog partition is incomplete: silently_omitted={}, supported={}, unsupported={}, total={}",
                self.silently_omitted,
                self.supported_total,
                self.unsupported_total,
                self.catalog_total
            ));
        }

        let mut supported_total = 0usize;
        let mut by_index = BTreeMap::new();
        let mut mnemonic_set = BTreeSet::new();
        let mut supported_mnemonic_set = BTreeSet::new();
        let mut all_signatures = BTreeSet::new();
        let mut supported_signatures = BTreeSet::new();
        let mut family_status_counts = BTreeMap::<(InstructionPolicyFamily, InstructionPolicyStatus), usize>::new();
        let mut policy_counts = BTreeMap::<InstructionPolicyStatus, usize>::new();
        let mut admission_counts = BTreeMap::<InstructionPolicyStatus, (usize, usize)>::new();
        let mut field_map_counts =
            BTreeMap::<InstructionPolicyEncodingFieldMapStatus, (usize, usize)>::new();
        let mut encoding_identity_counts =
            BTreeMap::<InstructionPolicyEncodingIdentityStatus, (usize, usize)>::new();
        let base = match self.xlen {
            XLen::X32 => ISABase::RV32,
            XLen::X64 => ISABase::RV64,
        };
        let enabled_extensions = self.enabled_extensions.iter().cloned().collect::<BTreeSet<_>>();
        if enabled_extensions.len() != self.enabled_extensions.len() {
            return Err("instruction policy request extension list contains duplicates".into());
        }
        let known_extensions = extension_catalog
            .extensions
            .iter()
            .map(|extension| extension.name.as_str())
            .collect::<BTreeSet<_>>();
        if self
            .enabled_extensions
            .iter()
            .any(|extension| !known_extensions.contains(extension.as_str()))
        {
            return Err("instruction policy request includes an extension absent from its source catalog".into());
        }

        for (expected_index, row) in self.rows.iter().enumerate() {
            if row.catalog_index != expected_index
                || row.catalog_index >= self.catalog_total
                || by_index.insert(row.catalog_index, row).is_some()
            {
                return Err(format!(
                    "instruction policy row ordinal {expected_index} has a duplicate or out-of-order catalog index {}",
                    row.catalog_index
                ));
            }
            let source_instruction = &source_catalog[expected_index];
            if !source_instruction_matches_policy_row(
                row,
                source_instruction,
                base,
                &extension_catalog.extensions,
            ) {
                return Err(format!(
                    "instruction policy row {} ('{}') does not match its checked-in source form",
                    row.catalog_index, row.mnemonic
                ));
            }
            let expected_supported = catalog_form_supported_by_extensions(
                source_instruction,
                base,
                &enabled_extensions,
            );
            if row.supported_by_request != expected_supported {
                return Err(format!(
                    "instruction policy row {} ('{}') disagrees with the saved XLEN/extension support set",
                    row.catalog_index, row.mnemonic
                ));
            }
            if row.catalog_form_signature.is_empty()
                || row.catalog_form_signature != catalog_form_signature(row)
            {
                return Err(format!(
                    "instruction policy form signature is missing or inconsistent at catalog row {} ('{}')",
                    row.catalog_index, row.mnemonic
                ));
            }
            if row.policy_reason.trim().is_empty() || row.encoding_field_map_reason.trim().is_empty() {
                return Err(format!(
                    "catalog row {} ('{}') lacks an explicit admission or encoding-field reason",
                    row.catalog_index, row.mnemonic
                ));
            }
            if row.supported_by_request {
                supported_total += 1;
                if row.policy_status == InstructionPolicyStatus::ProfileUnsupported {
                    return Err(format!(
                        "catalog row {} ('{}') is marked supported and PROFILE_UNSUPPORTED",
                        row.catalog_index, row.mnemonic
                    ));
                }
                *policy_counts.entry(row.policy_status).or_default() += 1;
                supported_mnemonic_set.insert(row.mnemonic.as_str());
                supported_signatures.insert(row.catalog_form_signature.as_str());
            } else if row.policy_status != InstructionPolicyStatus::ProfileUnsupported {
                return Err(format!(
                    "catalog row {} ('{}') is unsupported by the request but lacks PROFILE_UNSUPPORTED admission status",
                    row.catalog_index, row.mnemonic
                ));
            }
            *family_status_counts
                .entry((row.family, row.policy_status))
                .or_default() += 1;
            let counts = admission_counts.entry(row.policy_status).or_default();
            counts.0 += 1;
            if row.supported_by_request {
                counts.1 += 1;
            }
            let field_counts = field_map_counts
                .entry(row.encoding_field_map_status)
                .or_default();
            field_counts.0 += 1;
            if row.supported_by_request {
                field_counts.1 += 1;
            }
            let identity_counts = encoding_identity_counts
                .entry(row.encoding_identity_status)
                .or_default();
            identity_counts.0 += 1;
            if row.supported_by_request {
                identity_counts.1 += 1;
            }
            mnemonic_set.insert(row.mnemonic.as_str());
            all_signatures.insert(row.catalog_form_signature.as_str());
        }
        if supported_total != self.supported_total
            || self.unsupported_total != self.catalog_total.saturating_sub(supported_total)
        {
            return Err(format!(
                "instruction policy supported/unsupported totals disagree with rows: supported={supported_total}, declared={}, unsupported={}",
                self.supported_total, self.unsupported_total
            ));
        }

        for row in &self.rows {
            for (relation_name, relations, require_overlap) in [
                (
                    "semantic alias",
                    row.semantic_alias_catalog_indices.as_ref(),
                    true,
                ),
                (
                    "encoding overlap",
                    row.encoding_overlap_catalog_indices.as_ref(),
                    false,
                ),
            ] {
                let Some(relations) = relations else {
                    if row.encoding_identity_status == InstructionPolicyEncodingIdentityStatus::Available {
                        return Err(format!(
                            "catalog row {} has exact encoding metadata but unknown {relation_name} relations",
                            row.catalog_index
                        ));
                    }
                    continue;
                };
                let mut seen_relations = BTreeSet::new();
                for related_index in relations {
                    if *related_index == row.catalog_index
                        || !seen_relations.insert(*related_index)
                    {
                        return Err(format!(
                            "catalog row {} has a self or duplicate {relation_name} index {related_index}",
                            row.catalog_index
                        ));
                    }
                    let Some(other) = by_index.get(related_index) else {
                        return Err(format!(
                            "catalog row {} references absent {relation_name} row {related_index}",
                            row.catalog_index
                        ));
                    };
                    if !row
                        .encoding_overlap_catalog_indices
                        .as_ref()
                        .is_some_and(|indices| indices.contains(related_index))
                        || !other
                            .encoding_overlap_catalog_indices
                            .as_ref()
                            .is_some_and(|indices| indices.contains(&row.catalog_index))
                    {
                        return Err(format!(
                            "catalog {relation_name} relation {}↔{} is not symmetric/present in the overlap table",
                            row.catalog_index, related_index
                        ));
                    }
                    if require_overlap
                        && !other.semantic_alias_catalog_indices.as_ref().is_some_and(|indices| indices.contains(&row.catalog_index))
                    {
                        return Err(format!(
                            "semantic alias relation {}↔{} is not symmetric",
                            row.catalog_index, related_index
                        ));
                    }
                }
            }
        }

        let mut independently_recomputed_relations = self.rows.clone();
        for row in &mut independently_recomputed_relations {
            row.semantic_alias_catalog_indices = None;
            row.encoding_overlap_catalog_indices = None;
        }
        populate_encoding_relations(&mut independently_recomputed_relations);
        if self.rows.iter().zip(&independently_recomputed_relations).any(
            |(actual, expected)| {
                actual.semantic_alias_catalog_indices != expected.semantic_alias_catalog_indices
                    || actual.encoding_overlap_catalog_indices
                        != expected.encoding_overlap_catalog_indices
            },
        ) {
            return Err("instruction policy alias/overlap rows do not match independently recomputed catalog relations".into());
        }

        let expected_identity_available = self
            .rows
            .iter()
            .filter(|row| row.isa_bases.contains(&base))
            .all(|row| {
                row.encoding_identity_status == InstructionPolicyEncodingIdentityStatus::Available
            });
        let all_alias_representatives = self
            .rows
            .iter()
            .map(alias_representative)
            .collect::<BTreeSet<_>>()
            .len();
        let supported_alias_representatives = self
            .rows
            .iter()
            .filter(|row| row.supported_by_request)
            .map(alias_representative)
            .collect::<BTreeSet<_>>()
            .len();
        if self.coverage_granularity.catalog_record_count != self.catalog_total
            || self.coverage_granularity.supported_catalog_record_count != self.supported_total
            || self.coverage_granularity.distinct_mnemonic_count != mnemonic_set.len()
            || self.coverage_granularity.supported_distinct_mnemonic_count
                != supported_mnemonic_set.len()
            || self.coverage_granularity.distinct_catalog_form_signature_count
                != all_signatures.len()
            || self.coverage_granularity.supported_distinct_catalog_form_signature_count
                != supported_signatures.len()
            || self
                .coverage_granularity
                .alias_deduplicated_instruction_count
                != Some(all_alias_representatives)
            || self
                .coverage_granularity
                .supported_alias_deduplicated_instruction_count
                != Some(supported_alias_representatives)
            || self.coverage_granularity.exact_encoding_identity_available
                != expected_identity_available
        {
            return Err("instruction policy catalog granularity aggregates disagree with rows".into());
        }
        if self.supported_policy_status_counts
            != policy_counts
                .iter()
                .map(|(status, supported_instruction_count)| InstructionPolicyStatusCount {
                    status: *status,
                    supported_instruction_count: *supported_instruction_count,
                })
                .collect::<Vec<_>>()
        {
            return Err("supported admission-status counts disagree with catalog rows".into());
        }
        let expected_family_counts = family_status_counts
            .into_iter()
            .map(|((family, status), instruction_count)| InstructionPolicyFamilyStatusCount {
                family,
                status,
                instruction_count,
            })
            .collect::<Vec<_>>();
        if self.family_status_counts != expected_family_counts {
            return Err("instruction family/admission counts disagree with catalog rows".into());
        }
        let expected_admission_counts = status_count_tuples(admission_counts);
        let actual_admission_counts = self
            .catalog_admission_status_counts
            .iter()
            .map(|count| {
                (
                    count.status,
                    count.catalog_record_count,
                    count.supported_catalog_record_count,
                )
            })
            .collect::<Vec<_>>();
        let expected_field_counts = status_count_tuples(field_map_counts);
        let actual_field_counts = self
            .encoding_field_map_status_counts
            .iter()
            .map(|count| {
                (
                    count.status,
                    count.catalog_record_count,
                    count.supported_catalog_record_count,
                )
            })
            .collect::<Vec<_>>();
        let expected_encoding_counts = status_count_tuples(encoding_identity_counts);
        let actual_encoding_counts = self
            .coverage_granularity
            .encoding_identity_status_counts
            .iter()
            .map(|count| {
                (
                    count.status,
                    count.catalog_record_count,
                    count.supported_catalog_record_count,
                )
            })
            .collect::<Vec<_>>();
        if expected_admission_counts != actual_admission_counts
            || expected_field_counts != actual_field_counts
            || expected_encoding_counts != actual_encoding_counts
        {
            return Err("instruction policy status aggregates disagree with catalog rows".into());
        }
        Ok(())
    }

    /// JSON API for persisting a complete request-scoped directory and its
    /// exact admission reasons alongside manifests.
    pub fn render_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Human-readable full-catalog admission report. Every catalog row is
    /// rendered, including unsupported, unmodelled, overlapping, and aliased
    /// entries; long-form operand/effect metadata remains in `render_json_pretty`.
    pub fn render_markdown(&self) -> String {
        use std::fmt::Write as _;
        let mut output = String::new();
        let _ = writeln!(output, "# RISC-V Instruction Admission Directory\n");
        let _ = writeln!(
            output,
            "- Catalog source: `{}` / `{}` / `{}`",
            self.catalog_repository, self.catalog_branch, self.catalog_commit
        );
        let _ = writeln!(output, "- Profile: `{:?}` / `{}` / `{}`", self.xlen, self.enabled_extensions.join(", "), markdown_cell(&self.execution_profile));
        let _ = writeln!(output, "- Catalog rows: `{}`; supported: `{}`; unsupported: `{}`; silently omitted: `{}`", self.catalog_total, self.supported_total, self.unsupported_total, self.silently_omitted);
        let _ = writeln!(output, "- Distinct mnemonics: `{}`; exact source-form signatures: `{}`; semantic-alias-collapsed identities: `{}`\n", self.coverage_granularity.distinct_mnemonic_count, self.coverage_granularity.distinct_catalog_form_signature_count, self.coverage_granularity.alias_deduplicated_instruction_count.unwrap_or_default());
        let _ = writeln!(output, "| Catalog row | Mnemonic | XLEN | Extension/version | Instruction version provenance | Encoding | Field map | Admission | Reason | Aliases | Overlaps |");
        let _ = writeln!(output, "| ---: | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
        for row in &self.rows {
            let pattern = row.encoding_match_pattern.as_deref().unwrap_or("<missing>");
            let pattern = markdown_cell(pattern);
            let extension_version = row.primary_extension_version.as_deref().unwrap_or("<unknown>");
            let extension = markdown_cell(&format!("{} @ {}", row.primary_extension, extension_version));
            let instruction_version = match row.instruction_version_provenance {
                InstructionPolicyVersionProvenance::SourceDeclared => row
                    .instruction_version
                    .as_deref()
                    .map(|version| version.to_string())
                    .unwrap_or_else(|| "<source-declared but missing value>".into()),
                InstructionPolicyVersionProvenance::NotDeclaredBySourceSchema => {
                    "<not declared by source schema>".into()
                }
                InstructionPolicyVersionProvenance::Unknown => "<unknown>".into(),
            };
            let instruction_version = markdown_cell(&instruction_version);
            let reason = markdown_cell(&row.policy_reason);
            let field_map = markdown_cell(&format!("{:?}: {}", row.encoding_field_map_status, row.encoding_field_map_reason));
            let aliases = row.semantic_alias_catalog_indices.as_ref().map_or_else(|| "<unknown>".into(), |indices| indices.iter().map(usize::to_string).collect::<Vec<_>>().join(", "));
            let overlaps = row.encoding_overlap_catalog_indices.as_ref().map_or_else(|| "<unknown>".into(), |indices| indices.iter().map(usize::to_string).collect::<Vec<_>>().join(", "));
            let _ = writeln!(output, "| {} | `{}` | {} | `{}` | {} | `{}` | {} | `{:?}` | {} | {} | {} |", row.catalog_index, markdown_cell(&row.mnemonic), row.isa_bases.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "), extension, instruction_version, pattern, field_map, row.policy_status, reason, aliases, overlaps);
        }
        output
    }

    /// Build a complete request-scoped inventory without consulting a
    /// generation allow-list or provider capability table.
    pub fn for_request(request: &FragmentProgramRequest) -> Result<Self, String> {
        request.validate()?;
        let (base, catalog_repository, catalog_branch, catalog_commit, mut rows) =
            request_inventory_rows(request);
        populate_encoding_relations(&mut rows);
        let supported_total = rows.iter().filter(|row| row.supported_by_request).count();
        let all_mnemonics = rows
            .iter()
            .map(|row| row.mnemonic.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        let supported_mnemonics = rows
            .iter()
            .filter(|row| row.supported_by_request)
            .map(|row| row.mnemonic.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        let all_form_signatures = rows
            .iter()
            .map(|row| row.catalog_form_signature.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        let supported_form_signatures = rows
            .iter()
            .filter(|row| row.supported_by_request)
            .map(|row| row.catalog_form_signature.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        let alias_deduplicated_instruction_count = rows
            .iter()
            .map(alias_representative)
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        let supported_alias_deduplicated_instruction_count = rows
            .iter()
            .filter(|row| row.supported_by_request)
            .map(alias_representative)
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        let mut status_counts = std::collections::BTreeMap::new();
        let mut family_status_counts = std::collections::BTreeMap::new();
        let mut encoding_identity_status_counts = std::collections::BTreeMap::new();
        let mut encoding_field_map_status_counts = BTreeMap::new();
        let mut catalog_admission_status_counts = BTreeMap::new();
        for row in &rows {
            let admission_counts = catalog_admission_status_counts
                .entry(row.policy_status)
                .or_insert((0usize, 0usize));
            admission_counts.0 += 1;
            if row.supported_by_request {
                admission_counts.1 += 1;
            }
            let field_map_counts = encoding_field_map_status_counts
                .entry(row.encoding_field_map_status)
                .or_insert((0usize, 0usize));
            field_map_counts.0 += 1;
            if row.supported_by_request {
                field_map_counts.1 += 1;
            }
            if row.supported_by_request {
                *status_counts.entry(row.policy_status).or_insert(0usize) += 1;
            }
            let encoding_counts = encoding_identity_status_counts
                .entry(row.encoding_identity_status)
                .or_insert((0usize, 0usize));
            encoding_counts.0 += 1;
            if row.supported_by_request {
                encoding_counts.1 += 1;
            }
            *family_status_counts
                .entry((row.family, row.policy_status))
                .or_insert(0usize) += 1;
        }
        let csr_target_policies = csr_target_policies();
        let mut csr_target_status_counts = std::collections::BTreeMap::new();
        for policy in &csr_target_policies {
            *csr_target_status_counts.entry(policy.status).or_insert(0usize) += 1;
        }

        let inventory = Self {
            schema_version: Self::CURRENT_SCHEMA_VERSION,
            catalog_repository,
            catalog_branch,
            catalog_commit,
            xlen: request.xlen,
            enabled_extensions: request.enabled_extensions.iter().cloned().collect(),
            execution_profile: format!("{:?}", request.execution_profile),
            encoding_metadata_scope: "Rows are bound to the checked-in catalog commit and exact source catalog index. The per-XLEN match pattern, bit width, and variable locations are copied from that exact form; the independent field-map status requires every '-' bit to be covered and every overlap to be explicitly aliased. Exact semantic aliases are distinguished from mere encoding overlaps. Admission status/reason is a fail-closed slot category; per-instance effects and any declared domain/capsule/environment contract still require validation. Per-instruction release versions are not declared by the source schema: instruction_version is null with instruction_version_provenance=NOT_DECLARED_BY_SOURCE_SCHEMA. Primary extension versions and source-declared pseudoinstruction mappings are reported separately.".into(),
            catalog_total: rows.len(),
            supported_total,
            unsupported_total: rows.len().saturating_sub(supported_total),
            silently_omitted: catalog_audit::checked_in_instruction_catalog()
                .len()
                .saturating_sub(rows.len()),
            coverage_granularity: InstructionPolicyCoverageGranularity {
                catalog_record_count: rows.len(),
                distinct_mnemonic_count: all_mnemonics.len(),
                distinct_catalog_form_signature_count: all_form_signatures.len(),
                alias_deduplicated_instruction_count: Some(
                    alias_deduplicated_instruction_count,
                ),
                supported_catalog_record_count: supported_total,
                supported_distinct_mnemonic_count: supported_mnemonics.len(),
                supported_distinct_catalog_form_signature_count:
                    supported_form_signatures.len(),
                supported_alias_deduplicated_instruction_count: Some(
                    supported_alias_deduplicated_instruction_count,
                ),
                exact_encoding_identity_available: rows
                    .iter()
                    .filter(|row| row.isa_bases.contains(&base))
                    .all(|row| {
                        row.encoding_match_pattern.is_some()
                            && row.encoding_mask_pattern.is_some()
                            && row.encoding_bit_width.is_some()
                    }),
                encoding_identity_status_counts: encoding_identity_status_counts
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
                    .collect(),
            },
            supported_policy_status_counts: status_counts
                .into_iter()
                .map(
                    |(status, supported_instruction_count)| InstructionPolicyStatusCount {
                        status,
                        supported_instruction_count,
                    },
                )
                .collect(),
            catalog_admission_status_counts: catalog_admission_status_counts
                .into_iter()
                .map(|(status, (catalog_record_count, supported_catalog_record_count))| {
                    InstructionPolicyCatalogAdmissionCount {
                        status,
                        catalog_record_count,
                        supported_catalog_record_count,
                    }
                })
                .collect(),
            encoding_field_map_status_counts: encoding_field_map_status_counts
                .into_iter()
                .map(|(status, (catalog_record_count, supported_catalog_record_count))| {
                    InstructionPolicyEncodingFieldMapCount {
                        status,
                        catalog_record_count,
                        supported_catalog_record_count,
                    }
                })
                .collect(),
            family_status_counts: family_status_counts
                .into_iter()
                .map(|((family, status), instruction_count)| {
                    InstructionPolicyFamilyStatusCount {
                        family,
                        status,
                        instruction_count,
                    }
                })
                .collect(),
            csr_target_policies,
            csr_target_policy_status_counts: csr_target_status_counts
                .into_iter()
                .map(|(status, target_count)| InstructionPolicyCsrTargetStatusCount {
                    status,
                    target_count,
                })
                .collect(),
            csr_alias_groups: csr_alias_groups(),
            rows,
        };
        inventory.validate_catalog_closure()?;
        Ok(inventory)
    }
}

fn csr_target_policies() -> Vec<InstructionPolicyCsrTargetPolicy> {
    checked_in_standard_csr_catalog()
        .csrs
        .iter()
        .map(|csr| {
            let modeled_fp_subset = csr.address == 0x001;
            let domain_restricted_fp_subset = matches!(csr.address, 0x002 | 0x003);
            let modeled_vector_subset = matches!(
                csr.address,
                0x008 | 0x009 | 0x00a | 0x00f | 0xc20 | 0xc21 | 0xc22
            );
            let (status, reason) = if modeled_fp_subset {
                (
                    InstructionPolicyCsrTargetStatus::ObservableUnderCompleteFpStateGate,
                    "this address is part of the explicitly modeled fflags/frm/fcsr FP-state subset under the complete FP-state observation gate; only the declared low field bits and alias relations have effect rules".to_string(),
                )
            } else if domain_restricted_fp_subset {
                (
                    InstructionPolicyCsrTargetStatus::DomainRestrictedUnderCompleteFpStateGate,
                    "this FP CSR is observed under the complete FP-state gate, but writes may set frm through this address; only a proven effective frm encoding in 0..=4 is portable, while reserved 5..=7 values lose deterministic state facts and cannot support a dynamic-rounding consumer".to_string(),
                )
            } else if modeled_vector_subset {
                (
                    InstructionPolicyCsrTargetStatus::ObservableUnderCompleteVectorStateGate,
                    "this address is part of the bounded vector CSR effect subset under the complete vector-state observation gate; vstart/vxrm/vxsat/vcsr and vl/vtype/vlenb reads are modeled, while writes to architecturally read-only vl/vtype/vlenb are rejected as unsupported/trapping accesses".to_string(),
                )
            } else {
                (
                    InstructionPolicyCsrTargetStatus::CataloguedButEffectsUnmodelled,
                    format!(
                        "this exact standard CSR address is catalogued (privilege={}, writable={}), but its field, alias, access-suppression, and side-effect rules are not modeled; catalog metadata does not admit this target",
                        csr.privilege_mode, csr.writable,
                    ),
                )
            };
            InstructionPolicyCsrTargetPolicy {
                address: Some(csr.address),
                name: Some(csr.name.clone()),
                catalog_writable: Some(csr.writable),
                catalog_privilege_mode: Some(csr.privilege_mode.clone()),
                catalog_length: Some(csr.length.clone()),
                defined_by_extensions: csr.defined_by_extensions.clone(),
                status,
                reason,
            }
        })
        .chain(std::iter::once(InstructionPolicyCsrTargetPolicy {
            address: None,
            name: None,
            catalog_writable: None,
            catalog_privilege_mode: None,
            catalog_length: None,
            defined_by_extensions: Vec::new(),
            status: InstructionPolicyCsrTargetStatus::Unmodelled,
            reason: "this address is absent from the pinned standard CSR catalog or is platform-specific; no address, field, privilege, permission, alias, or access-effect contract is available, so reject it unless a separate reviewed platform contract is supplied".into(),
        }))
        .collect()
}

fn csr_alias_groups() -> Vec<InstructionPolicyCsrAliasGroup> {
    vec![
        InstructionPolicyCsrAliasGroup {
            name: "floating-point-control-status".into(),
            container_name: "fcsr".into(),
            container_address: 0x003,
            container_width: 8,
            fields: vec![
                InstructionPolicyCsrAliasField {
                    name: "fflags".into(),
                    address: 0x001,
                    lsb: 0,
                    width: 5,
                },
                InstructionPolicyCsrAliasField {
                    name: "frm".into(),
                    address: 0x002,
                    lsb: 5,
                    width: 3,
                },
            ],
        },
        InstructionPolicyCsrAliasGroup {
            name: "vector-control-status".into(),
            container_name: "vcsr".into(),
            container_address: 0x00f,
            container_width: 3,
            fields: vec![
                InstructionPolicyCsrAliasField {
                    name: "vxrm".into(),
                    address: 0x00a,
                    lsb: 1,
                    width: 2,
                },
                InstructionPolicyCsrAliasField {
                    name: "vxsat".into(),
                    address: 0x009,
                    lsb: 0,
                    width: 1,
                },
            ],
        },
    ]
}

/// Build the row-level request view shared by full audit inventories and the
/// fragment generation catalog. Relation fields start as `None`; only the
/// full inventory subsequently computes them.
fn request_inventory_rows(
    request: &FragmentProgramRequest,
) -> (
    ISABase,
    String,
    String,
    String,
    Vec<InstructionPolicyInventoryRow>,
) {
    let base = match request.xlen {
        XLen::X32 => ISABase::RV32,
        XLen::X64 => ISABase::RV64,
    };
    let catalog = catalog_audit::checked_in_instruction_catalog();
    let extension_catalog = catalog_audit::checked_in_extension_catalog();
    let rows = catalog
        .iter()
        .enumerate()
        .map(|(catalog_index, instruction)| {
            row_for_instruction(
                catalog_index,
                instruction,
                base,
                request,
                &extension_catalog.extensions,
            )
        })
        .collect();
    (
        base,
        extension_catalog.source.repository.clone(),
        extension_catalog.source.branch.clone(),
        extension_catalog.source.commit.clone(),
        rows,
    )
}

/// Build a deterministic signature from the exact source form metadata
/// available for this row. If encoding metadata is absent, `None` remains part
/// of the signature instead of substituting instruction width as identity.
fn catalog_form_signature(
    row: &InstructionPolicyInventoryRow,
) -> String {
    let mut required_extensions = row.required_extensions.clone();
    required_extensions.sort();
    required_extensions.dedup();
    serde_json::to_string(&(
        (
            &row.mnemonic,
            &row.isa_bases,
            &row.primary_extension,
            &row.instruction_version,
            row.instruction_version_provenance,
            &row.primary_extension_version,
            required_extensions,
            &row.assembly_syntax_kind,
            &row.assembly_syntax,
        ),
        (
            row.encoding_bytes,
            &row.encoding_match_pattern,
            &row.encoding_mask_pattern,
            &row.encoding_variables,
            &row.pseudoinstructions,
            &row.operands,
            &row.fixed_operands,
            &row.semantics,
            &row.memory_access,
        ),
    ))
    .expect("instruction-policy catalog form metadata is serializable")
}

fn markdown_cell(value: &str) -> String {
    value.replace('\n', " ").replace('|', "\\|").replace('\r', " ")
}

/// The lowest source-row index represents an exact semantic alias group.
/// Rows without a proven alias relation retain their own identity even when
/// their encoding patterns overlap.
fn alias_representative(row: &InstructionPolicyInventoryRow) -> usize {
    row.semantic_alias_catalog_indices
        .as_ref()
        .and_then(|aliases| aliases.iter().copied().min())
        .map_or(row.catalog_index, |alias| alias.min(row.catalog_index))
}

fn encoding_variable_location_bits(location: &str, width: usize) -> Option<BTreeSet<usize>> {
    let mut bits = BTreeSet::new();
    if location.is_empty() {
        return None;
    }
    for segment in location.split('|') {
        if segment.is_empty() {
            return None;
        }
        let (high, low) = if let Some((high, low)) = segment.split_once('-') {
            (high.parse::<usize>().ok()?, low.parse::<usize>().ok()?)
        } else {
            let bit = segment.parse::<usize>().ok()?;
            (bit, bit)
        };
        if high < low || high >= width {
            return None;
        }
        for bit in low..=high {
            if !bits.insert(bit) {
                return None;
            }
        }
    }
    Some(bits)
}

pub(crate) fn encoding_field_map_status(
    instruction: &Instruction,
    base: ISABase,
) -> (InstructionPolicyEncodingFieldMapStatus, String) {
    if !instruction.isa_bases.contains(&base) {
        return (
            InstructionPolicyEncodingFieldMapStatus::NotApplicableToXlen,
            format!("source instruction does not apply to {base}"),
        );
    }
    let Some(form) = instruction
        .encoding
        .as_ref()
        .and_then(|encoding| encoding.form_for(base))
    else {
        return (
            InstructionPolicyEncodingFieldMapStatus::FormMissing,
            "source catalog has no encoding form for this XLEN; no sibling form is inferred".into(),
        );
    };
    if encoding_mask_from_match(&form.match_pattern).is_none() {
        return (
            InstructionPolicyEncodingFieldMapStatus::PatternMalformed,
            "source match pattern is empty or contains characters outside 0, 1, and -".into(),
        );
    }
    let width = form.match_pattern.len();
    let variable_bits = form
        .match_pattern
        .bytes()
        .enumerate()
        .filter_map(|(index, bit)| {
            (bit == b'-').then_some(width.saturating_sub(index + 1))
        })
        .collect::<BTreeSet<_>>();
    let Some(variables) = form.variables.as_ref() else {
        if variable_bits.is_empty() {
            return (
                InstructionPolicyEncodingFieldMapStatus::Complete,
                "fixed encoding has no variable bits and needs no variable map".into(),
            );
        }
        return (
            InstructionPolicyEncodingFieldMapStatus::VariableMapMissing,
            format!(
                "source pattern has {} variable bits but declares no variable-field map",
                variable_bits.len()
            ),
        );
    };
    if variables.is_empty() && !variable_bits.is_empty() {
        return (
            InstructionPolicyEncodingFieldMapStatus::VariableMapMissing,
            format!(
                "source pattern has {} variable bits but declares an empty variable-field map",
                variable_bits.len()
            ),
        );
    }

    let mut names = HashSet::new();
    let mut fields = Vec::with_capacity(variables.len());
    for variable in variables {
        if !names.insert(variable.name.as_str()) {
            return (
                InstructionPolicyEncodingFieldMapStatus::DuplicateVariableName,
                format!("variable map repeats operand name `{}`", variable.name),
            );
        }
        let Some(bits) = encoding_variable_location_bits(&variable.location, width) else {
            return (
                InstructionPolicyEncodingFieldMapStatus::VariableLocationMalformed,
                format!(
                    "operand `{}` has malformed/out-of-range source location `{}` for a {width}-bit encoding",
                    variable.name, variable.location
                ),
            );
        };
        if bits.iter().any(|bit| {
            form.match_pattern
                .as_bytes()
                .get(width - bit - 1)
                .is_none_or(|pattern_bit| *pattern_bit != b'-')
        }) {
            return (
                InstructionPolicyEncodingFieldMapStatus::VariableCoversFixedBit,
                format!(
                    "operand `{}` source location `{}` covers one or more fixed match bits",
                    variable.name, variable.location
                ),
            );
        }
        fields.push((variable.name.as_str(), variable.alias.as_deref(), bits));
    }

    for (name, alias, bits) in &fields {
        if let Some(alias) = alias {
            let Some((_, _, alias_bits)) = fields.iter().find(|(candidate, _, _)| candidate == alias)
            else {
                return (
                    InstructionPolicyEncodingFieldMapStatus::AliasTargetInvalid,
                    format!("operand `{name}` aliases absent source variable `{alias}`"),
                );
            };
            if *name == *alias || bits != alias_bits {
                return (
                    InstructionPolicyEncodingFieldMapStatus::AliasTargetInvalid,
                    format!(
                        "operand `{name}` alias `{alias}` does not name a distinct variable with the same source bits"
                    ),
                );
            }
        }
    }

    let mut has_explicit_alias = false;
    for left in 0..fields.len() {
        for right in (left + 1)..fields.len() {
            let (left_name, left_alias, left_bits) = &fields[left];
            let (right_name, right_alias, right_bits) = &fields[right];
            if left_bits.is_disjoint(right_bits) {
                continue;
            }
            let declared_alias = left_bits == right_bits
                && (left_alias.is_some_and(|alias| alias == *right_name)
                    || right_alias.is_some_and(|alias| alias == *left_name));
            if !declared_alias {
                return (
                    InstructionPolicyEncodingFieldMapStatus::UnaliasedVariableOverlap,
                    format!(
                        "source variables `{left_name}` and `{right_name}` overlap without an exact catalog alias declaration"
                    ),
                );
            }
            has_explicit_alias = true;
        }
    }

    let covered = fields
        .iter()
        .flat_map(|(_, _, bits)| bits.iter().copied())
        .collect::<BTreeSet<_>>();
    if covered != variable_bits {
        let missing = variable_bits.difference(&covered).count();
        let extra = covered.difference(&variable_bits).count();
        return (
            InstructionPolicyEncodingFieldMapStatus::VariableCoverageMismatch,
            format!(
                "source variable locations do not exactly cover match-pattern '-' bits (missing={missing}, extra={extra})"
            ),
        );
    }

    if has_explicit_alias {
        (
            InstructionPolicyEncodingFieldMapStatus::CompleteWithAliases,
            "all variable bits are covered; overlapping fields are explicit same-location catalog aliases and require equality-aware operand reconstruction".into(),
        )
    } else {
        (
            InstructionPolicyEncodingFieldMapStatus::Complete,
            "all variable bits are covered exactly once by unique source operand fields".into(),
        )
    }
}

fn source_instruction_matches_policy_row(
    row: &InstructionPolicyInventoryRow,
    instruction: &Instruction,
    base: ISABase,
    extension_catalog: &[riscv_instruction_schema::ExtensionMetadata],
) -> bool {
    let expected_form = instruction
        .encoding
        .as_ref()
        .and_then(|encoding| encoding.form_for(base));
    let expected_pattern = expected_form.map(|form| form.match_pattern.clone());
    let (expected_mask, expected_width) = expected_form
        .and_then(|form| encoding_mask_from_match(&form.match_pattern))
        .map_or((None, None), |(mask, width)| (Some(mask), Some(width)));
    let expected_encoding_bytes = expected_form.and_then(|form| {
        if form.match_pattern.len() % 8 != 0 {
            None
        } else {
            u8::try_from(form.match_pattern.len() / 8).ok()
        }
    });
    let expected_variables = expected_form.and_then(|form| {
        form.variables.as_ref().map(|variables| {
            variables
                .iter()
                .map(|variable| InstructionPolicyEncodingVariable {
                    name: variable.name.clone(),
                    location: variable.location.clone(),
                    alias: variable.alias.clone(),
                })
                .collect::<Vec<_>>()
        })
    });
    let expected_pseudoinstructions = instruction
        .pseudoinstructions
        .iter()
        .map(|pseudo| InstructionPolicyPseudoinstruction {
            condition: pseudo.condition.clone(),
            target_assembly: pseudo.target_assembly.clone(),
        })
        .collect::<Vec<_>>();
    let (expected_syntax_kind, expected_syntax) = match &instruction.assembly_syntax {
        AssemblySyntax::Format(source) => ("FORMAT", source.as_str()),
        AssemblySyntax::RustCode(source) => ("RUST_CODE", source.as_str()),
    };
    let expected_primary_extension = instruction.primary_extension_for(base).to_string();
    let expected_primary_extension_version = extension_catalog
        .iter()
        .find(|extension| extension.name.as_str() == expected_primary_extension)
        .and_then(|extension| extension.version.clone());
    let expected_identity = if !instruction.isa_bases.contains(&base) {
        InstructionPolicyEncodingIdentityStatus::NotApplicableToXlen
    } else if let Some(form) = expected_form {
        if encoding_mask_from_match(&form.match_pattern).is_some() {
            InstructionPolicyEncodingIdentityStatus::Available
        } else {
            InstructionPolicyEncodingIdentityStatus::PatternMalformed
        }
    } else {
        InstructionPolicyEncodingIdentityStatus::FormMissing
    };
    let (expected_field_status, expected_field_reason) = encoding_field_map_status(instruction, base);
    row.mnemonic == instruction.name
        && row.isa_bases == instruction.isa_bases
        && row.primary_extension == expected_primary_extension
        && row.primary_extension_version == expected_primary_extension_version
        && row.instruction_version.is_none()
        && row.instruction_version_provenance
            == InstructionPolicyVersionProvenance::NotDeclaredBySourceSchema
        && row.required_extensions
            == instruction
                .required_extensions_for(base)
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        && row.assembly_syntax_kind == expected_syntax_kind
        && row.assembly_syntax == expected_syntax
        && row.encoding_bytes == expected_encoding_bytes
        && row.encoding_match_pattern == expected_pattern
        && row.encoding_mask_pattern == expected_mask
        && row.encoding_bit_width == expected_width
        && row.encoding_identity_status == expected_identity
        && row.encoding_field_map_status == expected_field_status
        && row.encoding_field_map_reason == expected_field_reason
        && row.encoding_variables == expected_variables
        && row.pseudoinstructions == expected_pseudoinstructions
        && row.semantics.as_ref() == Some(&instruction.semantics)
        && row.memory_access == instruction.memory_access
        && row.family == classify_family(instruction)
        && row.csr_access_policy == csr_access_policy(instruction)
        && row.fixed_operands == fixed_operands(instruction)
        && row.operands == instruction_policy_operands(instruction, base)
}

fn row_for_instruction(
    catalog_index: usize,
    instruction: &Instruction,
    base: ISABase,
    request: &FragmentProgramRequest,
    extension_catalog: &[riscv_instruction_schema::ExtensionMetadata],
) -> InstructionPolicyInventoryRow {
    // Keep the directory row's architecture decision tied to this exact
    // catalog form. `supports_instruction(name)` is intentionally convenient
    // for generated Rust instruction values, but it resolves metadata through
    // a mnemonic index. The inventory is form-granular and must not borrow a
    // sibling row's extension/XLEN requirements if a source catalog later
    // carries multiple forms with the same spelling.
    let supported_by_request = catalog_form_supported_by_request(instruction, base, request);
    let (encoding_field_map_status, encoding_field_map_reason) =
        encoding_field_map_status(instruction, base);
    let (mut policy_status, mut policy_reason) =
        classify(instruction, base, request, supported_by_request);
    if supported_by_request
        && !matches!(
            encoding_field_map_status,
            InstructionPolicyEncodingFieldMapStatus::Complete
                | InstructionPolicyEncodingFieldMapStatus::CompleteWithAliases
        )
    {
        policy_status = InstructionPolicyStatus::Unmodelled;
        policy_reason = format!(
            "fail-closed source encoding admission: {}",
            encoding_field_map_reason
        );
    } else if supported_by_request
        && policy_status == InstructionPolicyStatus::Direct
        && encoding_field_map_status
            == InstructionPolicyEncodingFieldMapStatus::CompleteWithAliases
    {
        policy_status = InstructionPolicyStatus::DomainRestricted;
        policy_reason = format!(
            "encoded operands require explicit alias-equality construction before slot admission: {}",
            encoding_field_map_reason
        );
    }
    let family = classify_family(instruction);
    let primary_extension = instruction.primary_extension_for(base).to_string();
    let encoding_form = instruction
        .encoding
        .as_ref()
        .and_then(|encoding| encoding.form_for(base));
    let encoding_identity_status = if !instruction.isa_bases.contains(&base) {
        InstructionPolicyEncodingIdentityStatus::NotApplicableToXlen
    } else if let Some(form) = encoding_form {
        if encoding_mask_from_match(&form.match_pattern).is_some() {
            InstructionPolicyEncodingIdentityStatus::Available
        } else {
            InstructionPolicyEncodingIdentityStatus::PatternMalformed
        }
    } else {
        InstructionPolicyEncodingIdentityStatus::FormMissing
    };
    let (encoding_mask_pattern, encoding_bit_width) = encoding_form
        .and_then(|form| encoding_mask_from_match(&form.match_pattern))
        .map_or((None, None), |(mask, width)| (Some(mask), Some(width)));
    let mut row = InstructionPolicyInventoryRow {
        catalog_index,
        catalog_form_signature: String::new(),
        mnemonic: instruction.name.clone(),
        isa_bases: instruction.isa_bases.clone(),
        primary_extension: primary_extension.clone(),
        required_extensions: instruction
            .required_extensions
            .get(&base)
            .into_iter()
            .flatten()
            .map(ToString::to_string)
            .collect(),
        assembly_syntax_kind: match &instruction.assembly_syntax {
            AssemblySyntax::Format(_) => "FORMAT".into(),
            AssemblySyntax::RustCode(_) => "RUST_CODE".into(),
        },
        assembly_syntax: match &instruction.assembly_syntax {
            AssemblySyntax::Format(source) | AssemblySyntax::RustCode(source) => source.clone(),
        },
        // Derive width from this exact XLEN form. A mnemonic-index lookup can
        // accidentally select a sibling catalog row when names repeat.
        encoding_bytes: encoding_form.and_then(|form| {
            if form.match_pattern.len() % 8 != 0 {
                return None;
            }
            u8::try_from(form.match_pattern.len() / 8).ok()
        }),
        instruction_version: None,
        instruction_version_provenance:
            InstructionPolicyVersionProvenance::NotDeclaredBySourceSchema,
        primary_extension_version: extension_catalog
            .iter()
            .find(|extension| extension.name.as_str() == primary_extension)
            .and_then(|extension| extension.version.clone()),
        encoding_match_pattern: encoding_form.map(|form| form.match_pattern.clone()),
        encoding_mask_pattern,
        encoding_bit_width,
        encoding_identity_status,
        encoding_field_map_status,
        encoding_field_map_reason,
        semantic_alias_catalog_indices: None,
        encoding_overlap_catalog_indices: None,
        encoding_variables: encoding_form.and_then(|form| {
            form.variables.as_ref().map(|variables| {
                variables
                    .iter()
                    .map(|variable| InstructionPolicyEncodingVariable {
                        name: variable.name.clone(),
                        location: variable.location.clone(),
                        alias: variable.alias.clone(),
                    })
                    .collect()
            })
        }),
        pseudoinstructions: instruction
            .pseudoinstructions
            .iter()
            .map(|pseudo| InstructionPolicyPseudoinstruction {
                condition: pseudo.condition.clone(),
                target_assembly: pseudo.target_assembly.clone(),
            })
            .collect(),
        family,
        supported_by_request,
        policy_status,
        policy_reason,
        csr_access_policy: csr_access_policy(instruction),
        semantics: Some(instruction.semantics.clone()),
        memory_access: instruction.memory_access.clone(),
        fixed_operands: fixed_operands(instruction),
        operands: instruction_policy_operands(instruction, base),
    };
    row.catalog_form_signature = catalog_form_signature(&row);
    row
}

fn csr_access_policy(instruction: &Instruction) -> Option<InstructionPolicyCsrAccessPolicy> {
    let has_csr_operand = instruction
        .operands
        .iter()
        .any(|operand| matches!(operand.kind, OperandKind::Csr(_)));
    if !has_csr_operand && instruction.semantics.csr.is_none() {
        return None;
    }

    Some(match instruction.semantics.csr.as_ref() {
        Some(csr) if has_csr_operand && !csr.address_operand.is_empty() => {
            InstructionPolicyCsrAccessPolicy {
                address_operand: csr.address_operand.clone(),
                reads: csr.reads,
                writes: csr.writes,
                status: InstructionPolicyCsrAccessStatus::RequiresConcreteTargetPolicy,
                reason: "this catalog instruction form binds a generic CSR operand rather than a concrete address; resolve its generated target against the address-level CSR policy".into(),
            }
        }
        _ => InstructionPolicyCsrAccessPolicy {
            address_operand: instruction
                .semantics
                .csr
                .as_ref()
                .map(|csr| csr.address_operand.clone())
                .unwrap_or_default(),
            reads: instruction.semantics.csr.as_ref().is_some_and(|csr| csr.reads),
            writes: instruction.semantics.csr.as_ref().is_some_and(|csr| csr.writes),
            status: InstructionPolicyCsrAccessStatus::Unmodelled,
            reason: "CSR-shaped instruction metadata does not provide both a direct CSR operand and a typed address binding".into(),
        },
    })
}

/// Evaluate the active profile against one concrete catalog record rather
/// than resolving its mnemonic back through the generated instruction index.
/// These aggregate-extension aliases mirror `FragmentProgramRequest`'s
/// architectural equivalences; platform/PMA facts remain separate.
fn catalog_form_supported_by_request(
    instruction: &Instruction,
    base: ISABase,
    request: &FragmentProgramRequest,
) -> bool {
    catalog_form_supported_by_extensions(instruction, base, &request.enabled_extensions)
}

fn catalog_form_supported_by_extensions(
    instruction: &Instruction,
    base: ISABase,
    enabled_extensions: &BTreeSet<String>,
) -> bool {
    if !instruction.isa_bases.contains(&base) {
        return false;
    }

    let mut enabled = enabled_extensions.clone();
    if enabled.contains("A") {
        enabled.extend(["Zaamo".to_string(), "Zalrsc".to_string()]);
    }
    if enabled.contains("M") {
        enabled.insert("Zmmul".to_string());
    }
    if enabled.contains("V") {
        enabled.extend([
            "Zvl32b".to_string(),
            "Zvl64b".to_string(),
            "Zvl128b".to_string(),
        ]);
    }
    if ["Zve32x", "Zve32f", "Zve64x", "Zve64f", "Zve64d"]
        .iter()
        .any(|extension| enabled.contains(*extension))
    {
        enabled.insert("Zvl32b".to_string());
    }

    enabled.contains(instruction.primary_extension_for(base).as_str())
        && instruction
            .required_extensions_for(base)
            .iter()
            .all(|required| enabled.contains(required.as_str()))
}

/// Convert an upstream MSB-to-LSB match pattern to a mask string. Invalid or
/// empty patterns are reported as unavailable instead of being repaired.
fn encoding_mask_from_match(pattern: &str) -> Option<(String, u16)> {
    if pattern.is_empty()
        || pattern.len() > usize::from(u16::MAX)
        || pattern.len() % 8 != 0
    {
        return None;
    }
    let mask = pattern
        .bytes()
        .map(|bit| match bit {
            b'0' | b'1' => Some('1'),
            b'-' => Some('0'),
            _ => None,
        })
        .collect::<Option<String>>()?;
    Some((mask, pattern.len() as u16))
}

/// Compute pairwise exact-encoding aliases and compatible fixed-bit overlap
/// relations from match/mask metadata. The relation is scoped to the requested
/// XLEN because `for_request` selected the corresponding source form first.
fn populate_encoding_relations(rows: &mut [InstructionPolicyInventoryRow]) {
    for row in rows.iter_mut() {
        if row.encoding_match_pattern.is_some()
            && row.encoding_mask_pattern.is_some()
            && row.encoding_bit_width.is_some()
        {
            row.semantic_alias_catalog_indices = Some(Vec::new());
            row.encoding_overlap_catalog_indices = Some(Vec::new());
        }
    }

    for left in 0..rows.len() {
        let Some(left_match) = rows[left].encoding_match_pattern.as_deref() else {
            continue;
        };
        let Some(left_mask) = rows[left].encoding_mask_pattern.as_deref() else {
            continue;
        };
        let Some(left_width) = rows[left].encoding_bit_width else {
            continue;
        };

        for right in (left + 1)..rows.len() {
            if rows[right].encoding_bit_width != Some(left_width) {
                continue;
            }
            let Some(right_match) = rows[right].encoding_match_pattern.as_deref() else {
                continue;
            };
            let Some(right_mask) = rows[right].encoding_mask_pattern.as_deref() else {
                continue;
            };
            if !encoding_patterns_overlap(left_match, left_mask, right_match, right_mask) {
                continue;
            }

            let left_index = rows[left].catalog_index;
            let right_index = rows[right].catalog_index;
            if let Some(overlaps) = rows[left].encoding_overlap_catalog_indices.as_mut() {
                overlaps.push(right_index);
            }
            if let Some(overlaps) = rows[right].encoding_overlap_catalog_indices.as_mut() {
                overlaps.push(left_index);
            }

            if exact_encoding_patterns_match(left_match, left_mask, right_match, right_mask)
                && equivalent_catalog_instruction_effects(&rows[left], &rows[right])
            {
                if let Some(aliases) = rows[left].semantic_alias_catalog_indices.as_mut() {
                    aliases.push(right_index);
                }
                if let Some(aliases) = rows[right].semantic_alias_catalog_indices.as_mut() {
                    aliases.push(left_index);
                }
            }
        }
    }
}

/// Equal fixed-bit constraints identify encodings that may overlap; they only
/// identify aliases when the normalized operand shape and architectural
/// effects are also equivalent. In particular, LR/SC `.aq`/`.rl` spellings
/// share a match pattern because those bits are variables, but their ordering
/// semantics differ and must remain separate instruction identities.
fn equivalent_catalog_instruction_effects(
    left: &InstructionPolicyInventoryRow,
    right: &InstructionPolicyInventoryRow,
) -> bool {
    let operand_text = |row: &InstructionPolicyInventoryRow| {
        row.assembly_syntax
            .strip_prefix(&row.mnemonic)
            .map(str::to_string)
    };
    left.assembly_syntax_kind == "FORMAT"
        && right.assembly_syntax_kind == "FORMAT"
        && left.isa_bases == right.isa_bases
        && left.primary_extension == right.primary_extension
        && left.required_extensions == right.required_extensions
        && operand_text(left).is_some()
        && operand_text(left) == operand_text(right)
        && left.operands == right.operands
        && left.encoding_variables == right.encoding_variables
        && left.semantics.is_some()
        && right.semantics.is_some()
        && left.semantics == right.semantics
        && left.memory_access == right.memory_access
}

fn encoding_patterns_overlap(
    left_match: &str,
    left_mask: &str,
    right_match: &str,
    right_mask: &str,
) -> bool {
    if left_match.len() != right_match.len()
        || left_mask.len() != right_mask.len()
        || left_match.len() != left_mask.len()
    {
        return false;
    }

    left_match
        .bytes()
        .zip(left_mask.bytes())
        .zip(right_match.bytes().zip(right_mask.bytes()))
        .all(|((left_value, left_fixed), (right_value, right_fixed))| {
            left_fixed != b'1' || right_fixed != b'1' || left_value == right_value
        })
}

fn exact_encoding_patterns_match(
    left_match: &str,
    left_mask: &str,
    right_match: &str,
    right_mask: &str,
) -> bool {
    if left_mask != right_mask || left_match.len() != right_match.len() {
        return false;
    }
    left_match
        .bytes()
        .zip(right_match.bytes())
        .zip(left_mask.bytes())
        .all(|((left, right), fixed)| fixed != b'1' || left == right)
}

fn fixed_operands(instruction: &Instruction) -> Vec<InstructionPolicyFixedOperand> {
    let mut fixed = Vec::new();
    if let Some(base) = instruction
        .memory_access
        .as_ref()
        .and_then(|memory| memory.base_register_fixed.as_ref())
    {
        fixed.push(InstructionPolicyFixedOperand {
            role: "memory_base".into(),
            register: base.clone(),
        });
    }
    if let Some(control_flow) = &instruction.semantics.control_flow {
        if let Some(register) = &control_flow.target_fixed_register {
            fixed.push(InstructionPolicyFixedOperand {
                role: "control_flow_target".into(),
                register: register.clone(),
            });
        }
        if let Some(register) = &control_flow.link_fixed_register {
            fixed.push(InstructionPolicyFixedOperand {
                role: "control_flow_link".into(),
                register: register.clone(),
            });
        }
    }
    fixed
}

fn instruction_policy_operands(
    instruction: &Instruction,
    base: ISABase,
) -> Vec<InstructionPolicyOperand> {
    instruction
        .operands
        .iter()
        .map(|operand| {
            let restriction = operand.restrictions_for(base);
            InstructionPolicyOperand {
                name: operand.name.clone(),
                kind: operand.kind.to_string(),
                usage: format!("{:?}", operand.usage(instruction)),
                encoded_width: instruction
                    .isa_bases
                    .contains(&base)
                    .then(|| operand.bit_lengths.get(&base).copied())
                    .flatten(),
                syntax_only: operand.usage(instruction) == OperandUsage::SyntaxOnly,
                constraints: restriction
                    .filter(|restriction| restriction.has_explicit_constraints())
                    .map(|restriction| InstructionPolicyOperandConstraints {
                        multiple_of: restriction.multiple_of,
                        min_max: restriction.min_max,
                        forbidden_values: restriction.forbidden_values.clone(),
                        odd_only: restriction.odd_only,
                    }),
            }
        })
        .collect()
}

fn classify_family(instruction: &Instruction) -> InstructionPolicyFamily {
    if instruction.semantics.csr.is_some()
        || instruction
            .operands
            .iter()
            .any(|operand| matches!(operand.kind, OperandKind::Csr(_)))
    {
        return InstructionPolicyFamily::Csr;
    }
    if instruction.semantics.control_flow.is_some() {
        return InstructionPolicyFamily::BranchJump;
    }
    if instruction.uses_vector_registers() {
        return InstructionPolicyFamily::Vector;
    }
    if instruction.uses_floating_point_registers() {
        return InstructionPolicyFamily::FloatingPoint;
    }
    if let Some(concurrency) = &instruction.semantics.concurrency {
        if concurrency.class == MemoryConcurrencyClass::CacheBlockOperation {
            return InstructionPolicyFamily::CacheManagement;
        }
        if concurrency.atomic_operation.is_some()
            || matches!(
                concurrency.class,
                MemoryConcurrencyClass::AtomicRmw
                    | MemoryConcurrencyClass::CompareAndSwap
                    | MemoryConcurrencyClass::LoadReserved
                    | MemoryConcurrencyClass::StoreConditional
                    | MemoryConcurrencyClass::ShadowStackAtomic
            )
        {
            return InstructionPolicyFamily::Atomic;
        }
    }
    if instruction.memory_access.is_some() {
        return InstructionPolicyFamily::ScalarMemory;
    }
    if instruction.semantics.concurrency.is_some()
        || instruction.operands.iter().any(|operand| {
            matches!(
                operand.kind,
                OperandKind::RegisterPair(_) | OperandKind::SavedRegListWithStackAdj { .. }
            )
        })
    {
        return InstructionPolicyFamily::SystemOrMultiRegister;
    }
    if instruction.operands.iter().any(|operand| {
        matches!(&operand.kind, OperandKind::Register(register) if register.bank == RegisterBank::Integer)
    }) {
        return InstructionPolicyFamily::GprArithmetic;
    }
    InstructionPolicyFamily::Other
}

fn classify(
    instruction: &Instruction,
    base: ISABase,
    request: &FragmentProgramRequest,
    supported_by_request: bool,
) -> (InstructionPolicyStatus, String) {
    if !supported_by_request {
        let reason = if !instruction.isa_bases.contains(&base) {
            format!("catalog record does not apply to active XLEN {base}")
        } else {
            format!(
                "not supported by active profile {base}: primary extension `{}` and catalog-required extensions [{}] are not satisfied by enabled set [{}]",
                instruction.primary_extension_for(base),
                instruction
                    .required_extensions_for(base)
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", "),
                request
                    .enabled_extensions
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        return (InstructionPolicyStatus::ProfileUnsupported, reason);
    }

    if !matches!(&instruction.assembly_syntax, AssemblySyntax::Format(_)) {
        return (
            InstructionPolicyStatus::Unmodelled,
            "instruction uses non-format source syntax; the policy inventory cannot establish its explicit and implicit operand binding".into(),
        );
    }

    if instruction
        .operands
        .iter()
        .any(|operand| operand.kind == OperandKind::Unknown)
    {
        return (
            InstructionPolicyStatus::Unmodelled,
            "one or more operands have Unknown catalog kind; effect construction needs additional metadata".into(),
        );
    }

    if let Some(concurrency) = &instruction.semantics.concurrency {
        if matches!(
            concurrency.class,
            MemoryConcurrencyClass::StoreConditional | MemoryConcurrencyClass::CompareAndSwap
        ) {
            return (
                InstructionPolicyStatus::EventConflict,
                format!(
                    "{:?} can make the memory-write event or returned status depend on success; a constrained protocol adapter is needed for comparable event traces",
                    concurrency.class
                ),
            );
        }
        if concurrency.class == MemoryConcurrencyClass::CacheBlockOperation {
            let reason = if request.execution_profile.admits_cmo() {
                "cache-block effect needs a complete aligned block, a legal CMO operation, and ownership of every byte in the runtime block footprint".to_string()
            } else {
                "cache-block effect needs an admitted CMO execution profile with a known block size, legal operation, and ownership of the complete runtime block footprint".to_string()
            };
            return (InstructionPolicyStatus::CapsuleRequired, reason);
        }
    }

    if instruction
        .semantics
        .result_contracts
        .values()
        .any(|contract| {
            contract.uniqueness.classification
                == InstructionResultUniquenessClass::ArchitecturallyVariable
        })
    {
        return (
            InstructionPolicyStatus::EventConflict,
            "catalog result contract permits architecturally variable output for this unconstrained form".into(),
        );
    }

    if instruction.semantics.csr.is_some()
        || instruction.semantics.control_flow.is_some()
        || instruction.uses_floating_point_registers()
        || instruction.uses_vector_registers()
        || instruction
            .operands
            .iter()
            .any(|operand| matches!(operand.kind, OperandKind::Csr(_)))
    {
        return (
            InstructionPolicyStatus::EnvControlled,
            "instruction reads or changes control flow, CSR, floating-point, or vector state; the matching architectural environment and restoration must be established".into(),
        );
    }

    if instruction.memory_access.is_some() || instruction.semantics.concurrency.is_some() {
        return (
            InstructionPolicyStatus::CapsuleRequired,
            "memory/concurrency effects need a local address, byte-range, ownership, and ordering contract".into(),
        );
    }

    let destinations = instruction
        .operands
        .iter()
        .filter(|operand| operand.usage(instruction) == OperandUsage::Destination)
        .collect::<Vec<_>>();
    if destinations.is_empty() {
        return (
            InstructionPolicyStatus::Unmodelled,
            "no typed destination or other supported effect contract identifies the architectural result of this instruction".into(),
        );
    }
    let destination_contracts_complete = destinations.iter().all(|operand| {
        instruction
            .semantics
            .result_contracts
            .get(operand.name.as_str())
            .is_some_and(|contract| {
                let dataflow_status = instruction
                    .semantics
                    .result_dataflow
                    .get(operand.name.as_str());
                (dataflow_status == Some(&InstructionResultDataflowStatus::Analyzed)
                    || (dataflow_status == Some(&InstructionResultDataflowStatus::Unsupported)
                        && contract.evidence
                            == Some(InstructionResultContractEvidence::ReviewedInstructionProfile)))
                    && contract.is_complete()
                    && contract.uniqueness.is_normatively_supported()
            })
    });
    if !destination_contracts_complete {
        return (
            InstructionPolicyStatus::Unmodelled,
            "at least one destination lacks a complete, normatively supported result contract in the checked-in metadata".into(),
        );
    }

    let conditional = instruction
        .semantics
        .result_contracts
        .values()
        .any(|contract| {
            contract.uniqueness.classification
                == InstructionResultUniquenessClass::ConditionallyUnique
        });
    let restricted = instruction.operands.iter().any(|operand| {
        operand
            .restrictions_for(base)
            .is_some_and(|restriction| restriction.has_explicit_constraints())
    });
    if conditional || restricted {
        return (
            InstructionPolicyStatus::DomainRestricted,
            if conditional {
                "result uniqueness metadata lists conditions that the generated input domain must satisfy".into()
            } else {
                "one or more operands carry catalog restrictions that the generator must honor"
                    .into()
            },
        );
    }

    (
        InstructionPolicyStatus::Direct,
        "available operand and result metadata supports ordinary validated dataflow use; emitted effects still require per-instance validation".into(),
    )
}
