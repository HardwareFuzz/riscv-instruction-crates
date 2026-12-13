//! Shared semantic model between the Unified DB parser and code generator.
//!
//! The schema is the workspace's single source of truth for normalized
//! instruction meaning. It deliberately sits between upstream YAML and the
//! generated runtime API:
//!
//! ```text
//! Unified DB YAML -> parser/fixer -> schema JSON -> proc-macro codegen -> runtime API
//! ```
//!
//! # Instruction model
//!
//! [`Instruction`] records the mnemonic, primary extension, supported ISA
//! bases, required extensions, operands, assembly presentation, memory access
//! and higher-level execution semantics. [`Operand`] separates four concerns
//! that must not be reconstructed from a field name downstream:
//!
//! - [`OperandKind`] identifies the encoded value family.
//! - [`OperandUsage`] records read/write and semantic role.
//! - [`OperandPresentation`] controls the assembly-facing form.
//! - [`OperandRestriction`] describes the legal value domain.
//!
//! # Extension model
//!
//! [`ExtensionCatalog`] preserves the exact upstream revision and the
//! satisfiable requirement branches for each extension. Requirements use
//! disjunctive branches of `all_of` and `none_of`, which can represent
//! conditional dependencies and incompatibilities without silently computing a
//! caller-visible closure.
//!
//! # Behavioral semantics
//!
//! Memory footprints, CSR access, control flow, floating-point formats, vector
//! register roles and concurrency classes are serialized explicitly. Helper
//! methods on [`Instruction`] and [`Operand`] are the canonical interpretation
//! layer used by both code generation and runtime planning.
//!
//! # Stability
//!
//! The checked-in JSON assets are a build boundary and a reproducibility
//! artifact. Types derive Serde traits so parser output, macro input, scanners
//! and external analysis tools can share the same data without parallel models.
#![deny(rustdoc::broken_intra_doc_links)]

use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt::Display,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
/// Dynamic RISC-V extension name preserved exactly as catalog data.
pub struct ISAExtension(String);

impl ISAExtension {
    /// Construct an extension identifier.
    pub fn new<S: Into<String>>(value: S) -> Self {
        Self(value.into())
    }

    /// Borrow the canonical spelling.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for ISAExtension {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
/// Base integer ISA to which a catalog record applies.
pub enum ISABase {
    /// RV32 base.
    RV32,
    /// RV64 base.
    RV64,
}

impl Display for ISABase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ISABase::RV32 => write!(f, "RV32"),
            ISABase::RV64 => write!(f, "RV64"),
        }
    }
}

/// Exact upstream revision used to generate the checked-in ISA data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnifiedDbSource {
    /// Upstream repository URL.
    pub repository: String,
    /// Upstream branch name.
    pub branch: String,
    /// Exact Git commit used for generation.
    pub commit: String,
}

/// One satisfiable branch of an extension requirement expression.
///
/// Every name in `all_of` must be present and every name in `none_of` must be
/// absent. An extension is valid when at least one of its branches is valid.
/// This DNF representation preserves Unified DB's `allOf`/`anyOf`/`oneOf`,
/// conditional, XLEN-dependent, and incompatibility relationships without
/// silently adding extensions to the caller's selection.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub struct ExtensionRequirementBranch {
    /// Extensions that must all be present.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub all_of: Vec<ISAExtension>,
    /// Extensions that must all be absent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub none_of: Vec<ISAExtension>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Version, applicability and requirements for one extension.
pub struct ExtensionMetadata {
    pub name: ISAExtension,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    pub supported_bases: Vec<ISABase>,
    pub requirements: BTreeMap<ISABase, Vec<ExtensionRequirementBranch>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Complete extension relationship model and its source revision.
pub struct ExtensionCatalog {
    pub source: UnifiedDbSource,
    pub extensions: Vec<ExtensionMetadata>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
/// A primary extension interpreted for one ISA base.
pub struct ISAModule {
    pub base: ISABase,
    pub extension: ISAExtension,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
/// Semantic family of an encoded instruction operand.
pub enum OperandKind {
    /// Parser has not yet assigned semantics; invalid in final generated assets.
    #[default]
    Unknown,
    Register(RegisterSpec),
    Immediate(ImmediateSpec),
    Csr(CsrSpec),
    RoundMode,
    FenceMode,
    FliConstant,
    SavedRegListWithStackAdj {
        xlen_dependent: bool,
    },
    RegisterPair(RegisterPairSpec),
}

fn bool_is_false(value: &bool) -> bool {
    !*value
}

fn u16_is_zero(value: &u16) -> bool {
    *value == 0
}

impl Display for OperandKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OperandKind::Unknown => write!(f, "Unknown"),
            OperandKind::Register(spec) => write!(f, "{} Register", spec.bank),
            OperandKind::Immediate(spec) => write!(f, "{} Immediate", spec.kind),
            OperandKind::Csr(_) => write!(f, "CSR"),
            OperandKind::RoundMode => write!(f, "Round Mode"),
            OperandKind::FenceMode => write!(f, "Fence Mode"),
            OperandKind::FliConstant => write!(f, "FLI Constant"),
            OperandKind::SavedRegListWithStackAdj { .. } => {
                write!(f, "Saved Register List With Stack Adjustment")
            }
            OperandKind::RegisterPair(spec) => write!(f, "{} Register Pair", spec.bank),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Register operand's architectural bank.
pub struct RegisterSpec {
    pub bank: RegisterBank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Architectural register bank in schema space.
pub enum RegisterBank {
    Integer,
    FloatingPoint,
    Vector,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Width convention used by a register field.
pub enum RegisterEncoding {
    Standard,
    Compressed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Semantic role that selects a runtime register profile.
pub enum RegisterRole {
    Plain,
    MemoryBase,
    SavedAlias,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Fully resolved register bank, encoding and role.
pub struct RegisterSemantics {
    pub bank: RegisterBank,
    pub encoding: RegisterEncoding,
    pub role: RegisterRole,
}

impl Display for RegisterBank {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RegisterBank::Integer => write!(f, "Integer"),
            RegisterBank::FloatingPoint => write!(f, "Floating Point"),
            RegisterBank::Vector => write!(f, "Vector"),
        }
    }
}

impl RegisterEncoding {
    pub fn from_bit_length(bank: RegisterBank, bit_length: u8) -> Self {
        match bank {
            RegisterBank::Integer | RegisterBank::FloatingPoint => match bit_length {
                3 => RegisterEncoding::Compressed,
                5 => RegisterEncoding::Standard,
                _ => panic!(
                    "unsupported register bit length {} for {:?} register",
                    bit_length, bank
                ),
            },
            RegisterBank::Vector => RegisterEncoding::Standard,
        }
    }
}

impl RegisterBank {
    pub fn runtime_plain_type_name(self, encoding: RegisterEncoding) -> &'static str {
        match (self, encoding) {
            (RegisterBank::Integer, RegisterEncoding::Standard) => "IntegerRegister",
            (RegisterBank::Integer, RegisterEncoding::Compressed) => "CompressedIntegerRegister",
            (RegisterBank::FloatingPoint, RegisterEncoding::Standard) => "FloatingPointRegister",
            (RegisterBank::FloatingPoint, RegisterEncoding::Compressed) => {
                "CompressedFloatingPointRegister"
            }
            (RegisterBank::Vector, _) => "VectorRegister",
        }
    }

    pub fn runtime_display_format(self, _encoding: RegisterEncoding) -> &'static str {
        match self {
            RegisterBank::Integer => "x{}",
            RegisterBank::FloatingPoint => "f{}",
            RegisterBank::Vector => "v{}",
        }
    }

    pub fn runtime_type_label(self, encoding: RegisterEncoding) -> &'static str {
        match (self, encoding) {
            (RegisterBank::Integer, RegisterEncoding::Standard) => "Integer register",
            (RegisterBank::Integer, RegisterEncoding::Compressed) => "Compressed integer register",
            (RegisterBank::FloatingPoint, RegisterEncoding::Standard) => "Floating point register",
            (RegisterBank::FloatingPoint, RegisterEncoding::Compressed) => {
                "Compressed floating point register"
            }
            (RegisterBank::Vector, _) => "Vector register",
        }
    }

    pub fn restricted_random_domain(self, use_memory_register_range: bool) -> &'static str {
        if use_memory_register_range {
            return "memory_register";
        }

        match self {
            RegisterBank::Integer => "integer_register",
            RegisterBank::FloatingPoint => "floating_point_register",
            RegisterBank::Vector => "vector_register",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Immediate operand's normalized family.
pub struct ImmediateSpec {
    pub kind: ImmediateKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Runtime immediate family selected by code generation.
pub enum ImmediateKind {
    Signed,
    Unsigned,
    ShiftAmount,
    CompressedSigned,
    CompressedUnsigned,
    LinearBranch,
    LinearCompressedBranch,
    LinearJalr,
    VectorSigned,
    VectorUnsigned,
    Float16,
    Float32,
    Float64,
    Float128,
}

impl Display for ImmediateKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImmediateKind::Signed => write!(f, "Signed"),
            ImmediateKind::Unsigned => write!(f, "Unsigned"),
            ImmediateKind::ShiftAmount => write!(f, "Shift Amount"),
            ImmediateKind::CompressedSigned => write!(f, "Compressed Signed"),
            ImmediateKind::CompressedUnsigned => write!(f, "Compressed Unsigned"),
            ImmediateKind::LinearBranch => write!(f, "Linear Branch"),
            ImmediateKind::LinearCompressedBranch => write!(f, "Linear Compressed Branch"),
            ImmediateKind::LinearJalr => write!(f, "Linear JALR"),
            ImmediateKind::VectorSigned => write!(f, "Vector Signed"),
            ImmediateKind::VectorUnsigned => write!(f, "Vector Unsigned"),
            ImmediateKind::Float16 => write!(f, "Float16"),
            ImmediateKind::Float32 => write!(f, "Float32"),
            ImmediateKind::Float64 => write!(f, "Float64"),
            ImmediateKind::Float128 => write!(f, "Float128"),
        }
    }
}

impl ImmediateKind {
    pub fn is_restricted_runtime_family(self) -> bool {
        matches!(
            self,
            ImmediateKind::Signed
                | ImmediateKind::Unsigned
                | ImmediateKind::ShiftAmount
                | ImmediateKind::CompressedSigned
                | ImmediateKind::CompressedUnsigned
                | ImmediateKind::LinearBranch
                | ImmediateKind::LinearCompressedBranch
                | ImmediateKind::LinearJalr
                | ImmediateKind::VectorSigned
                | ImmediateKind::VectorUnsigned
        )
    }

    pub fn is_unsigned(self) -> bool {
        matches!(
            self,
            ImmediateKind::Unsigned
                | ImmediateKind::ShiftAmount
                | ImmediateKind::CompressedUnsigned
                | ImmediateKind::VectorUnsigned
        )
    }

    pub fn supports_inline_boolean_value(self) -> bool {
        matches!(
            self,
            ImmediateKind::Unsigned | ImmediateKind::VectorUnsigned
        )
    }

    pub fn runtime_base_type_name(self) -> &'static str {
        match self {
            ImmediateKind::Signed => "Immediate",
            ImmediateKind::Unsigned => "UImmediate",
            ImmediateKind::ShiftAmount => "ShiftAmount",
            ImmediateKind::CompressedSigned => "CompressedImmediate",
            ImmediateKind::CompressedUnsigned => "CompressedUImmediate",
            ImmediateKind::LinearBranch => "LinearBranchImmediate",
            ImmediateKind::LinearCompressedBranch => "LinearCompressedBranchImmediate",
            ImmediateKind::LinearJalr => "LinearJalrImmediate",
            ImmediateKind::VectorSigned => "VectorImmediate",
            ImmediateKind::VectorUnsigned => "VectorUImmediate",
            ImmediateKind::Float16 => "FloatImmediate16",
            ImmediateKind::Float32 => "FloatImmediate32",
            ImmediateKind::Float64 => "FloatImmediate64",
            ImmediateKind::Float128 => "FloatImmediate128",
        }
    }

    pub fn restricted_runtime_base_type_name(self, operand_name: &str) -> &'static str {
        match (self, operand_name) {
            (ImmediateKind::Signed, "nzimm") => "NZImmediate",
            _ => self.runtime_base_type_name(),
        }
    }

    pub fn sampler_function_name(self) -> Option<&'static str> {
        match self {
            ImmediateKind::Unsigned => Some("sample_unsigned_value"),
            ImmediateKind::ShiftAmount => Some("sample_shamt_value"),
            ImmediateKind::CompressedUnsigned => Some("sample_compressed_unsigned_immediate"),
            ImmediateKind::VectorUnsigned => Some("sample_vector_unsigned_immediate"),
            ImmediateKind::Signed => Some("sample_signed_value"),
            ImmediateKind::CompressedSigned => Some("sample_compressed_signed_immediate"),
            ImmediateKind::VectorSigned => Some("sample_vector_signed_immediate"),
            ImmediateKind::LinearBranch
            | ImmediateKind::LinearCompressedBranch
            | ImmediateKind::LinearJalr
            | ImmediateKind::Float16
            | ImmediateKind::Float32
            | ImmediateKind::Float64
            | ImmediateKind::Float128 => None,
        }
    }

    pub fn fixed_value(self) -> Option<i32> {
        match self {
            ImmediateKind::LinearBranch => Some(8),
            ImmediateKind::LinearCompressedBranch => Some(6),
            ImmediateKind::LinearJalr => Some(0),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
/// Marker for a typed CSR-name operand.
pub struct CsrSpec;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Two-register aggregate and its distinctness requirement.
pub struct RegisterPairSpec {
    pub bank: RegisterBank,
    pub distinct: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
/// Explicit arithmetic restrictions on an operand value.
pub struct OperandRestriction {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multiple_of: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_max: Option<(i64, i64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forbidden_values: Vec<i64>,
    #[serde(default)]
    pub odd_only: bool,
}

impl OperandRestriction {
    pub fn has_explicit_constraints(&self) -> bool {
        self.multiple_of.is_some()
            || self.min_max.is_some()
            || !self.forbidden_values.is_empty()
            || self.odd_only
    }
}

/// Compatibility alias for [`OperandRestriction`].
pub type OperandConstraints = OperandRestriction;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// One normalized named operand and its per-ISA encoding constraints.
pub struct Operand {
    pub name: String,
    #[serde(default)]
    pub kind: OperandKind,
    pub bit_lengths: HashMap<ISABase, u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restrictions: Option<OperandRestriction>,
    /// Per-ISA restriction overrides. When present for a given ISA base, takes precedence over
    /// the shared `restrictions` field. `None` values explicitly indicate "no restriction" for
    /// that ISA base (overriding any shared restriction).
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub per_isa_restrictions: HashMap<ISABase, Option<OperandRestriction>>,
}

impl Operand {
    /// Return the restriction that applies for a specific ISA base.
    /// `per_isa_restrictions` overrides the shared `restrictions` when an entry is present.
    pub fn restrictions_for(&self, isa_base: ISABase) -> Option<&OperandRestriction> {
        if let Some(override_val) = self.per_isa_restrictions.get(&isa_base) {
            return override_val.as_ref();
        }
        self.restrictions.as_ref()
    }

    pub fn bit_length_for(&self, isa_base: ISABase) -> u8 {
        *self.bit_lengths.get(&isa_base).unwrap_or_else(|| {
            panic!(
                "operand '{}' does not define a bit length for ISA base '{}'",
                self.name, isa_base
            )
        })
    }

    pub fn register_semantics(
        &self,
        isa_base: ISABase,
        instruction: &Instruction,
    ) -> Option<RegisterSemantics> {
        let OperandKind::Register(spec) = self.kind else {
            return None;
        };

        let role = if instruction.is_memory_base_operand(&self.name) {
            RegisterRole::MemoryBase
        } else if spec.bank == RegisterBank::Integer && self.prefers_abi_aliases() {
            RegisterRole::SavedAlias
        } else {
            RegisterRole::Plain
        };

        Some(RegisterSemantics {
            bank: spec.bank,
            encoding: RegisterEncoding::from_bit_length(spec.bank, self.bit_length_for(isa_base)),
            role,
        })
    }

    pub fn runtime_immediate_kind(&self, instruction: &Instruction) -> Option<ImmediateKind> {
        let OperandKind::Immediate(spec) = self.kind else {
            return None;
        };

        if instruction.pc_relative_target_immediate_name() == Some(self.name.as_str()) {
            return Some(if instruction.name.starts_with("c.") {
                ImmediateKind::LinearCompressedBranch
            } else {
                ImmediateKind::LinearBranch
            });
        }

        if instruction.pc_relative_target_operand_name().is_some() && self.name == "imm" {
            return Some(ImmediateKind::LinearJalr);
        }

        Some(match spec.kind {
            ImmediateKind::Signed
                if instruction.uses_vector_registers()
                    && !instruction.is_memory_offset_operand(&self.name) =>
            {
                ImmediateKind::VectorSigned
            }
            ImmediateKind::Unsigned
                if instruction.uses_vector_registers()
                    && !instruction.is_memory_offset_operand(&self.name) =>
            {
                ImmediateKind::VectorUnsigned
            }
            other => other,
        })
    }

    pub fn usage(&self, instruction: &Instruction) -> OperandUsage {
        if instruction.is_memory_base_operand(&self.name) {
            return OperandUsage::MemoryBase;
        }
        if instruction.is_memory_offset_operand(&self.name) {
            return OperandUsage::MemoryOffset;
        }

        match self.kind {
            OperandKind::Csr(_) => OperandUsage::CsrAddress,
            OperandKind::SavedRegListWithStackAdj { .. } | OperandKind::RegisterPair(_) => {
                OperandUsage::Aggregate
            }
            _ if is_destination_operand_name(&self.name) => OperandUsage::Destination,
            _ if is_source_operand_name(&self.name) => OperandUsage::Source,
            _ => OperandUsage::SyntaxOnly,
        }
    }

    pub fn presentation(&self) -> OperandPresentation {
        if self.prefers_abi_aliases() {
            OperandPresentation::AbiAliasPreferred
        } else {
            OperandPresentation::PhysicalName
        }
    }

    /// Some 1-bit unsigned immediates are emitted as plain `bool` in the final model.
    pub fn uses_inline_boolean_value(&self, instruction: &Instruction) -> bool {
        self.runtime_immediate_kind(instruction)
            .is_some_and(ImmediateKind::supports_inline_boolean_value)
            && self.bit_lengths.values().all(|bit_length| *bit_length == 1)
            && !self
                .restrictions
                .as_ref()
                .is_some_and(OperandRestriction::has_explicit_constraints)
            && !self.per_isa_restrictions.values().any(|restriction| {
                restriction
                    .as_ref()
                    .is_some_and(OperandRestriction::has_explicit_constraints)
            })
    }

    pub fn supports_numeric_mutation(&self, instruction: &Instruction) -> bool {
        match self.kind {
            OperandKind::Unknown => panic!("operand '{}' still has unknown kind", self.name),
            OperandKind::Register(_) | OperandKind::RegisterPair(_) => false,
            OperandKind::Immediate(_) => self.runtime_immediate_kind(instruction).is_some(),
            OperandKind::Csr(_)
            | OperandKind::RoundMode
            | OperandKind::FenceMode
            | OperandKind::FliConstant
            | OperandKind::SavedRegListWithStackAdj { .. } => true,
        }
    }

    pub fn prefers_abi_aliases(&self) -> bool {
        matches!(
            self.kind,
            OperandKind::SavedRegListWithStackAdj { .. } | OperandKind::RegisterPair(_)
        ) || matches!(self.name.as_str(), "r1s" | "r2s")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Read/write or execution role of an operand within its instruction.
pub enum OperandUsage {
    Destination,
    Source,
    MemoryBase,
    MemoryOffset,
    CsrAddress,
    Aggregate,
    SyntaxOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Preferred assembly-facing representation of an operand.
pub enum OperandPresentation {
    PhysicalName,
    AbiAliasPreferred,
    Custom(String),
}

/// Exact instruction-encoding metadata normalized from Unified DB's
/// `encoding.match` field. The source pattern is kept losslessly; consumers
/// may derive a mask by treating `0`/`1` as fixed bits and `-` as variable.
/// Per-XLEN source encodings remain separate instead of selecting one during
/// catalog generation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InstructionEncodingMetadata {
    Shared {
        form: InstructionEncodingForm,
    },
    PerIsa {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rv32: Option<InstructionEncodingForm>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rv64: Option<InstructionEncodingForm>,
    },
}

impl InstructionEncodingMetadata {
    /// Return the source encoding form for one XLEN when the upstream record
    /// defines it. No fallback between XLEN-specific forms is inferred.
    pub fn form_for(&self, base: ISABase) -> Option<&InstructionEncodingForm> {
        match (self, base) {
            (Self::Shared { form }, _) => Some(form),
            (Self::PerIsa { rv32, .. }, ISABase::RV32) => rv32.as_ref(),
            (Self::PerIsa { rv64, .. }, ISABase::RV64) => rv64.as_ref(),
        }
    }
}

/// One upstream match pattern and the source variable names/locations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionEncodingForm {
    pub match_pattern: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variables: Option<Vec<InstructionEncodingVariable>>,
}

/// A variable bit-field named by Unified DB. `alias` is retained only when
/// Unified DB explicitly supplies it; no alias relationship is inferred from
/// the operand spelling.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionEncodingVariable {
    pub name: String,
    pub location: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
}

/// One upstream pseudoinstruction mapping associated with an instruction.
/// The condition and target assembly are copied verbatim from Unified DB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPseudoinstruction {
    pub condition: String,
    pub target_assembly: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Complete normalized instruction record consumed by code generation.
pub struct Instruction {
    pub name: String,
    pub extension: ISAExtension,
    pub isa_bases: Vec<ISABase>,
    /// Per-ISA-base primary extensions for instructions whose ownership differs
    /// between RV32 and RV64 (e.g. `ld`/`sd` are `Zilsd` on RV32 and `I` on
    /// RV64).  When empty, `extension` is the primary on every base.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub per_base_primary_extensions: BTreeMap<ISABase, ISAExtension>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub required_extensions: BTreeMap<ISABase, Vec<ISAExtension>>,
    pub operands: Vec<Operand>,
    pub assembly_syntax: AssemblySyntax,
    /// Exact source encoding metadata where present. This field is optional so
    /// previously generated instruction assets remain deserializable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding: Option<InstructionEncodingMetadata>,
    /// Upstream pseudoinstruction mappings (assembler aliases) verbatim.
    /// Older normalized assets deserialize to an empty list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pseudoinstructions: Vec<InstructionPseudoinstruction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_access: Option<MemoryAddressInfo>,
    #[serde(default, skip_serializing_if = "InstructionSemantics::is_empty")]
    pub semantics: InstructionSemantics,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
/// Reduced projection consumed when generating setup/observation hints.
pub struct InstructionSequenceSemantics {
    pub memory_base_operand: Option<String>,
    pub memory_base_fixed: Option<String>,
    pub writable_csr_operand: Option<String>,
    pub csr_source_register_operand: Option<String>,
    pub pc_relative_target_operand: Option<String>,
    pub pc_relative_target_fixed: Option<String>,
    pub control_flow_link_operand: Option<String>,
    pub control_flow_link_fixed: Option<String>,
    pub touches_floating_point: bool,
    pub floating_point_operand_formats: BTreeMap<String, FloatingPointOperandFormat>,
}

/// Architectural format carried by a scalar floating-point register operand.
///
/// `VectorSew` is used by vector-scalar instructions whose `f` register operand is interpreted
/// according to the active vector SEW rather than a fixed mnemonic suffix. BFloat16 remains a
/// distinct format even though it has the same storage width as Binary16.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FloatingPointOperandFormat {
    Binary16,
    BFloat16,
    Binary32,
    Binary64,
    Binary128,
    VectorSew,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
/// High-level behaviors that cannot be recovered safely from assembly syntax.
pub struct InstructionSemantics {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub csr: Option<InstructionCsrSemantics>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control_flow: Option<InstructionControlFlowSemantics>,
    /// Structured memory/concurrency behavior used by atomic, ordering, cache,
    /// translation, and wait-family generators.  This is intentionally kept
    /// separate from `memory_access`: an instruction can order or wait without
    /// directly carrying a scalar memory footprint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concurrency: Option<InstructionConcurrencySemantics>,
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub touches_floating_point: bool,
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub touches_vector_registers: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub floating_point_operand_formats: BTreeMap<String, FloatingPointOperandFormat>,
    /// Input-dependence contract for each named architectural register result.
    /// This metadata never stores or predicts a numeric result. Consumers that
    /// need a portable output must find a complete entry for every output
    /// operand and prove that each declared dependency is stable under the
    /// selected execution contract. Missing entries fail closed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub result_contracts: BTreeMap<String, InstructionResultContract>,
    /// Audit status for each integer register result analyzed from a nonempty
    /// Unified DB operation body. An Unsupported entry can carry a separate,
    /// explicitly reviewed result contract when a sourced instruction profile
    /// establishes the source shape without parsing a loop-shaped operation.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub result_dataflow: BTreeMap<String, InstructionResultDataflowStatus>,
}

impl InstructionSemantics {
    pub fn is_empty(&self) -> bool {
        self.csr.is_none()
            && self.control_flow.is_none()
            && self.concurrency.is_none()
            && !self.touches_floating_point
            && !self.touches_vector_registers
            && self.floating_point_operand_formats.is_empty()
            && self.result_contracts.is_empty()
            && self.result_dataflow.is_empty()
    }
}

/// Complete dependency contract for one named architectural register result.
///
/// This contract describes where the value comes from and whether every
/// result bit is architecturally defined. It is deliberately not an expected
/// value or an instruction evaluator. Consumers must reject an absent
/// contract, an empty dependency set, or a result with unspecified bits when
/// they require a uniquely defined output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct InstructionResultContract {
    /// Architectural inputs that can affect this output.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub dependencies: BTreeSet<InstructionResultDependency>,
    /// Exact normalized assembly operands read by the output dataflow.
    /// `reads_destination` records an implicit read of the result operand
    /// separately, so consumers do not need to infer compressed read-modify-
    /// write behavior from the mnemonic.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub source_operands: BTreeSet<String>,
    /// Exact bit widths of `read_memory` calls that contribute to this
    /// result. Strict scalar loads require one width matching the typed
    /// memory footprint before their bytes can be certified initialized.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub memory_read_widths_bits: BTreeSet<u16>,
    /// Exact encoded operands used to form the address of each contributing
    /// memory read. Strict scalar loads compare this set with the typed
    /// address operands from `memory_access` before accepting the footprint.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub memory_read_address_operands: BTreeSet<String>,
    /// Number of syntactic memory reads in the operation body. A set of
    /// widths alone cannot distinguish one load from multiple same-width
    /// loads, so strict unique-output classification requires exactly one
    /// read for an ordinary scalar load.
    #[serde(default, skip_serializing_if = "u16_is_zero")]
    pub memory_read_count: u16,
    /// Extension/misa prerequisites whose failure path raises
    /// `IllegalInstruction` before producing this result. These are not data
    /// inputs; a generator may use the result as portable only after proving
    /// the selected execution profile satisfies every prerequisite.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub legality_extensions: BTreeSet<String>,
    /// Whether the old value of the destination register is also an input.
    /// This represents architectural read-modify-write forms whose assembly
    /// syntax names the destination only once (for example `c.addi`).
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub reads_destination: bool,
    /// Evidence that produced this contract. Missing evidence deliberately
    /// makes legacy broad `ExplicitOperands` records incomplete.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<InstructionResultContractEvidence>,
    /// Legacy parser screening result. This is not an architectural
    /// definedness claim; consumers must use `uniqueness` below.
    #[serde(default)]
    pub definedness: InstructionResultDefinedness,
    /// Evidence from the bounded Unified DB operation screening pass. This is
    /// not normative proof and must not be used to admit a comparable result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definedness_evidence: Option<InstructionResultDefinednessEvidence>,
    /// Normative single-result classification. This is the only field that
    /// can establish architectural uniqueness for differential-test output.
    /// Operation-language analysis and description scanning populate only the
    /// legacy screening fields above and never populate this contract.
    #[serde(
        default,
        skip_serializing_if = "InstructionResultUniqueness::is_unknown"
    )]
    pub uniqueness: InstructionResultUniqueness,
}

impl InstructionResultContract {
    pub fn is_complete(&self) -> bool {
        self.evidence.is_some()
            && (self
                .dependencies
                .contains(&InstructionResultDependency::ExplicitOperands)
                == !self.source_operands.is_empty())
    }

    /// Whether this output has both a fully-defined classification and an
    /// independently sourced normative uniqueness classification.
    ///
    /// Kept under its historical name for API compatibility. The old
    /// `definedness` and `definedness_evidence` fields are screening metadata
    /// only and are intentionally ignored here.
    pub fn has_proven_definedness(&self) -> bool {
        self.uniqueness.is_normatively_supported()
    }
}

/// Borrowed, static view of one generated instruction result contract.
///
/// This is the compact form exposed by generated instruction types to sequence
/// builders. It carries the source/effect facts for a named output without
/// carrying a predicted value or requiring consumers to parse instruction
/// names. An absent result spec is represented by [`Default`] and therefore
/// remains fail-closed (`Unknown`, incomplete, and with no dependencies).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InstructionResultSpec {
    /// Normative uniqueness class for this output.
    pub uniqueness: InstructionResultUniquenessClass,
    /// Generation conditions attached to a conditional uniqueness result.
    pub requirements: &'static [InstructionResultRequirement],
    /// Architectural sources that may influence this result.
    pub dependencies: &'static [InstructionResultDependency],
    /// Named explicit assembly operands used by the output dataflow.
    pub source_operands: &'static [&'static str],
    /// Widths of memory reads that contribute to this result, in bits.
    pub memory_read_widths_bits: &'static [u16],
    /// Named operands used to form the address of contributing memory reads.
    pub memory_read_address_operands: &'static [&'static str],
    /// Number of syntactic reads contributing to this result.
    pub memory_read_count: u16,
    /// Extension guards that must be guaranteed by the selected instruction
    /// profile before this output can be used.
    pub legality_extensions: &'static [&'static str],
    /// Whether the destination's old architectural value is also an input.
    pub reads_destination: bool,
    /// Dataflow contract source. This is separate from the normative
    /// uniqueness citation and does not itself prove a unique result.
    pub contract_evidence: Option<InstructionResultContractEvidence>,
    /// Whether the serialized dependency contract passed its structural
    /// completeness check. This is not a semantic proof by itself.
    pub contract_complete: bool,
    /// Human-auditable ISA citation for the uniqueness classification.
    pub normative_reference: Option<&'static str>,
}

impl InstructionResultSpec {
    /// Whether both structural output metadata and sourced normative
    /// uniqueness are present. Callers must still establish every listed
    /// dependency and requirement for the concrete sequence.
    pub fn is_normatively_eligible(self) -> bool {
        self.contract_complete
            && self.contract_evidence.is_some()
            && !self.dependencies.is_empty()
            && self.normative_reference.is_some()
            && match self.uniqueness {
                InstructionResultUniquenessClass::NormativelyUnique => true,
                InstructionResultUniquenessClass::ConditionallyUnique => {
                    !self.requirements.is_empty()
                }
                InstructionResultUniquenessClass::ArchitecturallyVariable
                | InstructionResultUniquenessClass::Unknown => false,
            }
    }
}

/// Normative architectural uniqueness of one instruction result.
///
/// `Unknown` is the fail-closed default. The parser must not infer one of the
/// positive classes from executable operation syntax or prose heuristics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct InstructionResultUniqueness {
    /// Whether the ISA requires one result for the same architectural inputs.
    #[serde(default)]
    pub classification: InstructionResultUniquenessClass,
    /// Conditions the generator must establish before treating the result as
    /// comparable. These are generation requirements, not predicted values.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub requirements: BTreeSet<InstructionResultRequirement>,
    /// Exact normative source for a manually reviewed classification.
    /// Positive classifications without provenance are invalid and fail
    /// closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<InstructionResultNormativeProvenance>,
}

impl InstructionResultUniqueness {
    fn is_unknown(&self) -> bool {
        self.classification == InstructionResultUniquenessClass::Unknown
            && self.requirements.is_empty()
            && self.provenance.is_none()
    }

    pub fn is_normatively_supported(&self) -> bool {
        match self.classification {
            InstructionResultUniquenessClass::NormativelyUnique => self.has_normative_provenance(),
            InstructionResultUniquenessClass::ConditionallyUnique => {
                !self.requirements.is_empty() && self.has_normative_provenance()
            }
            InstructionResultUniquenessClass::ArchitecturallyVariable
            | InstructionResultUniquenessClass::Unknown => false,
        }
    }

    pub fn has_normative_provenance(&self) -> bool {
        self.provenance.as_ref().is_some_and(|provenance| {
            !provenance.specification.trim().is_empty()
                && !provenance.version.trim().is_empty()
                && !provenance.section.trim().is_empty()
        })
    }
}

/// Four-way result classification. `ArchitecturallyVariable` is reserved for
/// a sourced normative statement that permits multiple outputs; lack of proof
/// is `Unknown`, not evidence of architectural variability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum InstructionResultUniquenessClass {
    /// One result is required for the same architectural inputs, without
    /// extra execution-environment requirements beyond the declared ISA.
    NormativelyUnique,
    /// One result is required after the listed generation requirements hold.
    ConditionallyUnique,
    /// The specification permits multiple results for otherwise identical
    /// inputs in at least one relevant architectural context.
    ArchitecturallyVariable,
    /// No reviewed normative classification is available. This is the default.
    #[default]
    Unknown,
}

/// Conditions that a generation plan can validate before comparing a result.
/// Architectural input dependencies remain separately listed on the result
/// contract; these requirements describe cross-run equality assumptions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum InstructionResultRequirement {
    SameXlen,
    SameIsaExtensions,
    SameExplicitOperandValues,
    SameRelevantArchitecturalState,
    SameProgramCounter,
    SameMemoryBytes,
    /// Every memory access contributing to the result is naturally aligned
    /// for its architectural access width, avoiding implementation-permitted
    /// misaligned-access completion behavior.
    NaturallyAlignedMemoryAccess,
    StableSharedMemoryObservation,
    SameHartAndPlatformState,
    SameFloatingPointConfiguration,
    SameRoundingModeAndFpState,
    SameVectorConfiguration,
}

/// Normative source supporting a result uniqueness classification.
///
/// `specification` and `version` identify the document edition; `section` is
/// the exact chapter, clause, or anchor that defines the result behavior.
/// Optional repository/revision fields let a checked-in catalog bind this
/// citation to a reviewable source snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionResultNormativeProvenance {
    pub specification: String,
    pub version: String,
    pub section: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

/// Source used to prove a result's dependencies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InstructionResultContractEvidence {
    /// Conservative dataflow analysis of the Unified DB `operation()` body.
    UnifiedDbOperation,
    /// A typed memory/concurrency record supplies the relevant memory source.
    /// This evidence is kept distinct from operation analysis and must not
    /// overwrite a contract already extracted from `operation()`.
    TypedMemorySemantics,
    /// A narrowly reviewed ISA profile supplies complete GPR source facts for
    /// a deterministic operation whose loop-shaped Unified DB body is outside
    /// the bounded dataflow analyzer. The cited uniqueness profile and exact
    /// catalog operand shape are checked separately.
    ReviewedInstructionProfile,
}

/// Audit status of operation-based result analysis for one integer
/// destination. `Unsupported` means the bounded operation parser could not
/// prove dataflow. A separate reviewed result contract may still be present
/// for a narrowly sourced instruction profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InstructionResultDataflowStatus {
    Analyzed,
    Unsupported,
}

/// Architectural input class that can influence an instruction result.
///
/// Multiple classes may apply to one destination. For example, an atomic
/// read-modify-write result depends on explicit operands and memory contents,
/// and can also depend on the legal interleaving with other harts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum InstructionResultDependency {
    /// Explicit encoded register or immediate operand values can influence
    /// the result.
    ExplicitOperands,
    /// XLEN/MXLEN, derived from the fixed selected ISA profile. This class is
    /// not a blanket exemption for runtime configuration or implementation
    /// state.
    ExecutionConfiguration,
    /// The result comes from bytes read through the instruction's declared
    /// memory footprint. Equality requires a stable memory-region contract.
    MemoryContents,
    /// The result is derived from the current instruction address or PC.
    ProgramCounter,
    /// The result depends on an architectural state object such as a CSR.
    ArchitecturalState,
    /// The result depends on hart identity, implementation configuration, or
    /// another platform-provided value.
    HartOrPlatformState,
    /// The result observes memory or a reservation state that another hart can
    /// change under a legal execution interleaving.
    ConcurrentState,
}

/// Legacy operation-screening status. This field is not normative result
/// definedness and must never be used to admit a differential-test oracle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum InstructionResultDefinedness {
    /// A bounded operation-body screening pass found no unsupported result
    /// forms. This says nothing by itself about normative uniqueness.
    FullyDefined,
    /// Screening could not establish totality or single-valued behavior.
    #[default]
    MayBeUnspecified,
}

/// Evidence for a parser screening pass only. Neither variant proves that the
/// ISA requires a unique result; normative classification lives in
/// [`InstructionResultUniqueness`] and requires cited provenance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InstructionResultDefinednessEvidence {
    /// A parser pass accepted the operation body as a bounded subset and did
    /// not detect a small set of alternate-result phrases. Screening only.
    UnifiedDbDeterministicOperationSubset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
/// Concurrency-relevant architectural family of an instruction.
pub enum MemoryConcurrencyClass {
    PlainLoad,
    PlainStore,
    AtomicRmw,
    CompareAndSwap,
    LoadReserved,
    StoreConditional,
    AcquireLoad,
    ReleaseStore,
    ReservationWait,
    MemoryFence,
    InstructionFetchFence,
    TranslationFence,
    CacheBlockOperation,
    PrefetchHint,
    NonTemporalHint,
    ShadowStackAtomic,
    ShadowStackLoad,
    ShadowStackStore,
    StackFrameLoad,
    StackFrameStore,
    TableJumpRead,
    ProcessorWait,
    SpinLoopHint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
/// Arithmetic transition performed by an atomic instruction.
pub enum AtomicOperationKind {
    Swap,
    Add,
    Xor,
    And,
    Or,
    SignedMin,
    SignedMax,
    UnsignedMin,
    UnsignedMax,
    CompareAndSwap,
    LoadReserved,
    StoreConditional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
/// Acquire/release ordering encoded by an atomic access.
pub enum MemoryOrdering {
    Relaxed,
    Acquire,
    Release,
    AcquireRelease,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
/// Interpretation of the architectural destination after an atomic operation.
pub enum AtomicResultSemantics {
    RawAccessWidth,
    SignExtendAccessWidth,
    RegisterPair,
    StoreConditionalStatus,
    Discarded,
}

/// Operand roles and architectural behavior shared by a complete instruction
/// family.  Register spans are expressed per XLEN because AMOCAS.D is a pair
/// on RV32 but a scalar register on RV64, while AMOCAS.Q is a pair on RV64.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionConcurrencySemantics {
    pub class: MemoryConcurrencyClass,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub atomic_operation: Option<AtomicOperationKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_width_bytes: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed_ordering: Option<MemoryOrdering>,
    /// Dynamic aq/rl fields, used by catalog entries such as SSAMOSWAP that
    /// retain ordering bits as typed operands instead of separate mnemonics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aq_operand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rl_operand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address_operand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_operand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compare_operand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement_operand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_operand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_operand: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub register_spans: BTreeMap<ISABase, BTreeMap<String, u8>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub result_semantics: BTreeMap<ISABase, AtomicResultSemantics>,
    /// Failed AMOCAS operations retain acquire ordering when requested but do
    /// not have release semantics even if `rl` is encoded.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub release_on_success_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
/// CSR address/source and read/write behavior for one instruction.
pub struct InstructionCsrSemantics {
    pub address_operand: String,
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub reads: bool,
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub writes: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_register_operand: Option<String>,
}

/// Architectural update performed by a Zicsr instruction.
///
/// Swap forms always attempt a write. Set/clear forms suppress the write when
/// their register or immediate source is zero and can therefore legally target
/// read-only CSRs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsrWriteKind {
    Swap,
    SetBits,
    ClearBits,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
/// Direct/indirect target and link-register behavior for one instruction.
pub struct InstructionControlFlowSemantics {
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub jumps: bool,
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub branches: bool,
    /// PC-relative immediate operand used as the direct branch/jump target.
    /// The operand is an encoded displacement, not an absolute address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_immediate_operand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_register_operand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_fixed_register: Option<String>,
    /// Explicit destination operand receiving the architectural return address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_register_operand: Option<String>,
    /// Architecturally fixed return-address destination, such as `x0` for C.JR
    /// or `x1` for C.JALR.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_fixed_register: Option<String>,
}

impl RegisterSemantics {
    pub fn plain_runtime_type_name(self) -> &'static str {
        self.bank.runtime_plain_type_name(self.encoding)
    }

    pub fn runtime_display_format(self) -> &'static str {
        self.bank.runtime_display_format(self.encoding)
    }

    pub fn runtime_type_label(self) -> &'static str {
        self.bank.runtime_type_label(self.encoding)
    }

    pub fn preferred_alias_type_name(self, has_constraints: bool) -> Option<&'static str> {
        match (self.role, self.encoding, has_constraints) {
            (RegisterRole::MemoryBase, RegisterEncoding::Standard, false) => {
                Some("BaseAddressRegister")
            }
            (RegisterRole::MemoryBase, RegisterEncoding::Compressed, false) => {
                Some("CompressedBaseAddressRegister")
            }
            (RegisterRole::SavedAlias, RegisterEncoding::Standard, _) => {
                Some("SavedIntegerRegister")
            }
            (RegisterRole::SavedAlias, RegisterEncoding::Compressed, _) => {
                Some("CompressedSavedIntegerRegister")
            }
            _ => None,
        }
    }
}

impl Instruction {
    pub fn normalized_signature(&self) -> Self {
        let mut normalized = self.clone();
        normalized.isa_bases.clear();
        // Per-XLEN ownership is meaningless once bases are cleared; drop it so
        // a normalized signature compares as a base-agnostic identity.
        normalized.per_base_primary_extensions.clear();
        normalized
    }

    pub fn requires_xlen_specific_variant(&self) -> bool {
        let has_xlen_dependent_operand = self.operands.iter().any(|operand| {
            matches!(
                operand.kind,
                OperandKind::SavedRegListWithStackAdj {
                    xlen_dependent: true,
                }
            )
        });
        let has_isa_dependent_restrictions = self.operands.iter().any(|operand| {
            !operand.per_isa_restrictions.is_empty()
                && operand.restrictions_for(ISABase::RV32)
                    != operand.restrictions_for(ISABase::RV64)
        });
        has_xlen_dependent_operand || has_isa_dependent_restrictions
    }

    pub fn required_extensions_for(&self, isa_base: ISABase) -> &[ISAExtension] {
        self.required_extensions
            .get(&isa_base)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// The primary extension that owns this instruction on the given ISA base.
    ///
    /// Most instructions have a single primary (`extension`) on every base; a
    /// few per-XLEN instructions override ownership per base (e.g. `ld` is
    /// `Zilsd` on RV32 and `I` on RV64).
    pub fn primary_extension_for(&self, isa_base: ISABase) -> &ISAExtension {
        self.per_base_primary_extensions
            .get(&isa_base)
            .unwrap_or(&self.extension)
    }

    pub fn is_memory_base_operand(&self, operand_name: &str) -> bool {
        self.memory_access
            .as_ref()
            .and_then(|memory_access| memory_access.base_register_operand.as_deref())
            == Some(operand_name)
    }

    pub fn is_memory_offset_operand(&self, operand_name: &str) -> bool {
        self.memory_access
            .as_ref()
            .and_then(|memory_access| memory_access.offset_operand.as_deref())
            == Some(operand_name)
    }

    pub fn memory_base_operand_name(&self) -> Option<&str> {
        self.memory_access
            .as_ref()
            .and_then(|memory_access| memory_access.base_register_operand.as_deref())
    }

    pub fn memory_base_fixed_register(&self) -> Option<&str> {
        self.memory_access
            .as_ref()
            .and_then(|memory_access| memory_access.base_register_fixed.as_deref())
    }

    pub fn writable_csr_operand_name(&self) -> Option<&str> {
        self.semantics
            .csr
            .as_ref()
            .filter(|csr| csr.writes)
            .map(|csr| csr.address_operand.as_str())
    }

    pub fn csr_write_kind(&self) -> Option<CsrWriteKind> {
        self.semantics.csr.as_ref().filter(|csr| csr.writes)?;
        match self.name.as_str() {
            "csrrw" | "csrrwi" => Some(CsrWriteKind::Swap),
            "csrrs" | "csrrsi" => Some(CsrWriteKind::SetBits),
            "csrrc" | "csrrci" => Some(CsrWriteKind::ClearBits),
            _ => None,
        }
    }

    pub fn csr_source_immediate_operand_name(&self) -> Option<&str> {
        self.csr_write_kind()
            .is_some()
            .then(|| {
                self.operands.iter().find(|operand| {
                    operand.name != "csr"
                        && matches!(operand.kind, OperandKind::Immediate(_))
                        && operand.name.to_ascii_lowercase().contains("imm")
                })
            })
            .flatten()
            .map(|operand| operand.name.as_str())
    }

    pub fn csr_source_register_operand_name(&self) -> Option<&str> {
        self.semantics
            .csr
            .as_ref()
            .filter(|csr| csr.writes)
            .and_then(|csr| csr.source_register_operand.as_deref())
    }

    pub fn pc_relative_target_operand_name(&self) -> Option<&str> {
        self.semantics
            .control_flow
            .as_ref()
            .and_then(|control_flow| control_flow.target_register_operand.as_deref())
    }

    pub fn pc_relative_target_immediate_name(&self) -> Option<&str> {
        self.semantics
            .control_flow
            .as_ref()
            .and_then(|control_flow| control_flow.target_immediate_operand.as_deref())
    }

    pub fn pc_relative_target_fixed_register(&self) -> Option<&str> {
        self.semantics
            .control_flow
            .as_ref()
            .and_then(|control_flow| control_flow.target_fixed_register.as_deref())
    }

    pub fn control_flow_link_operand_name(&self) -> Option<&str> {
        self.semantics
            .control_flow
            .as_ref()
            .and_then(|control_flow| control_flow.link_register_operand.as_deref())
    }

    pub fn control_flow_link_fixed_register(&self) -> Option<&str> {
        self.semantics
            .control_flow
            .as_ref()
            .and_then(|control_flow| control_flow.link_fixed_register.as_deref())
    }

    /// Integer destination whose raw result is intentionally excluded from
    /// cross-execution equality and dependency feedback.
    ///
    /// This covers every catalog form whose scalar result is permitted to vary
    /// across otherwise equivalent executions:
    ///
    /// - `auipc` materializes a load-address-dependent PC value;
    /// - store-conditionals report a reservation outcome that may fail for
    ///   implementation-specific reasons;
    /// - `vsetvl[i]` report the implementation's selected vector length; and
    /// - `ssrdp` exposes the execution environment's shadow-stack pointer.
    ///
    /// Keep this policy attached to the typed catalog instruction instead of
    /// rediscovering it from rendered assembly at runtime.
    pub fn record_only_result_operand_name(&self) -> Option<&str> {
        let requested_operand = self
            .semantics
            .concurrency
            .as_ref()
            .filter(|concurrency| {
                concurrency.class == MemoryConcurrencyClass::StoreConditional
                    && self.isa_bases.iter().all(|isa_base| {
                        concurrency.result_semantics.get(isa_base)
                            == Some(&AtomicResultSemantics::StoreConditionalStatus)
                    })
            })
            .and_then(|concurrency| concurrency.status_operand.as_deref())
            .or_else(|| {
                matches!(
                    self.name.as_str(),
                    "auipc" | "ssrdp" | "vsetivli" | "vsetvl" | "vsetvli"
                )
                .then_some("xd")
            })?;

        self.operands.iter().find_map(|operand| {
            (operand.name == requested_operand
                && operand.usage(self) == OperandUsage::Destination
                && matches!(
                    operand.kind,
                    OperandKind::Register(RegisterSpec {
                        bank: RegisterBank::Integer
                    })
                ))
            .then_some(operand.name.as_str())
        })
    }

    pub fn sequence_semantics(&self) -> InstructionSequenceSemantics {
        let mut semantics = InstructionSequenceSemantics {
            memory_base_operand: self.memory_base_operand_name().map(str::to_string),
            memory_base_fixed: self.memory_base_fixed_register().map(str::to_string),
            touches_floating_point: self.uses_floating_point_registers(),
            floating_point_operand_formats: self.semantics.floating_point_operand_formats.clone(),
            ..InstructionSequenceSemantics::default()
        };

        if let Some(csr_operand) = self.writable_csr_operand_name() {
            semantics.writable_csr_operand = Some(csr_operand.to_string());
            semantics.csr_source_register_operand =
                self.csr_source_register_operand_name().map(str::to_string);
        }

        if let Some(target_operand) = self.pc_relative_target_operand_name() {
            semantics.pc_relative_target_operand = Some(target_operand.to_string());
        }
        if let Some(target_fixed) = self.pc_relative_target_fixed_register() {
            semantics.pc_relative_target_fixed = Some(target_fixed.to_string());
        }
        if let Some(link_operand) = self.control_flow_link_operand_name() {
            semantics.control_flow_link_operand = Some(link_operand.to_string());
        }
        if let Some(link_fixed) = self.control_flow_link_fixed_register() {
            semantics.control_flow_link_fixed = Some(link_fixed.to_string());
        }

        semantics
    }

    pub fn floating_point_operand_format(
        &self,
        operand_name: &str,
    ) -> Option<FloatingPointOperandFormat> {
        self.semantics
            .floating_point_operand_formats
            .get(operand_name)
            .copied()
    }

    pub fn uses_floating_point_registers(&self) -> bool {
        if self.semantics.touches_floating_point {
            return true;
        }

        self.operands.iter().any(|operand| {
            matches!(
                operand.kind,
                OperandKind::Register(RegisterSpec {
                    bank: RegisterBank::FloatingPoint
                })
            )
        })
    }

    pub fn uses_vector_registers(&self) -> bool {
        if self.semantics.touches_vector_registers {
            return true;
        }

        self.operands.iter().any(|operand| {
            matches!(
                operand.kind,
                OperandKind::Register(RegisterSpec {
                    bank: RegisterBank::Vector
                })
            )
        })
    }

    /// Whether the assembly form reads the architectural `v0` mask register
    /// without exposing an encoded `vm` operand.
    ///
    /// Carry/borrow and merge instructions spell the fixed `v0` operand in
    /// their format string. This is distinct from the runtime `vm` suffix:
    /// `vm=0` renders `v0.t`, while `vm=1` omits the suffix entirely.
    pub fn uses_implicit_vector_mask_register(&self) -> bool {
        if !self.uses_vector_registers() || self.operands.iter().any(|operand| operand.name == "vm")
        {
            return false;
        }

        let AssemblySyntax::Format(pattern) = &self.assembly_syntax else {
            return false;
        };
        pattern
            .split(|character: char| {
                !(character.is_ascii_alphanumeric() || character == '_' || character == '.')
            })
            .any(|token| matches!(token, "v0" | "v0.t"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Canonical assembly presentation, either declarative or programmatic.
pub enum AssemblySyntax {
    Format(String),
    RustCode(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Address operands and architectural footprint for a memory instruction.
pub struct MemoryAddressInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_register_operand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_register_fixed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_operand: Option<String>,
    /// Optional integer index register for indexed addressing forms such as
    /// Zilx (`xd, (xs2), xs1`).  This remains separate from the base and
    /// immediate fields so address setup cannot silently drop the index.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index_register_operand: Option<String>,
    /// Log2 of the architectural scale applied to the index register.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub index_scale_log2: u8,
    /// Whether the index is truncated to XLEN=32 before scaling.
    #[serde(default, skip_serializing_if = "bool_is_false")]
    pub index_zero_extend_32: bool,
    /// Architectural footprint category used by executable sequence setup.
    pub access: MemoryAccessKind,
}

fn is_zero_u8(value: &u8) -> bool {
    *value == 0
}

/// Architectural data footprint described by a memory instruction.
///
/// This is deliberately separate from the assembly address syntax. Two
/// instructions can both use `imm(xs1)` while accessing one, four, sixteen,
/// a runtime cache-block size, or a vector-state-dependent number of bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MemoryAccessKind {
    /// One scalar/atomic access with a fixed byte width.
    Fixed { bytes: u16 },
    /// Footprint depends on VTYPE, VL, EEW, NFIELDS, and addressing mode.
    Vector,
    /// CBO operates on a platform-defined cache-block footprint.
    CacheBlock,
    /// Non-faulting prefetch hint; address setup uses a one-byte safe anchor.
    Prefetch,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
/// Raw Unified DB prose representation accepted during YAML parsing.
pub enum Description {
    String(String),
    Structured(Vec<DescriptionItem>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// One structured prose fragment from Unified DB.
pub struct DescriptionItem {
    pub id: Option<String>,
    pub normative: Option<bool>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// Upstream instruction YAML shape before normalization.
pub struct YamlInstruction {
    #[serde(rename = "$schema")]
    pub schema: String,
    pub kind: String,
    pub name: String,
    pub long_name: String,
    pub description: Description,
    #[serde(rename = "definedBy")]
    pub defined_by: serde_yaml::Value,
    pub base: Option<u8>,
    pub assembly: String,
    #[serde(default)]
    pub format: Option<serde_yaml::Value>,
    pub encoding: Option<Encoding>,
    /// Optional source-declared assembler aliases. Missing means the upstream
    /// instruction record declares no pseudoinstruction mappings.
    #[serde(default)]
    pub pseudoinstructions: Vec<YamlPseudoinstruction>,
    pub access: Option<Access>,
    #[serde(rename = "data_independent_timing")]
    pub data_independent_timing: Option<bool>,
    #[serde(rename = "operation()")]
    pub operation: Option<String>,
    #[serde(rename = "sail()")]
    pub sail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// A raw pseudoinstruction mapping from one Unified DB instruction record.
pub struct YamlPseudoinstruction {
    pub when: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize)]
/// Upstream instruction encoding in shared or per-ISA form.
pub enum Encoding {
    Simple {
        #[serde(rename = "match")]
        match_pattern: String,
        #[serde(default)]
        variables: Option<Vec<Variable>>,
    },
    PerISA {
        #[serde(rename = "RV32")]
        rv32: Option<SimpleEncoding>,
        #[serde(rename = "RV64")]
        rv64: Option<SimpleEncoding>,
    },
}

impl<'de> Deserialize<'de> for Encoding {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::Error;
        use serde_yaml::Value;

        let value = Value::deserialize(deserializer)?;

        if let Value::Mapping(ref map) = value {
            if map.contains_key(Value::String("match".to_string())) {
                let match_pattern = map
                    .get(Value::String("match".to_string()))
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| D::Error::custom("Missing or invalid 'match' field"))?
                    .to_string();

                let variables = map
                    .get(Value::String("variables".to_string()))
                    .map(|v| serde_yaml::from_value(v.clone()))
                    .transpose()
                    .map_err(|e| D::Error::custom(format!("Invalid variables: {}", e)))?;

                return Ok(Encoding::Simple {
                    match_pattern,
                    variables,
                });
            }

            if map.contains_key(Value::String("RV32".to_string()))
                || map.contains_key(Value::String("RV64".to_string()))
            {
                let rv32 = map
                    .get(Value::String("RV32".to_string()))
                    .map(|v| serde_yaml::from_value(v.clone()))
                    .transpose()
                    .map_err(|e| D::Error::custom(format!("Invalid RV32: {}", e)))?;

                let rv64 = map
                    .get(Value::String("RV64".to_string()))
                    .map(|v| serde_yaml::from_value(v.clone()))
                    .transpose()
                    .map_err(|e| D::Error::custom(format!("Invalid RV64: {}", e)))?;

                return Ok(Encoding::PerISA { rv32, rv64 });
            }
        }

        Err(D::Error::custom("Unable to determine encoding format"))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// One concrete upstream match pattern and its variables.
pub struct SimpleEncoding {
    #[serde(rename = "match")]
    pub match_pattern: String,
    #[serde(default)]
    pub variables: Option<Vec<Variable>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// One named bit-field variable in an upstream encoding.
pub struct Variable {
    pub name: String,
    #[serde(deserialize_with = "deserialize_location")]
    pub location: String,
    pub sign_extend: Option<bool>,
    pub left_shift: Option<u8>,
    pub alias: Option<String>,
    #[serde(rename = "not")]
    pub not_values: Option<serde_yaml::Value>,
}

fn deserialize_location<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error;
    let value: serde_yaml::Value = serde::Deserialize::deserialize(deserializer)?;
    match value {
        serde_yaml::Value::String(s) => Ok(s),
        serde_yaml::Value::Number(n) => Ok(n.to_string()),
        _ => Err(D::Error::custom("location must be a string or number")),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// Privilege-mode access strings from raw Unified DB YAML.
pub struct Access {
    pub s: Option<String>,
    pub u: Option<String>,
    pub vs: Option<String>,
    pub vu: Option<String>,
}

/// Serialize normalized instructions as deterministic pretty JSON.
pub fn save_instructions_to_json<P: AsRef<std::path::Path>>(
    instructions: &[Instruction],
    output_path: P,
) -> Result<(), Box<dyn std::error::Error>> {
    // Serializing through `Value` canonicalizes object keys. Several schema
    // fields intentionally use `HashMap` for lookup performance, whose random
    // iteration order otherwise creates a huge, content-free generated diff.
    let json = serde_json::to_string_pretty(&serde_json::to_value(instructions)?)?;
    std::fs::write(output_path, json)?;
    Ok(())
}

/// Serialize an extension catalog as deterministic pretty JSON.
pub fn save_extension_catalog_to_json<P: AsRef<std::path::Path>>(
    catalog: &ExtensionCatalog,
    output_path: P,
) -> Result<(), Box<dyn std::error::Error>> {
    let json = serde_json::to_string_pretty(&serde_json::to_value(catalog)?)?;
    std::fs::write(output_path, json)?;
    Ok(())
}

/// Serialize normalized instructions as YAML for diagnostics or interchange.
pub fn save_instructions_to_yaml<P: AsRef<std::path::Path>>(
    instructions: &[Instruction],
    output_path: P,
) -> Result<(), Box<dyn std::error::Error>> {
    let yaml = serde_yaml::to_string(instructions)?;
    std::fs::write(output_path, yaml)?;
    Ok(())
}

fn is_destination_operand_name(name: &str) -> bool {
    matches!(
        name,
        "rd" | "rsd" | "xd" | "fd" | "vd" | "vd_rd" | "vd_rs1" | "vd_vs3"
    ) || name.starts_with("xd")
        || name.starts_with("fd")
        || name.starts_with("vd")
}

fn is_source_operand_name(name: &str) -> bool {
    name == "csr"
        || name == "vm"
        || name.starts_with("rs")
        || name.starts_with("xs")
        || name.starts_with("fs")
        || name.starts_with("vs")
}

