//! RISC-V instruction types and register utilities

extern crate self as riscv_instruction_types;

use std::{
    fmt::{self, Display},
    marker::PhantomData,
    str::FromStr,
};

use rand::seq::IndexedRandom as _;
use riscv_instruction_macros::{DeriveRandom, DeriveValidatedValue};
use serde::{Deserialize, Serialize};

mod csr;
pub use csr::{ReadableCsr, WritableCsr};

/// Constrains which architectural register numbers may appear in operand
/// positions of the main instruction.
///
/// Read this in terms of a full instruction, not an abstract operand name.
/// For example:
/// - in `add x10, x11, x12`, these settings constrain `x10`, `x11`, and `x12`
/// - in `fadd.s f0, f1, f2`, they constrain `f0`, `f1`, and `f2`
/// - in `vadd.vv v8, v9, v10`, they constrain `v8`, `v9`, and `v10`
///
/// They also affect helper-selected integer registers that are chosen through
/// the normal `IntegerRegister` random path, for example the `rd` in an
/// auto-appended `csrrs x5, fflags, x0` post-instruction.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RegisterOperandConfig {
    /// Inclusive range of integer register numbers allowed in integer register
    /// operand slots.
    ///
    /// Example: in `add x10, x11, x12`, this range controls the numbers that
    /// may appear in place of `x10`, `x11`, and `x12`. In `lw x10, 16(x8)`, it
    /// controls the destination register `x10` but not the memory-base register
    /// `x8` when that base uses a memory-specific register wrapper.
    pub integer_register_number_range: (u8, u8),
    /// Inclusive range of floating-point register numbers allowed in
    /// floating-point register operand slots.
    ///
    /// Example: in `fadd.s f0, f1, f2`, this range controls the numbers that
    /// may appear in the `f0`, `f1`, and `f2` positions.
    pub floating_point_register_number_range: (u8, u8),
    /// Inclusive range of vector register numbers allowed in vector register
    /// operand slots.
    ///
    /// Example: in `vadd.vv v8, v9, v10`, this range controls the numbers that
    /// may appear in the `v8`, `v9`, and `v10` positions.
    pub vector_register_number_range: (u8, u8),
}

impl RegisterOperandConfig {
    /// Create a new RegisterOperandConfig with default values (full ranges)
    pub fn new() -> Self {
        Self {
            integer_register_number_range: (0, 31),
            floating_point_register_number_range: (0, 31),
            vector_register_number_range: (0, 31),
        }
    }
}

/// Controls the memory-specific parts of random generation.
///
/// Read this against a full memory instruction such as `lw x10, 16(x8)`:
/// - `x8` is the memory base register
/// - `16` is the memory offset immediate
/// - before the `lw`, sequence generation may inject `li x8, <addr>` to make
///   the base register usable
///
/// The three fields below map directly to those three concerns.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MemoryAccessConfig {
    /// Inclusive range of base address values that may be loaded into the
    /// memory base register during sequence setup.
    ///
    /// Example: if the main instruction is `lw x10, 16(x8)`, sequence
    /// generation may inject `li x8, 0x8000_0040` first. This field controls
    /// the allowed range for that injected address value.
    pub memory_base_address_range: (u64, u64),
    /// Inclusive range of memory offset immediates used by memory-aware
    /// immediate operand types.
    ///
    /// Example: in `lw x10, 16(x8)`, this field controls the `16`. In
    /// `sw x9, -32(x18)`, it controls the `-32`. It does not automatically
    /// constrain unrelated ALU immediates such as the `123` in
    /// `addi x10, x11, 123`.
    pub memory_offset_immediate_range: (i64, i64),
    /// Inclusive range of integer register numbers allowed in the memory base
    /// register position.
    ///
    /// Example: in `lw x10, 16(x8)`, this field controls which `xN` may appear
    /// in the `x8` position when the operand type is a memory-base register
    /// wrapper such as `BaseAddressRegister`.
    pub memory_base_register_number_range: (u8, u8),
}

impl MemoryAccessConfig {
    /// Create a new MemoryAccessConfig with default values.
    pub fn new() -> Self {
        Self {
            memory_base_address_range: (0x10000000, 0x20000000), // 默认内存地址范围
            memory_offset_immediate_range: (-1000, 1000),        // 默认访存偏移范围
            memory_base_register_number_range: (5, 7), // 默认聚焦 t0-t2 作为访存基址寄存器
        }
    }
}

/// Filters which CSR operands may be chosen during random generation.
///
/// Read this against a full CSR instruction such as `csrrw x10, mstatus, x11`.
/// These toggles decide which CSR names may appear in the `mstatus` position.
/// They do not control the separate floating-point status readback path; that
/// path is handled by `RandomConfig::append_fflags_readback`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CsrSelectionConfig {
    /// Allow machine-level CSR operands in the CSR slot of instructions such
    /// as `csrrw x10, mstatus, x11`.
    ///
    /// When this is enabled, names such as `mstatus`, `misa`, `mtvec`,
    /// `mepc`, `mcause`, `cycle`, and `time` may be chosen in place of
    /// `mstatus`.
    #[serde(default = "CsrSelectionConfig::default_machine_csr_operands_enabled")]
    pub machine_csr_operands_enabled: bool,
    /// Allow supervisor-level CSR operands in the CSR slot of instructions
    /// such as `csrrw x10, satp, x11`.
    ///
    /// Typical examples include `satp`, `sstatus`, `sie`, `sip`, `stvec`, and
    /// `sepc`.
    #[serde(default = "CsrSelectionConfig::default_supervisor_csr_operands_enabled")]
    pub supervisor_csr_operands_enabled: bool,
    /// Allow hypervisor HS-level CSR operands in the CSR slot of instructions
    /// such as `csrrw x10, hstatus, x11`.
    ///
    /// Typical examples include `hstatus`, `hedeleg`, `hideleg`, `hgatp`, and
    /// `henvcfg`.
    #[serde(default = "CsrSelectionConfig::default_hypervisor_csr_operands_enabled")]
    pub hypervisor_csr_operands_enabled: bool,
    /// Allow virtual supervisor CSR operands in the CSR slot of instructions
    /// such as `csrrw x10, vsstatus, x11`.
    ///
    /// Typical examples include `vsstatus`, `vsie`, `vsepc`, and `vsatp`.
    #[serde(default = "CsrSelectionConfig::default_virtual_supervisor_csr_operands_enabled")]
    pub virtual_supervisor_csr_operands_enabled: bool,
    /// Allow RNMI / Smrnmi CSR operands in the CSR slot of instructions such
    /// as `csrrw x10, mnstatus, x11`.
    ///
    /// Typical examples include `mnstatus`, `mnscratch`, `mnepc`, and
    /// `mncause`.
    #[serde(default = "CsrSelectionConfig::default_rnmi_csr_operands_enabled")]
    pub rnmi_csr_operands_enabled: bool,
    /// Allow floating-point CSR operands in the CSR slot of instructions such
    /// as `csrrw x10, fflags, x11`.
    ///
    /// Typical examples include `fflags`, `frm`, and `fcsr`.
    #[serde(default = "CsrSelectionConfig::default_floating_csr_operands_enabled")]
    pub floating_csr_operands_enabled: bool,
    /// Allow vector CSR operands in the CSR slot of instructions such as
    /// `csrrw x10, vtype, x11`.
    ///
    /// Typical examples include `vtype`, `vl`, `vstart`, `vxrm`, `vxsat`, and
    /// `vlenb`.
    #[serde(default = "CsrSelectionConfig::default_vector_csr_operands_enabled")]
    pub vector_csr_operands_enabled: bool,
    /// Allow debug CSR operands in the CSR slot of instructions such as
    /// `csrrw x10, dcsr, x11`.
    ///
    /// Typical examples include `dcsr`, `dpc`, `dscratch0`, and `dscratch1`.
    #[serde(default = "CsrSelectionConfig::default_debug_csr_operands_enabled")]
    pub debug_csr_operands_enabled: bool,
}

impl CsrSelectionConfig {
    pub fn new() -> Self {
        Self::default()
    }

    const fn default_machine_csr_operands_enabled() -> bool {
        false
    }

    const fn default_supervisor_csr_operands_enabled() -> bool {
        false
    }

    const fn default_hypervisor_csr_operands_enabled() -> bool {
        false
    }

    const fn default_virtual_supervisor_csr_operands_enabled() -> bool {
        false
    }

    const fn default_rnmi_csr_operands_enabled() -> bool {
        false
    }

    const fn default_floating_csr_operands_enabled() -> bool {
        false
    }

    const fn default_vector_csr_operands_enabled() -> bool {
        false
    }

    const fn default_debug_csr_operands_enabled() -> bool {
        false
    }
}

impl Default for CsrSelectionConfig {
    fn default() -> Self {
        Self {
            machine_csr_operands_enabled: Self::default_machine_csr_operands_enabled(),
            supervisor_csr_operands_enabled: Self::default_supervisor_csr_operands_enabled(),
            hypervisor_csr_operands_enabled: Self::default_hypervisor_csr_operands_enabled(),
            virtual_supervisor_csr_operands_enabled:
                Self::default_virtual_supervisor_csr_operands_enabled(),
            rnmi_csr_operands_enabled: Self::default_rnmi_csr_operands_enabled(),
            floating_csr_operands_enabled: Self::default_floating_csr_operands_enabled(),
            vector_csr_operands_enabled: Self::default_vector_csr_operands_enabled(),
            debug_csr_operands_enabled: Self::default_debug_csr_operands_enabled(),
        }
    }
}

/// Top-level configuration threaded through random operand generation and
/// random instruction-sequence generation.
///
/// Read this against a complete generated sequence. For example, if the final
/// sequence is:
/// - `li x8, 0x8000_0040`
/// - `lw x10, 16(x8)`
///
/// then different `RandomConfig` fields separately influence:
/// - which register number appears as `x10`
/// - which register number appears as `x8`
/// - which address is loaded by `li x8, ...`
/// - which offset appears as `16`
///
/// Likewise, if the main instruction is `fadd.s f0, f1, f2`, the config may
/// also control whether a post-instruction like `csrrs x5, fflags, x0` is
/// appended.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RandomConfig {
    /// Configuration for memory instructions and memory-aware operands.
    ///
    /// Example using `lw x10, 16(x8)`:
    /// - `memory_base_address_range` controls the `<addr>` in an injected
    ///   setup like `li x8, <addr>`
    /// - `memory_offset_immediate_range` controls the `16`
    /// - `memory_base_register_number_range` controls which `xN` may appear in
    ///   the base-register position instead of `x8`
    #[serde(default)]
    pub memory_access_config: MemoryAccessConfig,
    /// Configuration for register-number selection in regular operand slots of
    /// the main instruction.
    ///
    /// Example:
    /// - in `add x10, x11, x12`, this controls `x10/x11/x12`
    /// - in `fadd.s f0, f1, f2`, this controls `f0/f1/f2`
    /// - in `vadd.vv v8, v9, v10`, this controls `v8/v9/v10`
    #[serde(default)]
    pub register_operand_config: RegisterOperandConfig,
    /// Whether random sequence generation should append a post-instruction that
    /// reads back `fflags` after a floating-point instruction.
    ///
    /// Example: when enabled, a generated sequence containing
    /// `fadd.s f0, f1, f2` may become:
    /// - `fadd.s f0, f1, f2`
    /// - `csrrs x5, fflags, x0`
    #[serde(default = "RandomConfig::default_append_fflags_readback")]
    pub append_fflags_readback: bool,
    /// Configuration for which CSR names may appear in CSR operand positions.
    ///
    /// Example: in `csrrw x10, mstatus, x11`, this controls whether `mstatus`
    /// may be chosen in the CSR slot at all.
    #[serde(default)]
    pub csr_selection_config: CsrSelectionConfig,
    /// Probability that eligible operand samplers prefer edge-case values
    /// instead of ordinary in-range values.
    ///
    /// Example effects:
    /// - `lw x10, 0(x8)` is favored over a random large offset
    /// - `addi x10, x11, -2048` or `addi x10, x11, 2047` is favored over a
    ///   middle-of-range immediate
    /// - floating-point generators may prefer `+0`, `-0`, `inf`, or `nan`
    #[serde(default = "RandomConfig::default_edge_case_probability")]
    pub edge_case_probability: f64,
}

impl RandomConfig {
    /// Create a new RandomConfig with default values
    pub fn new() -> Self {
        Self {
            memory_access_config: MemoryAccessConfig::new(),
            register_operand_config: RegisterOperandConfig::new(),
            append_fflags_readback: Self::default_append_fflags_readback(),
            csr_selection_config: CsrSelectionConfig::default(),
            edge_case_probability: 0.2, // 默认20%概率偏向边界/特殊值
        }
    }

    const fn default_edge_case_probability() -> f64 {
        0.2
    }

    const fn default_append_fflags_readback() -> bool {
        false
    }
}

impl Default for RandomConfig {
    fn default() -> Self {
        Self::new()
    }
}

/// Error returned when generating random values fails due to configuration or validation.
#[derive(Debug, Clone)]
pub struct RandomGenerationError {
    ty: &'static str,
    message: String,
}

impl RandomGenerationError {
    /// Create a new error with the given type name and message.
    pub fn new(ty: &'static str, message: impl Into<String>) -> Self {
        Self {
            ty,
            message: message.into(),
        }
    }

    /// Convenience helper for errors caused by exhausting retries while respecting constraints.
    pub fn exhausted(ty: &'static str, attempts: usize, last_error: Option<String>) -> Self {
        let mut msg = format!("exhausted {attempts} attempts while generating a valid value");
        if let Some(err) = last_error {
            if !err.is_empty() {
                msg.push_str(": ");
                msg.push_str(&err);
            }
        }
        Self::new(ty, msg)
    }

    /// Attach additional context to the error message.
    pub fn with_context(self, context: impl Into<String>) -> Self {
        let mut msg = self.message;
        let context: String = context.into();
        if !context.is_empty() {
            if !msg.is_empty() {
                msg.push_str("; ");
            }
            msg.push_str(&context);
        }
        Self {
            message: msg,
            ..self
        }
    }

    /// Returns the type name associated with this error.
    pub fn ty(&self) -> &'static str {
        self.ty
    }
}

impl fmt::Display for RandomGenerationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.message.is_empty() {
            write!(f, "failed to generate random {}", self.ty)
        } else {
            write!(f, "failed to generate random {}: {}", self.ty, self.message)
        }
    }
}

impl std::error::Error for RandomGenerationError {}

/// Error returned when parsing canonical assembly text back into a typed model fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsmParseErrorKind {
    EmptyInput,
    MnemonicMismatch,
    SyntaxMismatch,
    InvalidOperand,
    InvalidInstruction,
}

/// Structured assembly parsing error with lightweight category information.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsmParseError {
    ty: &'static str,
    kind: AsmParseErrorKind,
    message: String,
}

impl AsmParseError {
    pub fn new(ty: &'static str, kind: AsmParseErrorKind, message: impl Into<String>) -> Self {
        Self {
            ty,
            kind,
            message: message.into(),
        }
    }

    pub fn empty_input(ty: &'static str) -> Self {
        Self::new(ty, AsmParseErrorKind::EmptyInput, "assembly text is empty")
    }

    pub fn mnemonic_mismatch(ty: &'static str, expected: &str, actual: &str) -> Self {
        Self::new(
            ty,
            AsmParseErrorKind::MnemonicMismatch,
            format!("expected mnemonic `{expected}`, got `{actual}`"),
        )
    }

    pub fn syntax_mismatch(ty: &'static str, message: impl Into<String>) -> Self {
        Self::new(ty, AsmParseErrorKind::SyntaxMismatch, message)
    }

    pub fn invalid_operand(ty: &'static str, message: impl Into<String>) -> Self {
        Self::new(ty, AsmParseErrorKind::InvalidOperand, message)
    }

    pub fn invalid_instruction(ty: &'static str, message: impl Into<String>) -> Self {
        Self::new(ty, AsmParseErrorKind::InvalidInstruction, message)
    }

    pub fn with_context(self, context: impl Into<String>) -> Self {
        let context: String = context.into();
        if context.is_empty() {
            return self;
        }

        let mut message = self.message;
        if !message.is_empty() {
            message.push_str("; ");
        }
        message.push_str(&context);

        Self { message, ..self }
    }

    pub fn ty(&self) -> &'static str {
        self.ty
    }

    pub fn kind(&self) -> AsmParseErrorKind {
        self.kind
    }

    pub fn is_mnemonic_mismatch(&self) -> bool {
        matches!(self.kind, AsmParseErrorKind::MnemonicMismatch)
    }
}

impl fmt::Display for AsmParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.message.is_empty() {
            write!(f, "failed to parse asm {}", self.ty)
        } else {
            write!(f, "failed to parse asm {}: {}", self.ty, self.message)
        }
    }
}

impl std::error::Error for AsmParseError {}

/// Scalar literal parsing used by validated newtypes generated from schema metadata.
pub trait AsmScalar: Sized {
    fn parse_asm_scalar(input: &str) -> Result<Self, AsmParseError>;
}

/// Trait for parsing a single assembly operand back into its typed model.
pub trait ParseAsmOperand: Sized {
    fn parse_asm_operand(input: &str) -> Result<Self, AsmParseError>;
}

fn parse_prefixed_u64(input: &str) -> Result<(bool, u64), String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("literal is empty".to_string());
    }

    let (negative, rest) = if let Some(rest) = trimmed.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        (false, rest)
    } else {
        (false, trimmed)
    };

    if rest.is_empty() {
        return Err("literal is missing digits".to_string());
    }

    let (radix, digits) =
        if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
            (16, hex)
        } else if let Some(bin) = rest.strip_prefix("0b").or_else(|| rest.strip_prefix("0B")) {
            (2, bin)
        } else if let Some(oct) = rest.strip_prefix("0o").or_else(|| rest.strip_prefix("0O")) {
            (8, oct)
        } else {
            (10, rest)
        };

    if digits.is_empty() {
        return Err("literal is missing digits after radix prefix".to_string());
    }

    let value = u64::from_str_radix(digits, radix)
        .map_err(|err| format!("invalid numeric literal `{trimmed}`: {err}"))?;
    Ok((negative, value))
}

fn parse_signed_i64_literal(input: &str) -> Result<i64, String> {
    let trimmed = input.trim();
    let (negative, magnitude) = parse_prefixed_u64(trimmed)?;
    if negative {
        let signed = i64::try_from(magnitude)
            .map_err(|_| format!("signed literal `{trimmed}` is out of range for i64"))?;
        Ok(-signed)
    } else {
        i64::try_from(magnitude)
            .map_err(|_| format!("signed literal `{trimmed}` is out of range for i64"))
    }
}

fn parse_unsigned_u64_literal(input: &str) -> Result<u64, String> {
    let trimmed = input.trim();
    let (negative, magnitude) = parse_prefixed_u64(trimmed)?;
    if negative {
        return Err(format!("unsigned literal `{trimmed}` must not be negative"));
    }
    Ok(magnitude)
}

pub fn parse_asm_i64_literal(input: &str) -> Result<i64, AsmParseError> {
    parse_signed_i64_literal(input).map_err(|err| AsmParseError::invalid_operand("i64", err))
}

pub fn parse_asm_u64_literal(input: &str) -> Result<u64, AsmParseError> {
    parse_unsigned_u64_literal(input).map_err(|err| AsmParseError::invalid_operand("u64", err))
}

pub fn parse_asm_sign_extended_literal(
    input: &str,
    rendered_bits: u8,
) -> Result<i64, AsmParseError> {
    let raw = parse_asm_u64_literal(input)?;
    Ok(sign_extend(raw, rendered_bits))
}

pub fn asm_first_token(input: &str) -> Option<&str> {
    input.split_ascii_whitespace().next()
}

pub fn parse_asm_pattern(
    ty: &'static str,
    pattern: &str,
    input: &str,
) -> Result<std::collections::BTreeMap<String, String>, AsmParseError> {
    let pattern = pattern.trim();
    let input = input.trim();

    if pattern.is_empty() {
        if input.is_empty() {
            return Ok(std::collections::BTreeMap::new());
        }
        return Err(AsmParseError::syntax_mismatch(
            ty,
            format!("expected empty assembly, got `{input}`"),
        ));
    }

    if input.is_empty() {
        return Err(AsmParseError::empty_input(ty));
    }

    let mut captures = std::collections::BTreeMap::new();
    let mut pattern_pos = 0usize;
    let mut input_pos = 0usize;

    while let Some(open_offset) = pattern[pattern_pos..].find('{') {
        let open = pattern_pos + open_offset;
        let close = pattern[open..].find('}').ok_or_else(|| {
            AsmParseError::syntax_mismatch(ty, format!("malformed asm pattern `{pattern}`"))
        })? + open;

        let literal = &pattern[pattern_pos..open];
        if !input[input_pos..].starts_with(literal) {
            return Err(AsmParseError::syntax_mismatch(
                ty,
                format!("expected literal segment `{literal}` while matching `{input}`"),
            ));
        }
        input_pos += literal.len();

        let placeholder = &pattern[open + 1..close];
        pattern_pos = close + 1;

        let next_open = pattern[pattern_pos..]
            .find('{')
            .map(|offset| pattern_pos + offset)
            .unwrap_or(pattern.len());
        let next_literal = &pattern[pattern_pos..next_open];

        let capture_end = if next_literal.is_empty() {
            input.len()
        } else {
            input[input_pos..]
                .find(next_literal)
                .map(|offset| input_pos + offset)
                .ok_or_else(|| {
                    AsmParseError::syntax_mismatch(
                        ty,
                        format!(
                            "expected trailing literal `{next_literal}` while matching `{input}`"
                        ),
                    )
                })?
        };

        let captured = input[input_pos..capture_end].trim();
        if captured.is_empty() {
            return Err(AsmParseError::syntax_mismatch(
                ty,
                format!("missing value for operand `{placeholder}` in `{input}`"),
            ));
        }

        captures.insert(placeholder.to_string(), captured.to_string());
        input_pos = capture_end;
    }

    let trailing = &pattern[pattern_pos..];
    if !input[input_pos..].starts_with(trailing) {
        return Err(AsmParseError::syntax_mismatch(
            ty,
            format!("expected trailing literal `{trailing}` while matching `{input}`"),
        ));
    }
    input_pos += trailing.len();

    if input[input_pos..].trim().is_empty() {
        Ok(captures)
    } else {
        Err(AsmParseError::syntax_mismatch(
            ty,
            format!("unexpected trailing text `{}`", input[input_pos..].trim()),
        ))
    }
}

macro_rules! impl_signed_asm_scalar {
    ($($ty:ty),* $(,)?) => {
        $(
            impl AsmScalar for $ty {
                fn parse_asm_scalar(input: &str) -> Result<Self, AsmParseError> {
                    let value = parse_signed_i64_literal(input)
                        .map_err(|err| AsmParseError::invalid_operand(stringify!($ty), err))?;
                    <$ty>::try_from(value).map_err(|_| {
                        AsmParseError::invalid_operand(
                            stringify!($ty),
                            format!("literal `{}` is out of range for {}", input.trim(), stringify!($ty)),
                        )
                    })
                }
            }
        )*
    };
}

macro_rules! impl_unsigned_asm_scalar {
    ($($ty:ty),* $(,)?) => {
        $(
            impl AsmScalar for $ty {
                fn parse_asm_scalar(input: &str) -> Result<Self, AsmParseError> {
                    let value = parse_unsigned_u64_literal(input)
                        .map_err(|err| AsmParseError::invalid_operand(stringify!($ty), err))?;
                    <$ty>::try_from(value).map_err(|_| {
                        AsmParseError::invalid_operand(
                            stringify!($ty),
                            format!("literal `{}` is out of range for {}", input.trim(), stringify!($ty)),
                        )
                    })
                }
            }
        )*
    };
}

impl_signed_asm_scalar!(i8, i16, i32, i64);
impl_unsigned_asm_scalar!(u8, u16, u32, u64);

impl ParseAsmOperand for bool {
    fn parse_asm_operand(input: &str) -> Result<Self, AsmParseError> {
        match input.trim() {
            "0" | "false" => Ok(false),
            "1" | "true" => Ok(true),
            other => Err(AsmParseError::invalid_operand(
                "bool",
                format!("expected one of `0`, `1`, `false`, `true`, got `{other}`"),
            )),
        }
    }
}

impl ParseAsmOperand for String {
    fn parse_asm_operand(input: &str) -> Result<Self, AsmParseError> {
        Ok(input.trim().to_string())
    }
}

pub trait Random {
    type Output;
    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError>;
}

impl Random for bool {
    type Output = bool;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        _config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        Ok(rng.random())
    }
}

impl Random for u8 {
    type Output = u8;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        _config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        Ok(rng.random())
    }
}

impl Random for u16 {
    type Output = u16;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        _config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        Ok(rng.random())
    }
}

impl Random for u32 {
    type Output = u32;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        _config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        Ok(rng.random())
    }
}

impl Random for u64 {
    type Output = u64;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        _config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        Ok(rng.random())
    }
}

impl Random for i8 {
    type Output = i8;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        _config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        Ok(rng.random())
    }
}

impl Random for i16 {
    type Output = i16;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        _config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        Ok(rng.random())
    }
}

impl Random for i32 {
    type Output = i32;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        _config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        Ok(rng.random())
    }
}

impl Random for i64 {
    type Output = i64;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        _config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        Ok(rng.random())
    }
}

impl Random for String {
    type Output = String;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        _config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        // Generate a random label name such as `label_123`.
        Ok(format!("label_{}", rng.random_range(0u32..1000u32)))
    }
}

/// Trait for generating instruction sequences with random setup instructions
pub trait RandomInstructionSequence {
    type Output;
    fn random_sequence_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig,
    ) -> Result<InstructionSequence<Self::Output>, RandomGenerationError>;
}

/// Runtime hints used when assembling a safe random instruction sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsrWriteSequenceSetup {
    pub csr: WritableCsr,
    pub rs1: IntegerRegister,
}

/// Structured sequence-generation metadata for generated instructions and wrappers.
pub trait InstructionSequenceHints {
    fn sequence_memory_base_registers(&self) -> Vec<IntegerRegister> {
        Vec::new()
    }

    fn sequence_csr_write_setup(&self) -> Option<CsrWriteSequenceSetup> {
        None
    }

    fn sequence_pc_relative_register(&self) -> Option<IntegerRegister> {
        None
    }

    fn sequence_touches_floating_point(&self) -> bool {
        false
    }
}

/// Trait for types that have a memory-aware const generic parameter
pub trait MemoryAware {
    /// Returns true if this type is memory-aware (needs immediate range constraints)
    fn is_memory_aware() -> bool;
}

/// Trait implemented by instruction structs and enums that describe memory accesses.
///
/// Implementors can return the runtime value of their offset operand (if any).
pub trait MemoryAccessInstruction {
    /// Returns the offset operand value (in signed 64-bit form) when present.
    fn offset_operand_value(&self) -> Option<i64>;
}

/// Numbering space used when setting a register operand at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegisterNumbering {
    /// Use the register type's encoded/newtype-local number directly.
    Encoded,
    /// Use the architectural physical register number (for example `x18` / `f9` / `v3`).
    Physical,
}

/// Runtime role metadata for a register operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuntimeRegisterRole {
    Plain,
    MemoryBase,
    SavedAlias,
}

/// Runtime usage metadata for an operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuntimeOperandUsage {
    Destination,
    Source,
    MemoryBase,
    MemoryOffset,
    CsrAddress,
    Aggregate,
    SyntaxOnly,
}

/// Runtime description of a concrete architectural register value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeRegister {
    pub bank: RegisterBank,
    pub render_style: RegisterRenderStyle,
    pub encoded_number: u8,
    pub physical_number: u8,
}

impl RuntimeRegister {
    pub const fn architectural_name(self) -> RegisterDisplayName {
        RegisterDisplayName {
            bank: self.bank,
            render_style: self.render_style,
            number: self.encoded_number,
        }
    }

    pub const fn physical_name(self) -> RegisterDisplayName {
        RegisterDisplayName {
            bank: self.bank,
            render_style: match self.bank {
                RegisterBank::Integer => RegisterRenderStyle::Integer,
                RegisterBank::FloatingPoint => RegisterRenderStyle::FloatingPoint,
                RegisterBank::Vector => RegisterRenderStyle::Vector,
            },
            number: self.physical_number,
        }
    }

    pub const fn as_encoded_assignment(self) -> RuntimeRegisterAssignment {
        RuntimeRegisterAssignment {
            bank: self.bank,
            number: self.encoded_number,
            numbering: RegisterNumbering::Encoded,
        }
    }

    pub const fn as_physical_assignment(self) -> RuntimeRegisterAssignment {
        RuntimeRegisterAssignment {
            bank: self.bank,
            number: self.physical_number,
            numbering: RegisterNumbering::Physical,
        }
    }
}

impl Display for RuntimeRegister {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Display::fmt(&self.architectural_name(), f)
    }
}

/// Small display wrapper used by runtime register metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterDisplayName {
    bank: RegisterBank,
    render_style: RegisterRenderStyle,
    number: u8,
}

impl Display for RegisterDisplayName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.render_style {
            RegisterRenderStyle::Integer => write!(f, "x{}", self.number),
            RegisterRenderStyle::FloatingPoint => write!(f, "f{}", self.number),
            RegisterRenderStyle::Vector => write!(f, "v{}", self.number),
            RegisterRenderStyle::SavedInteger => write!(f, "s{}", self.number),
        }
    }
}

/// Assignment request used when rewriting a register operand uniformly at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeRegisterAssignment {
    pub bank: RegisterBank,
    pub number: u8,
    pub numbering: RegisterNumbering,
}

impl RuntimeRegisterAssignment {
    pub const fn encoded(bank: RegisterBank, number: u8) -> Self {
        Self {
            bank,
            number,
            numbering: RegisterNumbering::Encoded,
        }
    }

    pub const fn physical(bank: RegisterBank, number: u8) -> Self {
        Self {
            bank,
            number,
            numbering: RegisterNumbering::Physical,
        }
    }
}

/// Runtime description of a register operand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeRegisterOperand {
    pub name: &'static str,
    pub usage: RuntimeOperandUsage,
    pub role: RuntimeRegisterRole,
    pub register: RuntimeRegister,
}

impl RuntimeRegisterOperand {
    pub const fn new(
        name: &'static str,
        usage: RuntimeOperandUsage,
        role: RuntimeRegisterRole,
        register: RuntimeRegister,
    ) -> Self {
        Self {
            name,
            usage,
            role,
            register,
        }
    }
}

/// Runtime description of a memory operand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeMemoryOperand {
    pub index: usize,
    pub base_register_operand_name: Option<&'static str>,
    pub base_register: Option<RuntimeRegisterOperand>,
    pub fixed_base: Option<RuntimeMemoryBase>,
    pub offset_operand_name: Option<&'static str>,
    pub offset_value: Option<i64>,
}

impl RuntimeMemoryOperand {
    pub fn effective_address_from_base_value(&self, base_value: u64) -> Option<u64> {
        let offset = self.offset_value.unwrap_or(0);
        if offset >= 0 {
            base_value.checked_add(offset as u64)
        } else {
            base_value.checked_sub(offset.unsigned_abs())
        }
    }
}

/// Fixed memory base anchors that are encoded by the ISA form instead of an operand field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuntimeMemoryBase {
    Register(RuntimeRegister),
    ProgramCounter,
}

/// Partial update for a memory operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RuntimeMemoryOperandPatch {
    pub base_register: Option<RuntimeRegisterAssignment>,
    pub offset_value: Option<i64>,
}

/// Errors produced while rewriting instruction operands through the uniform runtime API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperandAccessError {
    pub target: String,
    pub message: String,
}

impl OperandAccessError {
    pub fn new(target: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            target: target.into(),
            message: message.into(),
        }
    }

    pub fn missing_register_operand(name: &str) -> Self {
        Self::new(
            format!("register operand `{name}`"),
            "instruction does not expose a register operand with this name",
        )
    }

    pub fn missing_memory_operand(index: usize) -> Self {
        Self::new(
            format!("memory operand #{index}"),
            "instruction does not expose a memory operand with this index",
        )
    }
}

impl Display for OperandAccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.target, self.message)
    }
}

impl std::error::Error for OperandAccessError {}

/// Uniform runtime access to register and memory operands without hand-written enum matching.
pub trait RuntimeOperandAccess {
    fn register_operands(&self) -> Vec<RuntimeRegisterOperand> {
        Vec::new()
    }

    fn memory_operands(&self) -> Vec<RuntimeMemoryOperand> {
        Vec::new()
    }

    fn set_register_operand(
        &mut self,
        operand_name: &str,
        _register: RuntimeRegisterAssignment,
    ) -> Result<bool, OperandAccessError> {
        Err(OperandAccessError::missing_register_operand(operand_name))
    }

    fn set_memory_operand(
        &mut self,
        index: usize,
        _patch: RuntimeMemoryOperandPatch,
    ) -> Result<bool, OperandAccessError> {
        Err(OperandAccessError::missing_memory_operand(index))
    }

    fn set_memory_base_register(
        &mut self,
        index: usize,
        register: RuntimeRegisterAssignment,
    ) -> Result<bool, OperandAccessError> {
        self.set_memory_operand(
            index,
            RuntimeMemoryOperandPatch {
                base_register: Some(register),
                offset_value: None,
            },
        )
    }

    fn set_memory_offset_value(
        &mut self,
        index: usize,
        offset_value: i64,
    ) -> Result<bool, OperandAccessError> {
        self.set_memory_operand(
            index,
            RuntimeMemoryOperandPatch {
                base_register: None,
                offset_value: Some(offset_value),
            },
        )
    }
}

/// Trait for mutating numeric operands while keeping register numbers stable.
pub trait NumericOperandMutation {
    /// Attempt to mutate one or more numeric operands in-place.
    /// Returns true if any operand was changed.
    fn mutate_numeric_operands<R: rand::Rng>(&mut self, rng: &mut R, config: &RandomConfig)
    -> bool;
}

impl NumericOperandMutation for bool {
    fn mutate_numeric_operands<R: rand::Rng>(
        &mut self,
        rng: &mut R,
        _config: &RandomConfig,
    ) -> bool {
        let original = *self;
        *self = rng.random();
        *self != original
    }
}

pub fn sample_signed_value<R: rand::Rng>(rng: &mut R, min: i64, max: i64, bits: u8) -> i64 {
    let bounds = [
        0i64,
        1,
        -1,
        2,
        -2,
        0x7f,
        -0x80,
        0x80,
        -0x81,
        0x7ff,
        -0x800,
        0x800,
        -0x801,
        0x7fff,
        -0x8000,
        0x8000,
        -0x8001,
        0x7fffffff,
        -0x80000000,
        0x80000000,
    ];
    let mut candidates: Vec<i64> = bounds
        .iter()
        .copied()
        .filter(|v| *v >= min && *v <= max)
        .collect();

    if bits > 0 && bits <= 63 {
        let high = (1i64 << (bits - 1)) - 1;
        let low = -(1i64 << (bits - 1));
        for &v in &[low, low + 1, high - 1, high] {
            if v >= min && v <= max {
                candidates.push(v);
            }
        }
    }

    if !candidates.is_empty() && rng.random_ratio(2, 5) {
        if let Some(choice) = candidates.choose(rng) {
            return *choice;
        }
    }

    if min == max {
        return min;
    }
    rng.random_range(min..=max)
}

pub fn sample_unsigned_value<R: rand::Rng>(rng: &mut R, min: u64, max: u64, bits: u8) -> u64 {
    let bounds = [
        0u64, 1, 2, 3, 0x7f, 0x80, 0xff, 0x100, 0x7ff, 0x800, 0xfff, 0x1000, 0x7fff, 0x8000,
        0xffff, 0x1_0000, 0x7fffffff, 0x80000000, 0xffffffff,
    ];
    let mut candidates: Vec<u64> = bounds
        .iter()
        .copied()
        .filter(|v| *v >= min && *v <= max)
        .collect();

    if bits > 0 && bits <= 63 {
        let high = (1u64 << bits) - 1;
        for &v in &[high, high.saturating_sub(1)] {
            if v >= min && v <= max {
                candidates.push(v);
            }
        }
    }

    if !candidates.is_empty() && rng.random_ratio(2, 5) {
        if let Some(choice) = candidates.choose(rng) {
            return *choice;
        }
    }

    if min == max {
        return min;
    }
    rng.random_range(min..=max)
}

pub fn sample_shamt_value<R: rand::Rng>(rng: &mut R, min: u64, max: u64, bits: u8) -> u64 {
    let mut candidates = vec![0u64, 1, 2, 3, 4];

    if bits > 0 && bits < 64 {
        let max_bits = (1u64 << bits) - 1;
        let half = 1u64 << (bits.saturating_sub(1));
        candidates.extend_from_slice(&[
            max_bits,
            max_bits.saturating_sub(1),
            half,
            half.saturating_sub(1),
            max_bits / 2,
        ]);
    }

    candidates.retain(|v| *v >= min && *v <= max);
    candidates.sort_unstable();
    candidates.dedup();

    if !candidates.is_empty() && rng.random_ratio(3, 5) {
        return *candidates.choose(rng).unwrap();
    }

    if min == max {
        return min;
    }
    rng.random_range(min..=max)
}

pub fn sample_compressed_signed_immediate<R: rand::Rng>(
    rng: &mut R,
    min: i64,
    max: i64,
    bits: u8,
) -> i64 {
    let mut candidates = vec![0i64, 1, -1, 2, -2, 4, -4, 8, -8, 16, -16];

    if bits > 0 && bits <= 63 {
        let high = (1i64 << (bits - 1)) - 1;
        let low = -(1i64 << (bits - 1));
        candidates.extend_from_slice(&[low, low + 1, high - 1, high]);
    }

    for step in [2i64, 4, 8, 16] {
        for &mul in &[1i64, -1] {
            let v = step * mul;
            candidates.push(v);
        }
    }

    candidates.retain(|v| *v >= min && *v <= max);
    candidates.sort_unstable();
    candidates.dedup();

    if !candidates.is_empty() && rng.random_ratio(3, 5) {
        return *candidates.choose(rng).unwrap();
    }

    if min == max {
        return min;
    }
    rng.random_range(min..=max)
}

pub fn sample_compressed_unsigned_immediate<R: rand::Rng>(
    rng: &mut R,
    min: u64,
    max: u64,
    bits: u8,
) -> u64 {
    let mut candidates = vec![0u64, 1, 2, 3, 4, 8, 16, 32, 64];

    if bits > 0 && bits < 64 {
        let max_bits = (1u64 << bits) - 1;
        candidates.extend_from_slice(&[max_bits, max_bits.saturating_sub(1)]);
    }

    for step in [2u64, 4, 8, 16] {
        candidates.push(step);
        candidates.push(step.saturating_mul(2));
    }

    candidates.retain(|v| *v >= min && *v <= max);
    candidates.sort_unstable();
    candidates.dedup();

    if !candidates.is_empty() && rng.random_ratio(3, 5) {
        return *candidates.choose(rng).unwrap();
    }

    if min == max {
        return min;
    }
    rng.random_range(min..=max)
}

fn sign_extend(value: u64, bits: u8) -> i64 {
    if bits == 0 || bits >= 64 {
        return value as i64;
    }
    let sign_bit = 1u64 << (bits - 1);
    let mask = (1u64 << bits) - 1;
    let v = value & mask;
    if v & sign_bit != 0 {
        (v | (!mask)) as i64
    } else {
        v as i64
    }
}

pub fn sample_vector_signed_immediate<R: rand::Rng>(
    rng: &mut R,
    min: i64,
    max: i64,
    bits: u8,
    config: &RandomConfig,
) -> i64 {
    let mut candidates = vec![0i64, 1, -1, 2, -2];
    if bits > 0 && bits < 64 {
        let max_val = (1i64 << (bits - 1)) - 1;
        let min_val = -(1i64 << (bits - 1));
        for &v in &[min_val, min_val + 1, max_val - 1, max_val] {
            candidates.push(v);
        }
        let mask = (1u64 << bits) - 1;
        let patterns = [0x55u64, 0xAAu64, mask, mask.saturating_sub(1)];
        for &pat in &patterns {
            candidates.push(sign_extend(pat, bits));
        }
    }

    candidates.retain(|v| *v >= min && *v <= max);

    // Use the configured edge-case probability instead of a hard-coded `3/5`.
    let use_boundary = if config.edge_case_probability <= 0.0 {
        false
    } else if config.edge_case_probability >= 1.0 {
        !candidates.is_empty()
    } else {
        !candidates.is_empty() && rng.random_range(0.0..1.0) < config.edge_case_probability
    };

    if use_boundary {
        return *candidates.choose(rng).unwrap();
    }

    if min == max {
        return min;
    }
    rng.random_range(min..=max)
}

pub fn sample_vector_unsigned_immediate<R: rand::Rng>(
    rng: &mut R,
    min: u64,
    max: u64,
    bits: u8,
    config: &RandomConfig,
) -> u64 {
    let mut candidates = vec![0u64, 1, 2, 3];
    if bits > 0 && bits < 64 {
        let max_val = (1u64 << bits) - 1;
        candidates.push(max_val);
        candidates.push(max_val.saturating_sub(1));
        let mask = max_val;
        let patterns = [0x55u64, 0xAAu64, 0x0Fu64, 0xF0u64];
        for &pat in &patterns {
            candidates.push(pat & mask);
        }
    }

    candidates.retain(|v| *v >= min && *v <= max);

    // Use the configured edge-case probability instead of a hard-coded `3/5`.
    let use_boundary = if config.edge_case_probability <= 0.0 {
        false
    } else if config.edge_case_probability >= 1.0 {
        !candidates.is_empty()
    } else {
        !candidates.is_empty() && rng.random_range(0.0..1.0) < config.edge_case_probability
    };

    if use_boundary {
        return *candidates.choose(rng).unwrap();
    }

    if min == max {
        return min;
    }
    rng.random_range(min..=max)
}

fn format_nan_payload(mantissa: u64) -> u64 {
    let payload = mantissa & 0x000f_ffff_ffff_ffff;
    0x7ff0_0000_0000_0000u64 | payload | 0x0008_0000_0000_0000u64
}

pub fn sample_float_bits<R: rand::Rng>(rng: &mut R, width_bits: u8, config: &RandomConfig) -> u64 {
    if width_bits == 32 {
        let specials: [u32; 10] = [
            0x0000_0000, // +0.0
            0x8000_0000, // -0.0
            0x3f80_0000, // +1.0
            0xbf80_0000, // -1.0
            0x7f80_0000, // +Inf
            0xff80_0000, // -Inf
            0x7fc0_0000, // NaN
            0x0080_0000, // smallest normal
            0x007f_ffff, // largest subnormal
            0x0000_0001, // smallest subnormal
        ];

        // Use the configured edge-case probability.
        let use_boundary = if config.edge_case_probability <= 0.0 {
            false
        } else if config.edge_case_probability >= 1.0 {
            true
        } else {
            rng.random_range(0.0..1.0) < config.edge_case_probability
        };

        if use_boundary {
            return *specials.choose(rng).unwrap() as u64;
        }
        return rng.random::<u32>() as u64;
    }

    if width_bits == 64 {
        let specials: [u64; 12] = [
            0x0000_0000_0000_0000, // +0.0
            0x8000_0000_0000_0000, // -0.0
            0x3ff0_0000_0000_0000, // +1.0
            0xbff0_0000_0000_0000, // -1.0
            0x7ff0_0000_0000_0000, // +Inf
            0xfff0_0000_0000_0000, // -Inf
            0x7ff8_0000_0000_0000, // NaN
            0x0010_0000_0000_0000, // smallest normal
            0x000f_ffff_ffff_ffff, // largest subnormal
            0x0000_0000_0000_0001, // smallest subnormal
            0x7ff0_0000_0000_0001, // NaN with payload
            0x7fe0_0000_0000_0000, // near max normal
        ];

        // Use the configured edge-case probability.
        let use_boundary = if config.edge_case_probability <= 0.0 {
            false
        } else if config.edge_case_probability >= 1.0 {
            true
        } else {
            rng.random_range(0.0..1.0) < config.edge_case_probability
        };

        if use_boundary {
            // Generate a random NaN payload with 20% probability.
            if rng.random_ratio(1, 5) {
                let mantissa = rng.random::<u64>();
                return format_nan_payload(mantissa);
            }
            return *specials.choose(rng).unwrap();
        }
        return rng.random::<u64>();
    }

    rng.random::<u64>()
}

pub fn sample_vector_pattern<R: rand::Rng>(rng: &mut R, elem_width_bits: u8) -> u64 {
    let base = match rng.random_range(0u8..=5u8) {
        0 => 0u64,
        1 => u64::MAX,
        2 => 0x5555_5555_5555_5555,
        3 => 0xaaaa_aaaa_aaaa_aaaa,
        4 => 0x0f0f_0f0f_0f0f_0f0f,
        _ => rng.random::<u64>(),
    };

    if elem_width_bits >= 64 {
        return base;
    }
    let mask = if elem_width_bits == 0 {
        0u64
    } else {
        (1u64 << elem_width_bits) - 1
    };
    base & mask
}

fn mutate_validated_i32<V, R>(value: &mut V, rng: &mut R, range_start: i32, range_end: i32) -> bool
where
    V: ValidatedValue<i32>,
    R: rand::Rng,
{
    if range_start > range_end {
        return false;
    }

    let current = value.get();
    let strategy = rng.random_range(0u8..=4u8);
    let mut candidate = match strategy {
        0 => {
            let delta: i32 = rng.random_range(-16..=16);
            current.saturating_add(delta)
        }
        1 => current.saturating_add(1),
        2 => current.saturating_sub(1),
        3 => current.wrapping_neg(),
        _ => {
            let bit = rng.random_range(0u32..=15u32);
            current ^ (1i32 << bit)
        }
    };

    if candidate < range_start || candidate > range_end {
        candidate = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
    }

    if candidate == current {
        let random_value = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
        if random_value == current {
            return false;
        }
        candidate = random_value;
    }

    if V::FORBIDDEN.contains(&candidate) {
        return false;
    }
    if V::ODD_ONLY && candidate % 2 == 0 {
        return false;
    }
    if let Some(multiple) = V::MULTIPLE_OF {
        if multiple != 0 && candidate % multiple != 0 {
            return false;
        }
    }

    value.set(candidate).is_ok()
}

fn mutate_validated_u32<V, R>(value: &mut V, rng: &mut R, range_start: u32, range_end: u32) -> bool
where
    V: ValidatedValue<u32>,
    R: rand::Rng,
{
    if range_start > range_end {
        return false;
    }

    let current = value.get();
    let strategy = rng.random_range(0u8..=4u8);
    let mut candidate = match strategy {
        0 => {
            let delta: i32 = rng.random_range(-16..=16);
            if delta >= 0 {
                current.saturating_add(delta as u32)
            } else {
                current.saturating_sub((-delta) as u32)
            }
        }
        1 => current.saturating_add(1),
        2 => current.saturating_sub(1),
        3 => current,
        _ => {
            let bit = rng.random_range(0u32..=15u32);
            current ^ (1u32 << bit)
        }
    };

    if candidate < range_start || candidate > range_end {
        candidate = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
    }

    if candidate == current {
        let random_value = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
        if random_value == current {
            return false;
        }
        candidate = random_value;
    }

    if V::FORBIDDEN.contains(&candidate) {
        return false;
    }
    if V::ODD_ONLY && candidate % 2 == 0 {
        return false;
    }
    if let Some(multiple) = V::MULTIPLE_OF {
        if multiple != 0 && candidate % multiple != 0 {
            return false;
        }
    }

    value.set(candidate).is_ok()
}

fn mutate_validated_u16<V, R>(value: &mut V, rng: &mut R, range_start: u16, range_end: u16) -> bool
where
    V: ValidatedValue<u16>,
    R: rand::Rng,
{
    if range_start > range_end {
        return false;
    }

    let current = value.get();
    let strategy = rng.random_range(0u8..=4u8);
    let mut candidate = match strategy {
        0 => {
            let delta: i16 = rng.random_range(-16..=16);
            if delta >= 0 {
                current.saturating_add(delta as u16)
            } else {
                current.saturating_sub((-delta) as u16)
            }
        }
        1 => current.saturating_add(1),
        2 => current.saturating_sub(1),
        3 => current,
        _ => {
            let bit = rng.random_range(0u32..=15u32);
            current ^ (1u16 << bit)
        }
    };

    if candidate < range_start || candidate > range_end {
        candidate = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
    }

    if candidate == current {
        let random_value = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
        if random_value == current {
            return false;
        }
        candidate = random_value;
    }

    if V::FORBIDDEN.contains(&candidate) {
        return false;
    }
    if V::ODD_ONLY && candidate % 2 == 0 {
        return false;
    }
    if let Some(multiple) = V::MULTIPLE_OF {
        if multiple != 0 && candidate % multiple != 0 {
            return false;
        }
    }

    value.set(candidate).is_ok()
}

fn mutate_validated_u8<V, R>(value: &mut V, rng: &mut R, range_start: u8, range_end: u8) -> bool
where
    V: ValidatedValue<u8>,
    R: rand::Rng,
{
    if range_start > range_end {
        return false;
    }

    let current = value.get();
    let strategy = rng.random_range(0u8..=4u8);
    let mut candidate = match strategy {
        0 => {
            let delta: i8 = rng.random_range(-16..=16);
            if delta >= 0 {
                current.saturating_add(delta as u8)
            } else {
                current.saturating_sub((-delta) as u8)
            }
        }
        1 => current.saturating_add(1),
        2 => current.saturating_sub(1),
        3 => current,
        _ => {
            let bit = rng.random_range(0u32..=7u32);
            current ^ (1u8 << bit)
        }
    };

    if candidate < range_start || candidate > range_end {
        candidate = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
    }

    if candidate == current {
        let random_value = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
        if random_value == current {
            return false;
        }
        candidate = random_value;
    }

    if V::FORBIDDEN.contains(&candidate) {
        return false;
    }
    if V::ODD_ONLY && candidate % 2 == 0 {
        return false;
    }
    if let Some(multiple) = V::MULTIPLE_OF {
        if multiple != 0 && candidate % multiple != 0 {
            return false;
        }
    }

    value.set(candidate).is_ok()
}

pub fn mutate_validated_i32_with_config<V, R>(
    value: &mut V,
    rng: &mut R,
    config: &RandomConfig,
    is_memory_aware: bool,
) -> bool
where
    V: ValidatedValue<i32>,
    R: rand::Rng,
{
    let (mut min_val, mut max_val) = (V::MIN, V::MAX);
    if is_memory_aware {
        let (config_min, config_max) = config.memory_access_config.memory_offset_immediate_range;
        if config_min > min_val as i64 {
            min_val = config_min as i32;
        }
        if config_max < max_val as i64 {
            max_val = config_max as i32;
        }
    }

    mutate_validated_i32(value, rng, min_val, max_val)
}

pub fn mutate_validated_u32_with_config<V, R>(
    value: &mut V,
    rng: &mut R,
    config: &RandomConfig,
    is_memory_aware: bool,
) -> bool
where
    V: ValidatedValue<u32>,
    R: rand::Rng,
{
    let (mut min_val, mut max_val) = (V::MIN, V::MAX);
    if is_memory_aware {
        let (config_min, config_max) = config.memory_access_config.memory_offset_immediate_range;
        if config_min > min_val as i64 {
            min_val = config_min.max(0) as u32;
        }
        if config_max < max_val as i64 {
            if config_max < 0 {
                return false;
            }
            max_val = config_max as u32;
        }
    }

    mutate_validated_u32(value, rng, min_val, max_val)
}

fn configured_signed_random_bounds<V>(
    config: &RandomConfig,
) -> Result<(i64, i64), RandomGenerationError>
where
    V: ValidatedValueRandomRange<i32>,
{
    let (min_val, max_val) =
        <V as ValidatedValueRandomRange<i32>>::configured_random_range(config)?;
    Ok((min_val as i64, max_val as i64))
}

fn configured_unsigned_random_bounds<V>(
    config: &RandomConfig,
) -> Result<(u64, u64), RandomGenerationError>
where
    V: ValidatedValueRandomRange<u32>,
{
    let (min_val, max_val) =
        <V as ValidatedValueRandomRange<u32>>::configured_random_range(config)?;
    Ok((min_val as u64, max_val as u64))
}

fn random_validated_signed_with_sampler<V, R, S>(
    rng: &mut R,
    config: &RandomConfig,
    ty_name: &'static str,
    sampler: S,
) -> Result<V, RandomGenerationError>
where
    V: ValidatedValue<i32> + ValidatedValueRandomRange<i32>,
    V::Error: ToString,
    R: rand::Rng,
    S: Fn(&mut R, i64, i64) -> i64,
{
    let (min_val, max_val) = configured_signed_random_bounds::<V>(config)?;
    if min_val > max_val {
        return Err(RandomGenerationError::new(
            ty_name,
            format!("invalid combined range [{}, {}]", min_val, max_val),
        ));
    }

    const MAX_ATTEMPTS: usize = 10_000;
    let mut last_error: Option<String> = None;
    for _ in 0..MAX_ATTEMPTS {
        let candidate = sampler(rng, min_val, max_val) as i32;
        if V::FORBIDDEN.contains(&candidate) {
            continue;
        }
        if V::ODD_ONLY && candidate % 2 == 0 {
            continue;
        }
        if let Some(multiple) = V::MULTIPLE_OF {
            if multiple != 0 && candidate % multiple != 0 {
                continue;
            }
        }
        match V::new(candidate) {
            Ok(value) => return Ok(value),
            Err(err) => last_error = Some(err.to_string()),
        }
    }

    Err(RandomGenerationError::exhausted(
        ty_name,
        MAX_ATTEMPTS,
        last_error,
    ))
}

fn mutate_validated_signed_with_sampler<V, R, S>(
    value: &mut V,
    rng: &mut R,
    config: &RandomConfig,
    sampler: S,
) -> bool
where
    V: ValidatedValue<i32> + ValidatedValueRandomRange<i32>,
    R: rand::Rng,
    S: Fn(&mut R, i64, i64) -> i64,
{
    let (min_val, max_val) = match configured_signed_random_bounds::<V>(config) {
        Ok(range) => range,
        Err(_) => return false,
    };
    if min_val > max_val {
        return false;
    }

    const MAX_ATTEMPTS: usize = 256;
    for _ in 0..MAX_ATTEMPTS {
        let candidate = sampler(rng, min_val, max_val) as i32;
        if V::FORBIDDEN.contains(&candidate) {
            continue;
        }
        if V::ODD_ONLY && candidate % 2 == 0 {
            continue;
        }
        if let Some(multiple) = V::MULTIPLE_OF {
            if multiple != 0 && candidate % multiple != 0 {
                continue;
            }
        }
        if value.set(candidate).is_ok() {
            return true;
        }
    }

    false
}

fn random_validated_unsigned_with_sampler<V, R, S>(
    rng: &mut R,
    config: &RandomConfig,
    ty_name: &'static str,
    sampler: S,
) -> Result<V, RandomGenerationError>
where
    V: ValidatedValue<u32> + ValidatedValueRandomRange<u32>,
    V::Error: ToString,
    R: rand::Rng,
    S: Fn(&mut R, u64, u64) -> u64,
{
    let (min_u, max_u) = configured_unsigned_random_bounds::<V>(config)?;
    if min_u > max_u {
        return Err(RandomGenerationError::new(
            ty_name,
            format!("invalid combined range [{}, {}]", min_u, max_u),
        ));
    }

    const MAX_ATTEMPTS: usize = 10_000;
    let mut last_error: Option<String> = None;
    for _ in 0..MAX_ATTEMPTS {
        let candidate = sampler(rng, min_u, max_u) as u32;
        if V::FORBIDDEN.contains(&candidate) {
            continue;
        }
        if V::ODD_ONLY && candidate % 2 == 0 {
            continue;
        }
        if let Some(multiple) = V::MULTIPLE_OF {
            if multiple != 0 && candidate % multiple != 0 {
                continue;
            }
        }
        match V::new(candidate) {
            Ok(value) => return Ok(value),
            Err(err) => last_error = Some(err.to_string()),
        }
    }

    Err(RandomGenerationError::exhausted(
        ty_name,
        MAX_ATTEMPTS,
        last_error,
    ))
}

fn mutate_validated_unsigned_with_sampler<V, R, S>(
    value: &mut V,
    rng: &mut R,
    config: &RandomConfig,
    sampler: S,
) -> bool
where
    V: ValidatedValue<u32> + ValidatedValueRandomRange<u32>,
    R: rand::Rng,
    S: Fn(&mut R, u64, u64) -> u64,
{
    let (min_u, max_u) = match configured_unsigned_random_bounds::<V>(config) {
        Ok(range) => range,
        Err(_) => return false,
    };
    if min_u > max_u {
        return false;
    }

    const MAX_ATTEMPTS: usize = 256;
    for _ in 0..MAX_ATTEMPTS {
        let candidate = sampler(rng, min_u, max_u) as u32;
        if V::FORBIDDEN.contains(&candidate) {
            continue;
        }
        if V::ODD_ONLY && candidate % 2 == 0 {
            continue;
        }
        if let Some(multiple) = V::MULTIPLE_OF {
            if multiple != 0 && candidate % multiple != 0 {
                continue;
            }
        }
        if value.set(candidate).is_ok() {
            return true;
        }
    }

    false
}

fn random_validated_fixed_i32<V>(
    ty_name: &'static str,
    value: i32,
) -> Result<V, RandomGenerationError>
where
    V: ValidatedValue<i32>,
    V::Error: ToString,
{
    V::new(value).map_err(|err| RandomGenerationError::new(ty_name, err.to_string()))
}

fn mutate_validated_fixed_i32<V>(target: &mut V, value: i32) -> bool
where
    V: ValidatedValue<i32>,
{
    target.set(value).is_ok()
}

/// Common trait for validated value types
pub trait ValidatedValue<T: 'static> {
    const MIN: T;
    const MAX: T;
    const MULTIPLE_OF: Option<T> = None;
    const FORBIDDEN: &'static [T] = &[];
    const ODD_ONLY: bool = false;
    type Error;
    fn new(value: T) -> Result<Self, Self::Error>
    where
        Self: Sized;
    fn get(&self) -> T;
    fn set(&mut self, value: T) -> Result<(), Self::Error>;
}

/// Runtime hook describing how a validated newtype should derive its random range
/// from `RandomConfig`.
pub trait ValidatedValueRandomRange<T: 'static>: ValidatedValue<T> {
    fn configured_random_range(config: &RandomConfig) -> Result<(T, T), RandomGenerationError>;
}

// --- Basic register and immediate types ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RegisterBank {
    Integer,
    FloatingPoint,
    Vector,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RegisterRenderStyle {
    Integer,
    FloatingPoint,
    Vector,
    SavedInteger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RegisterRandomSource {
    IntegerRegisterRange,
    FloatingPointRegisterRange,
    VectorRegisterRange,
    MemoryRegisterNumberRange,
}

/// Shared register profile metadata.
///
/// This keeps storage layout, display style, physical-register mapping, and
/// random-source configuration in one place so public register types do not
/// have to duplicate the same implementation.
pub trait RegisterProfile: 'static {
    const TYPE_NAME: &'static str;
    const NAME: &'static str;
    const BANK: RegisterBank;
    const RENDER_STYLE: RegisterRenderStyle;
    const MIN: u8;
    const MAX: u8;
    const FORBIDDEN: &'static [u8] = &[];
    const MULTIPLE_OF: Option<u8> = None;
    const ODD_ONLY: bool = false;
    const RANDOM_SOURCE: Option<RegisterRandomSource>;

    fn physical_index(value: u8) -> u8 {
        value
    }
}

/// Architectural register value with pluggable profile metadata.
///
/// Public register types differ only by profile; the stored representation is
/// still a single `u8`.
pub struct Register<P: RegisterProfile>(u8, PhantomData<fn() -> P>);

impl<P: RegisterProfile> Clone for Register<P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P: RegisterProfile> Copy for Register<P> {}

impl<P: RegisterProfile> PartialEq for Register<P> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<P: RegisterProfile> Eq for Register<P> {}

impl<P: RegisterProfile> std::hash::Hash for Register<P> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<P: RegisterProfile> fmt::Debug for Register<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple(P::TYPE_NAME).field(&self.0).finish()
    }
}

impl<P: RegisterProfile> Serialize for Register<P> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.0.serialize(serializer)
    }
}

impl<'de, P: RegisterProfile> Deserialize<'de> for Register<P> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = u8::deserialize(deserializer)?;
        Self::new(value).map_err(serde::de::Error::custom)
    }
}

impl<P: RegisterProfile> Register<P> {
    pub const fn encoded_value(self) -> u8 {
        self.0
    }

    pub fn physical_index(self) -> u8 {
        P::physical_index(self.0)
    }

    fn available_values(config: &RandomConfig) -> Result<Vec<u8>, RandomGenerationError> {
        let mut values: Vec<u8> = (P::MIN..=P::MAX)
            .filter(|value| !P::FORBIDDEN.contains(value))
            .filter(|value| match P::MULTIPLE_OF {
                Some(multiple) => *value % multiple == 0,
                None => true,
            })
            .filter(|value| !P::ODD_ONLY || *value % 2 == 1)
            .collect();

        if let Some(source) = P::RANDOM_SOURCE {
            let (config_min, config_max, invalid_message) = match source {
                RegisterRandomSource::IntegerRegisterRange => {
                    let (min, max) = config.register_operand_config.integer_register_number_range;
                    (min, max, format!("invalid configured range {min}..={max}"))
                }
                RegisterRandomSource::FloatingPointRegisterRange => {
                    let (min, max) = config
                        .register_operand_config
                        .floating_point_register_number_range;
                    (min, max, format!("invalid configured range {min}..={max}"))
                }
                RegisterRandomSource::VectorRegisterRange => {
                    let (min, max) = config.register_operand_config.vector_register_number_range;
                    (min, max, format!("invalid configured range {min}..={max}"))
                }
                RegisterRandomSource::MemoryRegisterNumberRange => {
                    let (min, max) = config
                        .memory_access_config
                        .memory_base_register_number_range;
                    (min, max, format!("invalid configured range {min}..={max}"))
                }
            };

            if config_min > config_max {
                return Err(RandomGenerationError::new(P::TYPE_NAME, invalid_message));
            }

            values.retain(|value| {
                let physical_index = P::physical_index(*value);
                (config_min..=config_max).contains(&physical_index)
            });

            if values.is_empty() {
                let overlap_message = match source {
                    RegisterRandomSource::IntegerRegisterRange => format!(
                        "no {} values overlap with configured integer register range (x{}-x{})",
                        P::TYPE_NAME,
                        config_min,
                        config_max
                    ),
                    RegisterRandomSource::FloatingPointRegisterRange => format!(
                        "no {} values overlap with configured floating-point register range (f{}-f{})",
                        P::TYPE_NAME,
                        config_min,
                        config_max
                    ),
                    RegisterRandomSource::VectorRegisterRange => format!(
                        "no {} values overlap with configured vector register range (v{}-v{})",
                        P::TYPE_NAME,
                        config_min,
                        config_max
                    ),
                    RegisterRandomSource::MemoryRegisterNumberRange => {
                        if P::MIN == 8 && P::MAX == 15 {
                            format!(
                                "no intersection between compressed register range (x8-x15) and configured range (x{}-x{})",
                                config_min, config_max
                            )
                        } else {
                            format!(
                                "no {} values overlap with configured memory register range (x{}-x{})",
                                P::TYPE_NAME,
                                config_min,
                                config_max
                            )
                        }
                    }
                };

                return Err(RandomGenerationError::new(P::TYPE_NAME, overlap_message));
            }
        }

        Ok(values)
    }
}

impl<P: RegisterProfile> ValidatedValue<u8> for Register<P> {
    const MIN: u8 = P::MIN;
    const MAX: u8 = P::MAX;
    const MULTIPLE_OF: Option<u8> = P::MULTIPLE_OF;
    const FORBIDDEN: &'static [u8] = P::FORBIDDEN;
    const ODD_ONLY: bool = P::ODD_ONLY;
    type Error = String;

    fn new(value: u8) -> Result<Self, Self::Error> {
        if Self::FORBIDDEN.contains(&value) {
            return Err(format!(
                "{} value {} is forbidden for this register profile",
                P::NAME,
                value
            ));
        }

        if let Some(multiple) = Self::MULTIPLE_OF {
            if value % multiple != 0 {
                return Err(format!("{} must be a multiple of {}", P::NAME, multiple));
            }
        }

        if Self::ODD_ONLY && value % 2 == 0 {
            return Err(format!("{} must be odd", P::NAME));
        }

        if value < Self::MIN || value > Self::MAX {
            return Err(format!(
                "{} {} exceeds range ({} to {})",
                P::NAME,
                value,
                Self::MIN,
                Self::MAX
            ));
        }

        Ok(Self(value, PhantomData))
    }

    fn get(&self) -> u8 {
        self.0
    }

    fn set(&mut self, value: u8) -> Result<(), Self::Error> {
        *self = Self::new(value)?;
        Ok(())
    }
}

impl<P: RegisterProfile> Display for Register<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match P::RENDER_STYLE {
            RegisterRenderStyle::Integer => write!(f, "x{}", self.0),
            RegisterRenderStyle::FloatingPoint => write!(f, "f{}", self.0),
            RegisterRenderStyle::Vector => write!(f, "v{}", self.0),
            RegisterRenderStyle::SavedInteger => write!(f, "s{}", self.0),
        }
    }
}

impl<P: RegisterProfile> ParseAsmOperand for Register<P> {
    fn parse_asm_operand(input: &str) -> Result<Self, AsmParseError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(AsmParseError::empty_input(P::TYPE_NAME));
        }

        let prefix = match P::RENDER_STYLE {
            RegisterRenderStyle::Integer => "x",
            RegisterRenderStyle::FloatingPoint => "f",
            RegisterRenderStyle::Vector => "v",
            RegisterRenderStyle::SavedInteger => "s",
        };

        let value_text = trimmed.strip_prefix(prefix).ok_or_else(|| {
            AsmParseError::invalid_operand(
                P::TYPE_NAME,
                format!("expected register with `{prefix}` prefix, got `{trimmed}`"),
            )
        })?;
        let value = <u8 as AsmScalar>::parse_asm_scalar(value_text)?;
        Self::new(value).map_err(|err| AsmParseError::invalid_operand(P::TYPE_NAME, err))
    }
}

impl<P: RegisterProfile> Random for Register<P> {
    type Output = Self;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        let available = Self::available_values(config)?;

        let use_boundary_value = if config.edge_case_probability <= 0.0 {
            false
        } else if config.edge_case_probability >= 1.0 {
            true
        } else {
            rng.random_range(0.0..1.0) < config.edge_case_probability
        };

        let choice = if use_boundary_value {
            let mut boundary_candidates =
                vec![*available.first().unwrap(), *available.last().unwrap()];
            if let Some(mid) = available.get(available.len() / 2) {
                boundary_candidates.push(*mid);
            }
            boundary_candidates.sort_unstable();
            boundary_candidates.dedup();
            *boundary_candidates.choose(rng).unwrap()
        } else {
            *available.choose(rng).unwrap()
        };

        Self::new(choice).map_err(|err| RandomGenerationError::new(P::TYPE_NAME, err))
    }
}

impl<P: RegisterProfile> MemoryAware for Register<P> {
    fn is_memory_aware() -> bool {
        false
    }
}

impl<P: RegisterProfile> NumericOperandMutation for Register<P> {
    fn mutate_numeric_operands<R: rand::Rng>(
        &mut self,
        rng: &mut R,
        config: &RandomConfig,
    ) -> bool {
        if let Ok(new_value) = Self::random_with_rng(rng, config) {
            let changed = new_value != *self;
            *self = new_value;
            return changed;
        }
        false
    }
}

/// Common register trait for future schema-driven codegen.
///
/// This leaves one uniform interface for future schema-driven code generation
/// so upper layers only need to care about the bank and physical register
/// number rather than a specific public alias type.
pub trait ArchitecturalRegister {
    const BANK: RegisterBank;

    fn encoded_value(self) -> u8;
    fn physical_index(self) -> u8;
}

impl<P: RegisterProfile> ArchitecturalRegister for Register<P> {
    const BANK: RegisterBank = P::BANK;

    fn encoded_value(self) -> u8 {
        self.encoded_value()
    }

    fn physical_index(self) -> u8 {
        self.physical_index()
    }
}

const SAVED_INTEGER_REGISTER_TO_X: [u8; 12] = [8, 9, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27];
const COMPRESSED_SAVED_INTEGER_REGISTER_TO_X: [u8; 8] = [8, 9, 18, 19, 20, 21, 22, 23];

pub struct IntegerRegisterProfile;
impl RegisterProfile for IntegerRegisterProfile {
    const TYPE_NAME: &'static str = "IntegerRegister";
    const NAME: &'static str = "Integer register";
    const BANK: RegisterBank = RegisterBank::Integer;
    const RENDER_STYLE: RegisterRenderStyle = RegisterRenderStyle::Integer;
    const MIN: u8 = 0;
    const MAX: u8 = 31;
    const RANDOM_SOURCE: Option<RegisterRandomSource> =
        Some(RegisterRandomSource::IntegerRegisterRange);
}

pub struct BaseAddressRegisterProfile;
impl RegisterProfile for BaseAddressRegisterProfile {
    const TYPE_NAME: &'static str = "BaseAddressRegister";
    const NAME: &'static str = "Base address register";
    const BANK: RegisterBank = RegisterBank::Integer;
    const RENDER_STYLE: RegisterRenderStyle = RegisterRenderStyle::Integer;
    const MIN: u8 = 0;
    const MAX: u8 = 31;
    const RANDOM_SOURCE: Option<RegisterRandomSource> =
        Some(RegisterRandomSource::MemoryRegisterNumberRange);
}

pub struct CompressedBaseAddressRegisterProfile;
impl RegisterProfile for CompressedBaseAddressRegisterProfile {
    const TYPE_NAME: &'static str = "CompressedBaseAddressRegister";
    const NAME: &'static str = "Compressed base address register";
    const BANK: RegisterBank = RegisterBank::Integer;
    const RENDER_STYLE: RegisterRenderStyle = RegisterRenderStyle::Integer;
    const MIN: u8 = 8;
    const MAX: u8 = 15;
    const RANDOM_SOURCE: Option<RegisterRandomSource> =
        Some(RegisterRandomSource::MemoryRegisterNumberRange);
}

pub struct SavedIntegerRegisterProfile;
impl RegisterProfile for SavedIntegerRegisterProfile {
    const TYPE_NAME: &'static str = "SavedIntegerRegister";
    const NAME: &'static str = "Saved Integer register";
    const BANK: RegisterBank = RegisterBank::Integer;
    const RENDER_STYLE: RegisterRenderStyle = RegisterRenderStyle::SavedInteger;
    const MIN: u8 = 0;
    const MAX: u8 = 11;
    const RANDOM_SOURCE: Option<RegisterRandomSource> =
        Some(RegisterRandomSource::IntegerRegisterRange);

    fn physical_index(value: u8) -> u8 {
        SAVED_INTEGER_REGISTER_TO_X[value as usize]
    }
}

pub struct CompressedSavedIntegerRegisterProfile;
impl RegisterProfile for CompressedSavedIntegerRegisterProfile {
    const TYPE_NAME: &'static str = "CompressedSavedIntegerRegister";
    const NAME: &'static str = "Compressed Saved Integer register";
    const BANK: RegisterBank = RegisterBank::Integer;
    const RENDER_STYLE: RegisterRenderStyle = RegisterRenderStyle::SavedInteger;
    const MIN: u8 = 0;
    const MAX: u8 = 7;
    const RANDOM_SOURCE: Option<RegisterRandomSource> =
        Some(RegisterRandomSource::IntegerRegisterRange);

    fn physical_index(value: u8) -> u8 {
        COMPRESSED_SAVED_INTEGER_REGISTER_TO_X[value as usize]
    }
}

pub struct FloatingPointRegisterProfile;
impl RegisterProfile for FloatingPointRegisterProfile {
    const TYPE_NAME: &'static str = "FloatingPointRegister";
    const NAME: &'static str = "Floating-point register";
    const BANK: RegisterBank = RegisterBank::FloatingPoint;
    const RENDER_STYLE: RegisterRenderStyle = RegisterRenderStyle::FloatingPoint;
    const MIN: u8 = 0;
    const MAX: u8 = 31;
    const RANDOM_SOURCE: Option<RegisterRandomSource> =
        Some(RegisterRandomSource::FloatingPointRegisterRange);
}

pub struct VectorRegisterProfile;
impl RegisterProfile for VectorRegisterProfile {
    const TYPE_NAME: &'static str = "VectorRegister";
    const NAME: &'static str = "Vector register";
    const BANK: RegisterBank = RegisterBank::Vector;
    const RENDER_STYLE: RegisterRenderStyle = RegisterRenderStyle::Vector;
    const MIN: u8 = 0;
    const MAX: u8 = 31;
    const RANDOM_SOURCE: Option<RegisterRandomSource> =
        Some(RegisterRandomSource::VectorRegisterRange);
}

pub struct CompressedIntegerRegisterProfile;
impl RegisterProfile for CompressedIntegerRegisterProfile {
    const TYPE_NAME: &'static str = "CompressedIntegerRegister";
    const NAME: &'static str = "Compressed integer register";
    const BANK: RegisterBank = RegisterBank::Integer;
    const RENDER_STYLE: RegisterRenderStyle = RegisterRenderStyle::Integer;
    const MIN: u8 = 8;
    const MAX: u8 = 15;
    const RANDOM_SOURCE: Option<RegisterRandomSource> =
        Some(RegisterRandomSource::IntegerRegisterRange);
}

pub struct CompressedFloatingPointRegisterProfile;
impl RegisterProfile for CompressedFloatingPointRegisterProfile {
    const TYPE_NAME: &'static str = "CompressedFloatingPointRegister";
    const NAME: &'static str = "Compressed floating-point register";
    const BANK: RegisterBank = RegisterBank::FloatingPoint;
    const RENDER_STYLE: RegisterRenderStyle = RegisterRenderStyle::FloatingPoint;
    const MIN: u8 = 8;
    const MAX: u8 = 15;
    const RANDOM_SOURCE: Option<RegisterRandomSource> =
        Some(RegisterRandomSource::FloatingPointRegisterRange);
}

/// Integer register identifier (x0-x31)
pub type IntegerRegister = Register<IntegerRegisterProfile>;

/// Base address register for memory access instructions (x0-x31).
/// This alias keeps the old public API while reusing the unified register implementation.
pub type BaseAddressRegister = Register<BaseAddressRegisterProfile>;

/// Compressed base address register for memory access instructions (x8-x15).
pub type CompressedBaseAddressRegister = Register<CompressedBaseAddressRegisterProfile>;

/// Saved integer register identifier (s0-s11).
pub type SavedIntegerRegister = Register<SavedIntegerRegisterProfile>;

/// Compressed saved integer register identifier (s0-s7).
pub type CompressedSavedIntegerRegister = Register<CompressedSavedIntegerRegisterProfile>;

/// Floating-point register identifier (f0-f31)
pub type FloatingPointRegister = Register<FloatingPointRegisterProfile>;

/// Vector register identifier (v0-v31)
pub type VectorRegister = Register<VectorRegisterProfile>;

/// Compressed integer register identifier (x8-x15)
pub type CompressedIntegerRegister = Register<CompressedIntegerRegisterProfile>;

/// Compressed floating-point register identifier (f8-f15)
pub type CompressedFloatingPointRegister = Register<CompressedFloatingPointRegisterProfile>;

/// Projection used by random sequence setup to recover a physical integer register.
pub trait SequenceIntegerRegisterOperand {
    fn sequence_integer_register(self) -> Option<IntegerRegister>;
}

impl<P: RegisterProfile> SequenceIntegerRegisterOperand for Register<P> {
    fn sequence_integer_register(self) -> Option<IntegerRegister> {
        if P::BANK != RegisterBank::Integer {
            return None;
        }

        IntegerRegister::new(self.physical_index()).ok()
    }
}

pub trait RuntimeRegisterOperandValue: ValidatedValue<u8> + Copy {
    const TYPE_NAME: &'static str;
    const BANK: RegisterBank;
    const RENDER_STYLE: RegisterRenderStyle;

    fn physical_number(encoded_number: u8) -> u8 {
        encoded_number
    }
}

impl<P: RegisterProfile> RuntimeRegisterOperandValue for Register<P> {
    const TYPE_NAME: &'static str = P::TYPE_NAME;
    const BANK: RegisterBank = P::BANK;
    const RENDER_STYLE: RegisterRenderStyle = P::RENDER_STYLE;

    fn physical_number(encoded_number: u8) -> u8 {
        P::physical_index(encoded_number)
    }
}

pub fn runtime_register<V: RuntimeRegisterOperandValue>(value: V) -> RuntimeRegister {
    let encoded_number = value.get();
    RuntimeRegister {
        bank: V::BANK,
        render_style: V::RENDER_STYLE,
        encoded_number,
        physical_number: V::physical_number(encoded_number),
    }
}

pub fn runtime_fixed_integer_register(number: u8) -> RuntimeRegister {
    RuntimeRegister {
        bank: RegisterBank::Integer,
        render_style: RegisterRenderStyle::Integer,
        encoded_number: number,
        physical_number: number,
    }
}

fn register_from_physical_number<V: RuntimeRegisterOperandValue>(
    physical_number: u8,
) -> Result<V, OperandAccessError>
where
    V::Error: Display,
{
    for encoded in V::MIN..=V::MAX {
        if V::FORBIDDEN.contains(&encoded) {
            continue;
        }
        if let Some(multiple) = V::MULTIPLE_OF
            && encoded % multiple != 0
        {
            continue;
        }
        if V::ODD_ONLY && encoded % 2 == 0 {
            continue;
        }
        if V::physical_number(encoded) == physical_number {
            return V::new(encoded).map_err(|err| {
                OperandAccessError::new(
                    V::TYPE_NAME,
                    format!("failed to construct runtime register from physical number {physical_number}: {err}"),
                )
            });
        }
    }

    Err(OperandAccessError::new(
        V::TYPE_NAME,
        format!(
            "physical register {} is not valid for {}",
            physical_number,
            V::TYPE_NAME
        ),
    ))
}

pub fn set_register_from_runtime_assignment<V: RuntimeRegisterOperandValue>(
    target: &mut V,
    operand_name: &str,
    assignment: RuntimeRegisterAssignment,
) -> Result<bool, OperandAccessError>
where
    V::Error: Display,
{
    if assignment.bank != V::BANK {
        return Err(OperandAccessError::new(
            format!("register operand `{operand_name}`"),
            format!(
                "bank mismatch: operand expects {:?} register, got {:?}",
                V::BANK,
                assignment.bank
            ),
        ));
    }

    let new_value = match assignment.numbering {
        RegisterNumbering::Encoded => V::new(assignment.number).map_err(|err| {
            OperandAccessError::new(
                format!("register operand `{operand_name}`"),
                format!("invalid encoded register {}: {err}", assignment.number),
            )
        })?,
        RegisterNumbering::Physical => register_from_physical_number::<V>(assignment.number)
            .map_err(|err| {
                OperandAccessError::new(format!("register operand `{operand_name}`"), err.message)
            })?,
    };

    let changed = target.get() != new_value.get();
    *target = new_value;
    Ok(changed)
}

pub fn set_validated_i32_operand_from_i64<T>(
    target: &mut T,
    operand_name: &str,
    value: i64,
) -> Result<bool, OperandAccessError>
where
    T: ValidatedValue<i32>,
    T::Error: Display,
{
    let value = i32::try_from(value).map_err(|_| {
        OperandAccessError::new(
            format!("operand `{operand_name}`"),
            format!("value {value} does not fit in i32"),
        )
    })?;
    let changed = target.get() != value;
    target.set(value).map_err(|err| {
        OperandAccessError::new(
            format!("operand `{operand_name}`"),
            format!("failed to set signed immediate to {value}: {err}"),
        )
    })?;
    Ok(changed)
}

pub fn set_validated_u32_operand_from_i64<T>(
    target: &mut T,
    operand_name: &str,
    value: i64,
) -> Result<bool, OperandAccessError>
where
    T: ValidatedValue<u32>,
    T::Error: Display,
{
    let value = u32::try_from(value).map_err(|_| {
        OperandAccessError::new(
            format!("operand `{operand_name}`"),
            format!("value {value} does not fit in u32"),
        )
    })?;
    let changed = target.get() != value;
    target.set(value).map_err(|err| {
        OperandAccessError::new(
            format!("operand `{operand_name}`"),
            format!("failed to set unsigned immediate to {value}: {err}"),
        )
    })?;
    Ok(changed)
}

pub fn set_bool_operand_from_i64(
    target: &mut bool,
    operand_name: &str,
    value: i64,
) -> Result<bool, OperandAccessError> {
    let new_value = match value {
        0 => false,
        1 => true,
        other => {
            return Err(OperandAccessError::new(
                format!("operand `{operand_name}`"),
                format!("boolean operand only accepts 0 or 1, got {other}"),
            ));
        }
    };

    let changed = *target != new_value;
    *target = new_value;
    Ok(changed)
}

// Collapse identical immediate/newtype glue into local templates so
// sampling and numeric mutation behavior stays defined in one place.
macro_rules! impl_mem_aware_immediate {
    ($type_name:ident) => {
        impl<const BITS: u8, const MEM_AWARE: bool> MemoryAware for $type_name<BITS, MEM_AWARE> {
            fn is_memory_aware() -> bool {
                MEM_AWARE
            }
        }
    };
}

macro_rules! impl_signed_sampled_immediate {
    ($type_name:ident, $display_name:expr, |$rng:ident, $min:ident, $max:ident, $config_ref:ident| $sample:expr) => {
        impl<const BITS: u8, const MEM_AWARE: bool> Random for $type_name<BITS, MEM_AWARE> {
            type Output = Self;

            fn random_with_rng<R: rand::Rng>(
                rng: &mut R,
                config: &RandomConfig,
            ) -> Result<Self::Output, RandomGenerationError> {
                random_validated_signed_with_sampler::<Self, _, _>(
                    rng,
                    config,
                    $display_name,
                    |$rng, $min, $max| {
                        let $config_ref = config;
                        $sample
                    },
                )
            }
        }

        impl<const BITS: u8, const MEM_AWARE: bool> NumericOperandMutation
            for $type_name<BITS, MEM_AWARE>
        {
            fn mutate_numeric_operands<R: rand::Rng>(
                &mut self,
                rng: &mut R,
                config: &RandomConfig,
            ) -> bool {
                mutate_validated_signed_with_sampler::<Self, _, _>(
                    self,
                    rng,
                    config,
                    |$rng, $min, $max| {
                        let $config_ref = config;
                        $sample
                    },
                )
            }
        }
    };
}

macro_rules! impl_unsigned_sampled_immediate {
    ($type_name:ident, $display_name:expr, |$rng:ident, $min:ident, $max:ident, $config_ref:ident| $sample:expr) => {
        impl<const BITS: u8, const MEM_AWARE: bool> Random for $type_name<BITS, MEM_AWARE> {
            type Output = Self;

            fn random_with_rng<R: rand::Rng>(
                rng: &mut R,
                config: &RandomConfig,
            ) -> Result<Self::Output, RandomGenerationError> {
                random_validated_unsigned_with_sampler::<Self, _, _>(
                    rng,
                    config,
                    $display_name,
                    |$rng, $min, $max| {
                        let $config_ref = config;
                        $sample
                    },
                )
            }
        }

        impl<const BITS: u8, const MEM_AWARE: bool> NumericOperandMutation
            for $type_name<BITS, MEM_AWARE>
        {
            fn mutate_numeric_operands<R: rand::Rng>(
                &mut self,
                rng: &mut R,
                config: &RandomConfig,
            ) -> bool {
                mutate_validated_unsigned_with_sampler::<Self, _, _>(
                    self,
                    rng,
                    config,
                    |$rng, $min, $max| {
                        let $config_ref = config;
                        $sample
                    },
                )
            }
        }
    };
}

macro_rules! impl_fixed_i32_immediate {
    ($type_name:ident, $display_name:expr, $fixed_value:expr) => {
        impl<const BITS: u8, const MEM_AWARE: bool> Random for $type_name<BITS, MEM_AWARE> {
            type Output = Self;

            fn random_with_rng<R: rand::Rng>(
                _rng: &mut R,
                _config: &RandomConfig,
            ) -> Result<Self::Output, RandomGenerationError> {
                random_validated_fixed_i32::<Self>($display_name, $fixed_value)
            }
        }

        impl<const BITS: u8, const MEM_AWARE: bool> NumericOperandMutation
            for $type_name<BITS, MEM_AWARE>
        {
            fn mutate_numeric_operands<R: rand::Rng>(
                &mut self,
                _rng: &mut R,
                _config: &RandomConfig,
            ) -> bool {
                mutate_validated_fixed_i32(self, $fixed_value)
            }
        }
    };
}

macro_rules! impl_fli_immediate_wrapper {
    ($type_name:ident) => {
        impl fmt::Display for $type_name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl Random for $type_name {
            type Output = Self;

            fn random_with_rng<R: rand::Rng>(
                rng: &mut R,
                _config: &RandomConfig,
            ) -> Result<Self::Output, RandomGenerationError> {
                Ok(Self(random_fli_constant(rng)))
            }
        }

        impl MemoryAware for $type_name {
            fn is_memory_aware() -> bool {
                false
            }
        }

        impl NumericOperandMutation for $type_name {
            fn mutate_numeric_operands<R: rand::Rng>(
                &mut self,
                rng: &mut R,
                _config: &RandomConfig,
            ) -> bool {
                let original = *self;
                self.0 = random_fli_constant(rng);
                *self != original
            }
        }
    };
}

// Small validated scalar wrappers share the same non-memory-aware,
// MIN/MAX-based numeric-mutation behavior.
// Small validated scalar wrappers share the same non-memory-aware mutation glue.
macro_rules! impl_non_memory_aware_validated_mutation {
    ($type_name:ident, $mutate_fn:ident) => {
        impl MemoryAware for $type_name {
            fn is_memory_aware() -> bool {
                false
            }
        }

        impl NumericOperandMutation for $type_name {
            fn mutate_numeric_operands<R: rand::Rng>(
                &mut self,
                rng: &mut R,
                _config: &RandomConfig,
            ) -> bool {
                $mutate_fn(self, rng, Self::MIN, Self::MAX)
            }
        }
    };
}

/// Immediate value with bit length validation
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue, DeriveRandom,
)]
#[validated(
    min = "-(1i32 << (BITS - 1))",
    max = "(1i32 << (BITS - 1)) - 1",
    name = "Immediate"
)]
pub struct Immediate<const BITS: u8, const MEM_AWARE: bool = false>(i32);

impl_mem_aware_immediate!(Immediate);

impl<const BITS: u8, const MEM_AWARE: bool> NumericOperandMutation for Immediate<BITS, MEM_AWARE> {
    fn mutate_numeric_operands<R: rand::Rng>(
        &mut self,
        rng: &mut R,
        config: &RandomConfig,
    ) -> bool {
        mutate_validated_signed_with_sampler::<Self, _, _>(self, rng, config, |rng, min, max| {
            sample_signed_value(rng, min, max, BITS)
        })
    }
}

/// Unsigned immediate value with bit length validation
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue, DeriveRandom,
)]
#[validated(
    min = "0",
    max = "((1u64 << BITS) - 1) as u32",
    name = "Unsigned immediate"
)]
pub struct UImmediate<const BITS: u8, const MEM_AWARE: bool = false>(u32);

impl_mem_aware_immediate!(UImmediate);

/// Shift amount immediate (shamt)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue)]
#[validated(min = "0", max = "((1u64 << BITS) - 1) as u32", name = "Shift amount")]
pub struct ShiftAmount<const BITS: u8, const MEM_AWARE: bool = false>(u32);

impl_mem_aware_immediate!(ShiftAmount);

impl_unsigned_sampled_immediate!(
    ShiftAmount,
    stringify!(ShiftAmount),
    |rng, min, max, _config| sample_shamt_value(rng, min, max, BITS)
);

/// Compressed signed immediate value (C/Zc* encodings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue)]
#[validated(
    min = "-(1i32 << (BITS - 1))",
    max = "(1i32 << (BITS - 1)) - 1",
    name = "Compressed immediate"
)]
pub struct CompressedImmediate<const BITS: u8, const MEM_AWARE: bool = false>(i32);

impl_mem_aware_immediate!(CompressedImmediate);

impl_signed_sampled_immediate!(
    CompressedImmediate,
    stringify!(CompressedImmediate),
    |rng, min, max, _config| sample_compressed_signed_immediate(rng, min, max, BITS)
);

/// Compressed unsigned immediate value (C/Zc* encodings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue)]
#[validated(
    min = "0",
    max = "((1u64 << BITS) - 1) as u32",
    name = "Compressed unsigned immediate"
)]
pub struct CompressedUImmediate<const BITS: u8, const MEM_AWARE: bool = false>(u32);

impl_mem_aware_immediate!(CompressedUImmediate);

impl_unsigned_sampled_immediate!(
    CompressedUImmediate,
    stringify!(CompressedUImmediate),
    |rng, min, max, _config| sample_compressed_unsigned_immediate(rng, min, max, BITS)
);

/// Fixed immediate for linearized branch/jump (PC-relative, 32-bit)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue)]
#[validated(
    min = "-(1i32 << (BITS - 1))",
    max = "(1i32 << (BITS - 1)) - 1",
    name = "Linear branch immediate"
)]
pub struct LinearBranchImmediate<const BITS: u8, const MEM_AWARE: bool = false>(i32);

impl_mem_aware_immediate!(LinearBranchImmediate);

impl_fixed_i32_immediate!(LinearBranchImmediate, stringify!(LinearBranchImmediate), 4);

/// Fixed immediate for linearized compressed branch/jump (PC-relative, 16-bit)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue)]
#[validated(
    min = "-(1i32 << (BITS - 1))",
    max = "(1i32 << (BITS - 1)) - 1",
    name = "Linear compressed branch immediate"
)]
pub struct LinearCompressedBranchImmediate<const BITS: u8, const MEM_AWARE: bool = false>(i32);

impl_mem_aware_immediate!(LinearCompressedBranchImmediate);

impl_fixed_i32_immediate!(
    LinearCompressedBranchImmediate,
    stringify!(LinearCompressedBranchImmediate),
    2
);

/// Fixed immediate for linearized JALR (rs1 + imm, imm = 0)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue)]
#[validated(
    min = "-(1i32 << (BITS - 1))",
    max = "(1i32 << (BITS - 1)) - 1",
    name = "Linear JALR immediate"
)]
pub struct LinearJalrImmediate<const BITS: u8, const MEM_AWARE: bool = false>(i32);

impl_mem_aware_immediate!(LinearJalrImmediate);

impl_fixed_i32_immediate!(LinearJalrImmediate, stringify!(LinearJalrImmediate), 0);

/// Vector signed immediate value (used by V-extension immediate forms).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue)]
#[validated(
    min = "-(1i32 << (BITS - 1))",
    max = "(1i32 << (BITS - 1)) - 1",
    name = "Vector immediate"
)]
pub struct VectorImmediate<const BITS: u8, const MEM_AWARE: bool = false>(i32);

impl_mem_aware_immediate!(VectorImmediate);

impl_signed_sampled_immediate!(
    VectorImmediate,
    stringify!(VectorImmediate),
    |rng, min, max, config| sample_vector_signed_immediate(rng, min, max, BITS, config)
);

/// Vector unsigned immediate value (used by V-extension immediate forms).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue)]
#[validated(
    min = "0",
    max = "((1u64 << BITS) - 1) as u32",
    name = "Vector unsigned immediate"
)]
pub struct VectorUImmediate<const BITS: u8, const MEM_AWARE: bool = false>(u32);

impl_mem_aware_immediate!(VectorUImmediate);

impl_unsigned_sampled_immediate!(
    VectorUImmediate,
    stringify!(VectorUImmediate),
    |rng, min, max, config| sample_vector_unsigned_immediate(rng, min, max, BITS, config)
);

impl<const BITS: u8, const MEM_AWARE: bool> NumericOperandMutation for UImmediate<BITS, MEM_AWARE> {
    fn mutate_numeric_operands<R: rand::Rng>(
        &mut self,
        rng: &mut R,
        config: &RandomConfig,
    ) -> bool {
        mutate_validated_unsigned_with_sampler::<Self, _, _>(self, rng, config, |rng, min, max| {
            sample_unsigned_value(rng, min, max, BITS)
        })
    }
}

/// CSR address
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue, DeriveRandom,
)]
#[validated(min = "0", max = "0xFFF", name = "CSR address", display = "0x{:x}")]
pub struct CSRAddress(u16);

impl_non_memory_aware_validated_mutation!(CSRAddress, mutate_validated_u16);

/// Rounding mode
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue, DeriveRandom,
)]
#[validated(min = "0", max = "7", name = "Rounding mode", skip_display)]
pub struct RoundingMode(u8);

impl_non_memory_aware_validated_mutation!(RoundingMode, mutate_validated_u8);

impl Display for RoundingMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = self.0;
        let mnemonic = match value {
            0 => "rne",
            1 => "rtz",
            2 => "rdn",
            3 => "rup",
            4 => "rmm",
            5 => "dyn",
            6 => "dyn",
            7 => "dyn",
            _ => unreachable!(),
        };
        write!(f, "{}", mnemonic)
    }
}

impl ParseAsmOperand for RoundingMode {
    fn parse_asm_operand(input: &str) -> Result<Self, AsmParseError> {
        let value = match input.trim().to_ascii_lowercase().as_str() {
            "rne" => 0,
            "rtz" => 1,
            "rdn" => 2,
            "rup" => 3,
            "rmm" => 4,
            "dyn" => 7,
            other => {
                return Err(AsmParseError::invalid_operand(
                    "RoundingMode",
                    format!("unknown rounding mode `{other}`"),
                ));
            }
        };
        Self::new(value).map_err(|err| AsmParseError::invalid_operand("RoundingMode", err))
    }
}

/// Fence mode
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue, DeriveRandom,
)]
#[validated(
    min = "0",
    max = "15",
    name = "Fence mode",
    skip_display,
    forbidden = "0"
)]
pub struct FenceMode(u8);

impl_non_memory_aware_validated_mutation!(FenceMode, mutate_validated_u8);

impl Display for FenceMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = self.0;
        let mut mnemonic = String::new();
        if (value & 8) != 0 {
            mnemonic.push('i');
        }
        if (value & 4) != 0 {
            mnemonic.push('o');
        }
        if (value & 2) != 0 {
            mnemonic.push('r');
        }
        if (value & 1) != 0 {
            mnemonic.push('w');
        }
        write!(f, "{}", mnemonic)
    }
}

impl ParseAsmOperand for FenceMode {
    fn parse_asm_operand(input: &str) -> Result<Self, AsmParseError> {
        let trimmed = input.trim().to_ascii_lowercase();
        if trimmed.is_empty() {
            return Err(AsmParseError::empty_input("FenceMode"));
        }

        let mut value = 0u8;
        for ch in trimmed.chars() {
            match ch {
                'i' => value |= 8,
                'o' => value |= 4,
                'r' => value |= 2,
                'w' => value |= 1,
                other => {
                    return Err(AsmParseError::invalid_operand(
                        "FenceMode",
                        format!("unknown fence mode flag `{other}`"),
                    ));
                }
            }
        }

        Self::new(value).map_err(|err| AsmParseError::invalid_operand("FenceMode", err))
    }
}

/// The 32 hardware constants that `fli` can load in the RISC-V `Zfa` extension.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FliConstant {
    /// Index 0: -1.0
    NegativeOne,
    /// Index 1: minimum normal
    MinNormal,
    /// Index 2: 1.0 * 2^-16
    PowerOfTwoN16,
    /// Index 3: 1.0 * 2^-15
    PowerOfTwoN15,
    /// Index 4: 1.0 * 2^-8
    PowerOfTwoN8,
    /// Index 5: 1.0 * 2^-7
    PowerOfTwoN7,
    /// Index 6: 1.0 * 2^-4
    PowerOfTwoN4,
    /// Index 7: 1.0 * 2^-3
    PowerOfTwoN3,
    /// Index 8: 0.25
    Point25,
    /// Index 9: 0.3125
    Point3125,
    /// Index 10: 0.375
    Point375,
    /// Index 11: 0.4375
    Point4375,
    /// Index 12: 0.5
    Point5,
    /// Index 13: 0.625
    Point625,
    /// Index 14: 0.75
    Point75,
    /// Index 15: 0.875
    Point875,
    /// Index 16: 1.0
    One,
    /// Index 17: 1.25
    OnePoint25,
    /// Index 18: 1.5
    OnePoint5,
    /// Index 19: 1.75
    OnePoint75,
    /// Index 20: 2.0
    Two,
    /// Index 21: 2.5
    TwoPoint5,
    /// Index 22: 3.0
    Three,
    /// Index 23: 4.0
    Four,
    /// Index 24: 8.0
    Eight,
    /// Index 25: 16.0
    Sixteen,
    /// Index 26: 2^7
    PowerOfTwo7,
    /// Index 27: 2^8
    PowerOfTwo8,
    /// Index 28: 2^15
    PowerOfTwo15,
    /// Index 29: 2^16
    PowerOfTwo16,
    /// Index 30: +inf
    PositiveInfinity,
    /// Index 31: NaN
    NaN,
}

const FLI_ALL: [FliConstant; 32] = [
    FliConstant::NegativeOne,
    FliConstant::MinNormal,
    FliConstant::PowerOfTwoN16,
    FliConstant::PowerOfTwoN15,
    FliConstant::PowerOfTwoN8,
    FliConstant::PowerOfTwoN7,
    FliConstant::PowerOfTwoN4,
    FliConstant::PowerOfTwoN3,
    FliConstant::Point25,
    FliConstant::Point3125,
    FliConstant::Point375,
    FliConstant::Point4375,
    FliConstant::Point5,
    FliConstant::Point625,
    FliConstant::Point75,
    FliConstant::Point875,
    FliConstant::One,
    FliConstant::OnePoint25,
    FliConstant::OnePoint5,
    FliConstant::OnePoint75,
    FliConstant::Two,
    FliConstant::TwoPoint5,
    FliConstant::Three,
    FliConstant::Four,
    FliConstant::Eight,
    FliConstant::Sixteen,
    FliConstant::PowerOfTwo7,
    FliConstant::PowerOfTwo8,
    FliConstant::PowerOfTwo15,
    FliConstant::PowerOfTwo16,
    FliConstant::PositiveInfinity,
    FliConstant::NaN,
];

const FLI_SPECIAL: [FliConstant; 8] = [
    FliConstant::NegativeOne,
    FliConstant::MinNormal,
    FliConstant::One,
    FliConstant::Two,
    FliConstant::PowerOfTwoN16,
    FliConstant::PowerOfTwo16,
    FliConstant::PositiveInfinity,
    FliConstant::NaN,
];

fn random_fli_constant<R: rand::Rng>(rng: &mut R) -> FliConstant {
    if rng.random_ratio(2, 3) {
        *FLI_SPECIAL.choose(rng).unwrap()
    } else {
        *FLI_ALL.choose(rng).unwrap()
    }
}

impl Random for FliConstant {
    type Output = Self;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        _config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        Ok(random_fli_constant(rng))
    }
}

// Updated `Display` implementation.
impl fmt::Display for FliConstant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Return the literal strings exactly as they appear in assembly.
        let literal = match self {
            Self::NegativeOne => "-1.0",
            // Use the literal string `min` directly.
            Self::MinNormal => "min",
            // Use hexadecimal floating-point literal strings directly.
            Self::PowerOfTwoN16 => "0x1.0p-16",
            Self::PowerOfTwoN15 => "0x1.0p-15",
            Self::PowerOfTwoN8 => "0x1.0p-8",
            Self::PowerOfTwoN7 => "0x1.0p-7",
            Self::PowerOfTwoN4 => "0x1.0p-4",
            Self::PowerOfTwoN3 => "0x1.0p-3",
            Self::Point25 => "0.25",
            Self::Point3125 => "0.3125",
            Self::Point375 => "0.375",
            Self::Point4375 => "0.4375",
            Self::Point5 => "0.5",
            Self::Point625 => "0.625",
            Self::Point75 => "0.75",
            Self::Point875 => "0.875",
            Self::One => "1.0",
            Self::OnePoint25 => "1.25",
            Self::OnePoint5 => "1.5",
            Self::OnePoint75 => "1.75",
            Self::Two => "2.0",
            Self::TwoPoint5 => "2.5",
            Self::Three => "3.0",
            Self::Four => "4.0",
            Self::Eight => "8.0",
            Self::Sixteen => "16.0",
            Self::PowerOfTwo7 => "128.0",
            Self::PowerOfTwo8 => "256.0",
            Self::PowerOfTwo15 => "32768.0",
            Self::PowerOfTwo16 => "65536.0",
            Self::PositiveInfinity => "inf",
            Self::NaN => "nan",
        };
        write!(f, "{}", literal)
    }
}

impl ParseAsmOperand for FliConstant {
    fn parse_asm_operand(input: &str) -> Result<Self, AsmParseError> {
        match input.trim().to_ascii_lowercase().as_str() {
            "-1.0" => Ok(Self::NegativeOne),
            "min" => Ok(Self::MinNormal),
            "0x1.0p-16" => Ok(Self::PowerOfTwoN16),
            "0x1.0p-15" => Ok(Self::PowerOfTwoN15),
            "0x1.0p-8" => Ok(Self::PowerOfTwoN8),
            "0x1.0p-7" => Ok(Self::PowerOfTwoN7),
            "0x1.0p-4" => Ok(Self::PowerOfTwoN4),
            "0x1.0p-3" => Ok(Self::PowerOfTwoN3),
            "0.25" => Ok(Self::Point25),
            "0.3125" => Ok(Self::Point3125),
            "0.375" => Ok(Self::Point375),
            "0.4375" => Ok(Self::Point4375),
            "0.5" => Ok(Self::Point5),
            "0.625" => Ok(Self::Point625),
            "0.75" => Ok(Self::Point75),
            "0.875" => Ok(Self::Point875),
            "1.0" => Ok(Self::One),
            "1.25" => Ok(Self::OnePoint25),
            "1.5" => Ok(Self::OnePoint5),
            "1.75" => Ok(Self::OnePoint75),
            "2.0" => Ok(Self::Two),
            "2.5" => Ok(Self::TwoPoint5),
            "3.0" => Ok(Self::Three),
            "4.0" => Ok(Self::Four),
            "8.0" => Ok(Self::Eight),
            "16.0" => Ok(Self::Sixteen),
            "128.0" => Ok(Self::PowerOfTwo7),
            "256.0" => Ok(Self::PowerOfTwo8),
            "32768.0" => Ok(Self::PowerOfTwo15),
            "65536.0" => Ok(Self::PowerOfTwo16),
            "inf" => Ok(Self::PositiveInfinity),
            "nan" => Ok(Self::NaN),
            other => Err(AsmParseError::invalid_operand(
                "FliConstant",
                format!("unknown fli literal `{other}`"),
            )),
        }
    }
}

impl MemoryAware for FliConstant {
    fn is_memory_aware() -> bool {
        false
    }
}

impl NumericOperandMutation for FliConstant {
    fn mutate_numeric_operands<R: rand::Rng>(
        &mut self,
        rng: &mut R,
        _config: &RandomConfig,
    ) -> bool {
        let original = *self;
        *self = random_fli_constant(rng);
        *self != original
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloatImmediate16(pub FliConstant);

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloatImmediate32(pub FliConstant);

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloatImmediate64(pub FliConstant);

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloatImmediate128(pub FliConstant);

impl_fli_immediate_wrapper!(FloatImmediate16);
impl_fli_immediate_wrapper!(FloatImmediate32);
impl_fli_immediate_wrapper!(FloatImmediate64);
impl_fli_immediate_wrapper!(FloatImmediate128);

macro_rules! impl_fli_operand_parse {
    ($($type_name:ident),* $(,)?) => {
        $(
            impl ParseAsmOperand for $type_name {
                fn parse_asm_operand(input: &str) -> Result<Self, AsmParseError> {
                    Ok(Self(FliConstant::parse_asm_operand(input)?))
                }
            }
        )*
    };
}

impl_fli_operand_parse!(
    FloatImmediate16,
    FloatImmediate32,
    FloatImmediate64,
    FloatImmediate128,
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedRegListError {
    InvalidRegisterRange,
    InvalidStackAdjustment,
    MismatchedStackSize,
}

impl fmt::Display for SavedRegListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRegisterRange => write!(f, "Invalid register range, must start from s0"),
            Self::InvalidStackAdjustment => write!(f, "Invalid stack adjustment value"),
            Self::MismatchedStackSize => write!(f, "Stack adjustment doesn't match register count"),
        }
    }
}

impl std::error::Error for SavedRegListError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedRegListWithStackAdj<const XLEN: u8> {
    /// End of the saved integer-register list.
    /// `None` means only `ra`; `Some(n)` means `s0` through `s[n]`.
    pub saved_register_end: Option<SavedIntegerRegister>,
    /// Stack adjustment amount.
    /// This must be positive and 16-byte aligned.
    pub stack_adj: u32,
}

/// Saved-register list representation for RV32I.
pub type SavedRegListWithStackAdjRv32 = SavedRegListWithStackAdj<32>;
/// Saved-register list representation for RV64I.
pub type SavedRegListWithStackAdjRv64 = SavedRegListWithStackAdj<64>;

impl<const XLEN: u8> SavedRegListWithStackAdj<XLEN> {
    /// Create a new saved-register list.
    /// The list always includes `ra` and then `s0` through `s[saved_end]`.
    pub fn new(saved_end: u8, stack_adj: u32) -> Result<Self, SavedRegListError> {
        // `saved_register_end` may not be 10.
        if saved_end == 10 {
            return Err(SavedRegListError::InvalidRegisterRange);
        }

        let saved_register_end = Some(
            SavedIntegerRegister::new(saved_end)
                .map_err(|_| SavedRegListError::InvalidRegisterRange)?,
        );

        // Validate the stack adjustment.
        if stack_adj == 0 || stack_adj % 16 != 0 {
            return Err(SavedRegListError::InvalidStackAdjustment);
        }

        let instance = Self {
            saved_register_end,
            stack_adj,
        };

        // Validate that the stack size is legal for this register list.
        if !instance.is_valid_combination() {
            return Err(SavedRegListError::MismatchedStackSize);
        }

        Ok(instance)
    }

    /// Construct the `ra`-only form.
    pub fn ra_only(stack_adj: u32) -> Result<Self, SavedRegListError> {
        if stack_adj == 0 || stack_adj % 16 != 0 {
            return Err(SavedRegListError::InvalidStackAdjustment);
        }

        let instance = Self {
            saved_register_end: None,
            stack_adj,
        };

        // Validate that the stack size is legal for this register list.
        if !instance.is_valid_combination() {
            return Err(SavedRegListError::MismatchedStackSize);
        }

        Ok(instance)
    }

    /// Return the number of registers in the list, including `ra`.
    pub fn register_count(&self) -> u8 {
        match self.saved_register_end {
            None => 1,                        // Only `ra`
            Some(end) => 1 + (end.get() + 1), // `ra` plus `s0` through `s[end]`
        }
    }

    /// Return whether the list contains only `ra`.
    pub fn is_ra_only(&self) -> bool {
        self.saved_register_end.is_none()
    }

    /// Derive the `rlist` encoding from the register count.
    /// This is used to determine `stack_adj_base`.
    fn get_rlist_encoding(&self) -> u8 {
        match self.saved_register_end {
            None => 4,                  // {ra}
            Some(end) => 5 + end.get(), // 5 + the `s[end]` index
        }
    }

    /// Return the base stack size and the allowed `stack_adj` values.
    fn get_stack_adj_info(&self) -> (u32, Vec<u32>) {
        let rlist = self.get_rlist_encoding();

        match XLEN {
            32 => {
                // RV32I layout
                match rlist {
                    4..=7 => (16, vec![16, 32, 48, 64]),   // {ra} 至 {ra, s0-s2}
                    8..=11 => (32, vec![32, 48, 64, 80]),  // {ra, s0-s3} 至 {ra, s0-s6}
                    12..=15 => (48, vec![48, 64, 80, 96]), // {ra, s0-s7} 至 {ra, s0-s10}
                    16 => (64, vec![64, 80, 96, 112]),     // {ra, s0-s11}
                    _ => (16, vec![16, 32, 48, 64]),       // Should be unreachable for valid rlist
                }
            }
            64 => {
                // RV64I layout
                match rlist {
                    4..=5 => (16, vec![16, 32, 48, 64]),      // {ra} 至 {ra, s0}
                    6..=7 => (32, vec![32, 48, 64, 80]),      // {ra, s0-s1} 至 {ra, s0-s2}
                    8..=9 => (48, vec![48, 64, 80, 96]),      // {ra, s0-s3} 至 {ra, s0-s4}
                    10..=11 => (64, vec![64, 80, 96, 112]),   // {ra, s0-s5} 至 {ra, s0-s6}
                    12..=13 => (80, vec![80, 96, 112, 128]),  // {ra, s0-s7} 至 {ra, s0-s8}
                    14..=15 => (96, vec![96, 112, 128, 144]), // {ra, s0-s9} 至 {ra, s0-s10}
                    16 => (112, vec![112, 128, 144, 160]),    // {ra, s0-s11}
                    _ => (16, vec![16, 32, 48, 64]), // Should be unreachable for valid rlist
                }
            }
            _ => panic!("Unsupported XLEN: {}", XLEN),
        }
    }

    /// Check whether the register-count and stack-adjustment combination is valid.
    pub fn is_valid_combination(&self) -> bool {
        let (_, valid_adjustments) = self.get_stack_adj_info();
        valid_adjustments.contains(&self.stack_adj)
    }

    /// Return all valid stack-adjustment values.
    pub fn valid_stack_adjustments(&self) -> Vec<u32> {
        let (_, valid_adjustments) = self.get_stack_adj_info();
        valid_adjustments
    }

    pub fn get_saved_reg_list_string(&self) -> String {
        // Build the register-list string the same way `Display` does.
        let mut reg_list = String::new();
        reg_list.push_str("{ra");
        if let Some(end) = self.saved_register_end {
            let end_val = end.get();
            if end_val == 0 {
                reg_list.push_str(", s0");
            } else {
                reg_list.push_str(&format!(", s0-s{}", end_val));
            }
        }
        reg_list.push_str("}");
        reg_list
    }

    pub fn get_stack_adjustment(&self) -> u32 {
        self.stack_adj
    }

    fn parse_reg_list_text(reg_list_text: &str) -> Result<Option<u8>, AsmParseError> {
        let trimmed = reg_list_text.trim();
        if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
            return Err(AsmParseError::invalid_operand(
                "SavedRegListWithStackAdj",
                format!("expected register list like `{{ra}}`, got `{trimmed}`"),
            ));
        }

        let inner = trimmed[1..trimmed.len() - 1].trim();
        if inner == "ra" {
            return Ok(None);
        }

        let suffix = inner.strip_prefix("ra, ").ok_or_else(|| {
            AsmParseError::invalid_operand(
                "SavedRegListWithStackAdj",
                format!("expected register list to start with `ra`, got `{trimmed}`"),
            )
        })?;

        if suffix == "s0" {
            return Ok(Some(0));
        }

        let end_text = suffix.strip_prefix("s0-s").ok_or_else(|| {
            AsmParseError::invalid_operand(
                "SavedRegListWithStackAdj",
                format!("unsupported saved register list `{trimmed}`"),
            )
        })?;
        let end = <u8 as AsmScalar>::parse_asm_scalar(end_text)?;
        Ok(Some(end))
    }

    pub fn parse_display_parts(reg_list_text: &str, stack_adj: i64) -> Result<Self, AsmParseError> {
        if stack_adj <= 0 {
            return Err(AsmParseError::invalid_operand(
                "SavedRegListWithStackAdj",
                format!("stack adjustment must be positive, got `{stack_adj}`"),
            ));
        }

        let stack_adj = u32::try_from(stack_adj).map_err(|_| {
            AsmParseError::invalid_operand(
                "SavedRegListWithStackAdj",
                format!("stack adjustment `{stack_adj}` is out of range for u32"),
            )
        })?;

        match Self::parse_reg_list_text(reg_list_text)? {
            None => Self::ra_only(stack_adj).map_err(|err| {
                AsmParseError::invalid_operand("SavedRegListWithStackAdj", err.to_string())
            }),
            Some(end) => Self::new(end, stack_adj).map_err(|err| {
                AsmParseError::invalid_operand("SavedRegListWithStackAdj", err.to_string())
            }),
        }
    }
}

impl<const XLEN: u8> Display for SavedRegListWithStackAdj<XLEN> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{")?;

        // Always include `ra`.
        write!(f, "ra")?;

        // Add the `s` registers when the list is not `ra`-only.
        if let Some(end) = self.saved_register_end {
            let end_val = end.get();
            if end_val == 0 {
                write!(f, ", s0")?;
            } else {
                write!(f, ", s0-s{}", end_val)?;
            }
        }

        write!(f, "}}, {}", self.stack_adj)
    }
}

impl<const XLEN: u8> ParseAsmOperand for SavedRegListWithStackAdj<XLEN> {
    fn parse_asm_operand(input: &str) -> Result<Self, AsmParseError> {
        let (reg_list_text, stack_adj_text) = input.rsplit_once(',').ok_or_else(|| {
            AsmParseError::invalid_operand(
                "SavedRegListWithStackAdj",
                format!("expected `{{ra}}, <stack_adj>`, got `{}`", input.trim()),
            )
        })?;
        let stack_adj = parse_asm_i64_literal(stack_adj_text)?;
        Self::parse_display_parts(reg_list_text, stack_adj)
    }
}

impl<const XLEN: u8> Random for SavedRegListWithStackAdj<XLEN> {
    type Output = Self;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        _config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        const TYPE_NAME: &str = stringify!(SavedRegListWithStackAdj);

        // Randomly choose the register count.
        let end_reg_options: [Option<u8>; 12] = [
            None,
            Some(0),
            Some(1),
            Some(2),
            Some(3),
            Some(4),
            Some(5),
            Some(6),
            Some(7),
            Some(8),
            Some(9),
            Some(11),
        ];

        let saved_end = *end_reg_options.choose(rng).ok_or_else(|| {
            RandomGenerationError::new(TYPE_NAME, "no register options available")
        })?;

        let saved_register_end = match saved_end {
            None => None,
            Some(end) => Some(SavedIntegerRegister::new(end).map_err(|err| {
                RandomGenerationError::new(stringify!(SavedIntegerRegister), err)
            })?),
        };

        // Build a temporary instance so the valid `stack_adj` values can be queried.
        let temp_instance = Self {
            saved_register_end,
            stack_adj: 16, // 临时值
        };

        let valid_adjustments = temp_instance.valid_stack_adjustments();
        let stack_adj = *valid_adjustments.choose(rng).ok_or_else(|| {
            RandomGenerationError::new(TYPE_NAME, "no valid stack adjustments available")
        })?;

        let result = match saved_end {
            None => Self::ra_only(stack_adj),
            Some(end) => Self::new(end, stack_adj),
        };

        result.map_err(|err| RandomGenerationError::new(TYPE_NAME, err.to_string()))
    }
}

impl<const XLEN: u8> NumericOperandMutation for SavedRegListWithStackAdj<XLEN> {
    fn mutate_numeric_operands<R: rand::Rng>(
        &mut self,
        rng: &mut R,
        _config: &RandomConfig,
    ) -> bool {
        let original = self.clone();
        let valid = self.valid_stack_adjustments();
        if valid.is_empty() {
            return false;
        }
        if let Some(choice) = valid.choose(rng) {
            self.stack_adj = *choice;
        }
        *self != original
    }
}

impl<const XLEN: u8> MemoryAware for SavedRegListWithStackAdj<XLEN> {
    fn is_memory_aware() -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotEqualCompressedSavedIntegerRegisterPair {
    pub reg1: CompressedSavedIntegerRegister,
    pub reg2: CompressedSavedIntegerRegister,
}

impl Random for NotEqualCompressedSavedIntegerRegisterPair {
    type Output = Self;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        const TYPE_NAME: &str = stringify!(NotEqualCompressedSavedIntegerRegisterPair);
        const MAX_ATTEMPTS: usize = 256;

        let reg1 = CompressedSavedIntegerRegister::random_with_rng(rng, config)?;
        for attempt in 0..MAX_ATTEMPTS {
            let reg2 = CompressedSavedIntegerRegister::random_with_rng(rng, config)?;
            if reg2 != reg1 {
                return Ok(Self { reg1, reg2 });
            }

            if attempt + 1 == MAX_ATTEMPTS {
                return Err(RandomGenerationError::exhausted(
                    TYPE_NAME,
                    MAX_ATTEMPTS,
                    Some(format!("unable to find register distinct from {}", reg1)),
                ));
            }
        }

        Err(RandomGenerationError::new(
            TYPE_NAME,
            "unexpected failure while generating distinct registers",
        ))
    }
}

impl MemoryAware for NotEqualCompressedSavedIntegerRegisterPair {
    fn is_memory_aware() -> bool {
        false
    }
}

impl Display for NotEqualCompressedSavedIntegerRegisterPair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, {}", self.reg1, self.reg2)
    }
}

impl ParseAsmOperand for NotEqualCompressedSavedIntegerRegisterPair {
    fn parse_asm_operand(input: &str) -> Result<Self, AsmParseError> {
        let (reg1_text, reg2_text) = input.split_once(',').ok_or_else(|| {
            AsmParseError::invalid_operand(
                "NotEqualCompressedSavedIntegerRegisterPair",
                format!("expected `<reg1>, <reg2>`, got `{}`", input.trim()),
            )
        })?;

        let reg1 = CompressedSavedIntegerRegister::parse_asm_operand(reg1_text)?;
        let reg2 = CompressedSavedIntegerRegister::parse_asm_operand(reg2_text)?;
        if reg1 == reg2 {
            return Err(AsmParseError::invalid_operand(
                "NotEqualCompressedSavedIntegerRegisterPair",
                "compressed saved register pair must contain distinct registers",
            ));
        }

        Ok(Self { reg1, reg2 })
    }
}

// --- Pseudo Instructions ---

/// Purpose metadata for `li` pseudo instructions injected ahead of real instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadImmediatePurpose {
    /// Prepare a base address register used by a subsequent memory access.
    BaseAddress,
    /// Seed the source register value consumed by a CSR write instruction.
    CsrValue,
    /// Generic/unspecified `li` usage.
    Generic,
}

/// RISC-V pseudo instructions for common operations
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PseudoInstruction {
    /// Load address - la rd, symbol (expands to auipc + addi)
    LoadAddress { rd: IntegerRegister, address: u64 },
    /// Load immediate - li rd, imm (expands to lui + addi or just addi)
    LoadImmediate {
        rd: IntegerRegister,
        immediate: i64,
        purpose: LoadImmediatePurpose,
    },
    /// Load address of label - lla rd, label (expands to auipc + addi)
    LoadLabelAddress { rd: IntegerRegister, label: String },
    /// Read fflags CSR into a general-purpose register via csrrs
    ReadFflags { rd: IntegerRegister },
    /// Raw assembly line (used for controlled sequences like safe JALR)
    Raw { asm: String },
}

impl Random for PseudoInstruction {
    type Output = Self;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        let variant = rng.random_range(0..3);
        match variant {
            0 => Ok(PseudoInstruction::LoadAddress {
                rd: IntegerRegister::random_with_rng(rng, config)?,
                address: rng.random::<u64>() & 0xFFFFFFFF, // 32-bit address
            }),
            1 => Ok(PseudoInstruction::LoadImmediate {
                rd: IntegerRegister::random_with_rng(rng, config)?,
                immediate: rng.random::<i32>() as i64, // 32-bit immediate
                purpose: LoadImmediatePurpose::Generic,
            }),
            _ => Ok(PseudoInstruction::LoadLabelAddress {
                rd: IntegerRegister::random_with_rng(rng, config)?,
                label: String::random_with_rng(rng, config)?,
            }),
        }
    }
}

impl Display for PseudoInstruction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PseudoInstruction::LoadAddress { rd, address } => {
                write!(f, "la {}, 0x{:x}", rd, address)
            }
            PseudoInstruction::LoadImmediate { rd, immediate, .. } => {
                write!(f, "li {}, {}", rd, immediate)
            }
            PseudoInstruction::LoadLabelAddress { rd, label } => {
                write!(f, "lla {}, {}", rd, label)
            }
            PseudoInstruction::ReadFflags { rd } => write!(f, "csrrs {}, fflags, x0", rd),
            PseudoInstruction::Raw { asm } => write!(f, "{}", asm),
        }
    }
}

impl RuntimeOperandAccess for PseudoInstruction {
    fn register_operands(&self) -> Vec<RuntimeRegisterOperand> {
        match self {
            Self::LoadAddress { rd, .. }
            | Self::LoadImmediate { rd, .. }
            | Self::LoadLabelAddress { rd, .. }
            | Self::ReadFflags { rd } => vec![RuntimeRegisterOperand::new(
                "rd",
                RuntimeOperandUsage::Destination,
                RuntimeRegisterRole::Plain,
                runtime_register(*rd),
            )],
            Self::Raw { .. } => Vec::new(),
        }
    }

    fn set_register_operand(
        &mut self,
        operand_name: &str,
        register: RuntimeRegisterAssignment,
    ) -> Result<bool, OperandAccessError> {
        match (self, operand_name) {
            (Self::LoadAddress { rd, .. }, "rd")
            | (Self::LoadImmediate { rd, .. }, "rd")
            | (Self::LoadLabelAddress { rd, .. }, "rd")
            | (Self::ReadFflags { rd }, "rd") => {
                set_register_from_runtime_assignment(rd, operand_name, register)
            }
            (Self::Raw { .. }, _) => Err(OperandAccessError::new(
                "pseudo raw asm",
                "raw pseudo instructions do not expose structured register operands",
            )),
            _ => Err(OperandAccessError::missing_register_operand(operand_name)),
        }
    }
}

fn parse_known_pseudo_instruction(
    trimmed: &str,
) -> Result<Option<PseudoInstruction>, AsmParseError> {
    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "la {rd}, {address}", trimmed)
    {
        let rd =
            IntegerRegister::parse_asm_operand(&captures.remove("rd").expect("capture exists"))?;
        let address = parse_asm_u64_literal(&captures.remove("address").expect("capture exists"))?;
        return Ok(Some(PseudoInstruction::LoadAddress { rd, address }));
    }

    if let Ok(mut captures) =
        parse_asm_pattern("PseudoInstruction", "li {rd}, {immediate}", trimmed)
    {
        let rd =
            IntegerRegister::parse_asm_operand(&captures.remove("rd").expect("capture exists"))?;
        let immediate =
            parse_asm_i64_literal(&captures.remove("immediate").expect("capture exists"))?;
        return Ok(Some(PseudoInstruction::LoadImmediate {
            rd,
            immediate,
            purpose: LoadImmediatePurpose::Generic,
        }));
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "lla {rd}, {label}", trimmed) {
        let rd =
            IntegerRegister::parse_asm_operand(&captures.remove("rd").expect("capture exists"))?;
        let label = captures.remove("label").expect("capture exists");
        return Ok(Some(PseudoInstruction::LoadLabelAddress { rd, label }));
    }

    if let Ok(mut captures) =
        parse_asm_pattern("PseudoInstruction", "csrrs {rd}, fflags, x0", trimmed)
    {
        let rd =
            IntegerRegister::parse_asm_operand(&captures.remove("rd").expect("capture exists"))?;
        return Ok(Some(PseudoInstruction::ReadFflags { rd }));
    }

    Ok(None)
}

fn parse_instruction_sequence_pseudo_line(input: &str) -> Result<PseudoInstruction, AsmParseError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(AsmParseError::empty_input("InstructionSequence"));
    }

    if let Some(pseudo) = parse_known_pseudo_instruction(trimmed)? {
        return Ok(pseudo);
    }

    let is_label = trimmed.ends_with(':')
        && !trimmed[..trimmed.len() - 1]
            .chars()
            .any(|ch| ch.is_ascii_whitespace());
    if is_label {
        return Ok(PseudoInstruction::Raw {
            asm: trimmed.to_string(),
        });
    }

    Err(AsmParseError::invalid_instruction(
        "InstructionSequence",
        format!("line `{trimmed}` is neither a canonical pseudo instruction nor a label raw line"),
    ))
}

impl FromStr for PseudoInstruction {
    type Err = AsmParseError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(AsmParseError::empty_input("PseudoInstruction"));
        }

        if let Some(pseudo) = parse_known_pseudo_instruction(trimmed)? {
            return Ok(pseudo);
        }

        Ok(Self::Raw {
            asm: trimmed.to_string(),
        })
    }
}

/// Instruction sequence containing zero or more pre instructions followed by a single actual instruction
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionSequence<T> {
    /// Vector of pre instructions executed before the main instruction (can be empty)
    pub pre_instructions: Vec<PseudoInstruction>,
    /// The final actual instruction
    pub instruction: T,
    /// Vector of pseudo instructions executed after the main instruction
    pub post_instructions: Vec<PseudoInstruction>,
}

impl<T> InstructionSequence<T> {
    /// Create a new instruction sequence with only the main instruction (no pseudo instructions)
    pub fn new(instruction: T) -> Self {
        Self {
            pre_instructions: Vec::new(),
            instruction,
            post_instructions: Vec::new(),
        }
    }

    /// Create a new instruction sequence with pre instructions
    pub fn with_pre_instructions(pre_instructions: Vec<PseudoInstruction>, instruction: T) -> Self {
        Self {
            pre_instructions,
            instruction,
            post_instructions: Vec::new(),
        }
    }

    /// Create a new instruction sequence with both pre and post pseudo instructions
    pub fn with_full_instructions(
        pre_instructions: Vec<PseudoInstruction>,
        instruction: T,
        post_instructions: Vec<PseudoInstruction>,
    ) -> Self {
        Self {
            pre_instructions,
            instruction,
            post_instructions,
        }
    }

    /// Add a pre instruction to the sequence
    pub fn add_pre_instruction(&mut self, pseudo_instruction: PseudoInstruction) {
        self.pre_instructions.push(pseudo_instruction);
    }

    /// Add a post pseudo instruction to the sequence
    pub fn add_post_instruction(&mut self, pseudo_instruction: PseudoInstruction) {
        self.post_instructions.push(pseudo_instruction);
    }

    /// Get a reference to the main instruction
    pub fn main_instruction(&self) -> &T {
        &self.instruction
    }

    /// Get a reference to the pre instructions
    pub fn pre_instructions(&self) -> &[PseudoInstruction] {
        &self.pre_instructions
    }

    /// Get a reference to the post pseudo instructions
    pub fn post_instructions(&self) -> &[PseudoInstruction] {
        &self.post_instructions
    }

    /// Add a value to all LoadImmediate pseudo instructions' immediate values
    pub fn add_to_load_immediate(&mut self, value: i64) {
        for pseudo in &mut self.pre_instructions {
            if let PseudoInstruction::LoadImmediate { immediate, .. } = pseudo {
                *immediate = immediate.saturating_add(value);
            }
        }
        for pseudo in &mut self.post_instructions {
            if let PseudoInstruction::LoadImmediate { immediate, .. } = pseudo {
                *immediate = immediate.saturating_add(value);
            }
        }
    }
}

impl<T: Display> Display for InstructionSequence<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Write each pseudo instruction on a separate line
        for pseudo in &self.pre_instructions {
            writeln!(f, "{}", pseudo)?;
        }
        // Write the final instruction
        write!(f, "{}", self.instruction)?;

        if self.post_instructions.is_empty() {
            return Ok(());
        }

        writeln!(f)?;
        for (idx, pseudo) in self.post_instructions.iter().enumerate() {
            if idx + 1 == self.post_instructions.len() {
                write!(f, "{}", pseudo)?;
            } else {
                writeln!(f, "{}", pseudo)?;
            }
        }
        Ok(())
    }
}

impl<T> FromStr for InstructionSequence<T>
where
    T: FromStr<Err = AsmParseError>,
{
    type Err = AsmParseError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let lines: Vec<_> = input
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();

        if lines.is_empty() {
            return Err(AsmParseError::empty_input("InstructionSequence"));
        }

        if lines.len() == 1 {
            return Ok(Self::new(lines[0].parse::<T>()?));
        }

        let mut matches = Vec::new();

        for main_idx in 0..lines.len() {
            let instruction = match lines[main_idx].parse::<T>() {
                Ok(instruction) => instruction,
                Err(_) => continue,
            };

            let pre_instructions: Result<Vec<_>, _> = lines[..main_idx]
                .iter()
                .map(|line| parse_instruction_sequence_pseudo_line(line))
                .collect();
            let pre_instructions = match pre_instructions {
                Ok(pre_instructions) => pre_instructions,
                Err(_) => continue,
            };

            let post_instructions: Result<Vec<_>, _> = lines[main_idx + 1..]
                .iter()
                .map(|line| parse_instruction_sequence_pseudo_line(line))
                .collect();
            let post_instructions = match post_instructions {
                Ok(post_instructions) => post_instructions,
                Err(_) => continue,
            };

            matches.push(Self::with_full_instructions(
                pre_instructions,
                instruction,
                post_instructions,
            ));
        }

        match matches.len() {
            1 => Ok(matches.pop().expect("single match exists")),
            0 => Err(AsmParseError::invalid_instruction(
                "InstructionSequence",
                "could not identify a unique main instruction line in the provided multi-line asm",
            )),
            count => Err(AsmParseError::invalid_instruction(
                "InstructionSequence",
                format!(
                    "found {count} possible main instruction lines; multi-line asm is ambiguous"
                ),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_config_defaults_disable_fflags_readback_and_csr_selection() {
        let config = RandomConfig::default();

        assert!(!config.append_fflags_readback);
        assert!(!config.csr_selection_config.machine_csr_operands_enabled);
        assert!(!config.csr_selection_config.supervisor_csr_operands_enabled);
        assert!(!config.csr_selection_config.hypervisor_csr_operands_enabled);
        assert!(
            !config
                .csr_selection_config
                .virtual_supervisor_csr_operands_enabled
        );
        assert!(!config.csr_selection_config.rnmi_csr_operands_enabled);
        assert!(!config.csr_selection_config.floating_csr_operands_enabled);
        assert!(!config.csr_selection_config.vector_csr_operands_enabled);
        assert!(!config.csr_selection_config.debug_csr_operands_enabled);
    }

    #[test]
    fn integer_register_reports_configured_range_errors() {
        let mut rng = rand::rng();
        let config = RandomConfig {
            register_operand_config: RegisterOperandConfig {
                integer_register_number_range: (10, 5),
                ..RegisterOperandConfig::new()
            },
            ..RandomConfig::new()
        };

        let err = IntegerRegister::random_with_rng(&mut rng, &config)
            .expect_err("expected configuration error");
        assert_eq!(err.ty(), "IntegerRegister");
        assert!(err.to_string().contains("invalid configured range"));
    }

    #[test]
    fn saved_integer_register_detects_disjoint_ranges() {
        let mut rng = rand::rng();
        let config = RandomConfig {
            register_operand_config: RegisterOperandConfig {
                integer_register_number_range: (0, 7),
                ..RegisterOperandConfig::new()
            },
            ..RandomConfig::new()
        };

        let err = SavedIntegerRegister::random_with_rng(&mut rng, &config)
            .expect_err("expected disjoint range error");
        assert_eq!(err.ty(), "SavedIntegerRegister");
        assert!(
            err.to_string()
                .contains("no SavedIntegerRegister values overlap")
        );
    }

    #[test]
    fn saved_integer_register_respects_physical_mapping() {
        let mut rng = rand::rng();
        let config = RandomConfig {
            register_operand_config: RegisterOperandConfig {
                integer_register_number_range: (18, 18),
                ..RegisterOperandConfig::new()
            },
            ..RandomConfig::new()
        };

        let reg = SavedIntegerRegister::random_with_rng(&mut rng, &config)
            .expect("expected valid saved register");
        assert_eq!(reg.get(), 2);
        assert_eq!(reg.physical_index(), 18);
    }

    #[test]
    fn compressed_saved_integer_register_detects_disjoint_ranges() {
        let mut rng = rand::rng();
        let config = RandomConfig {
            register_operand_config: RegisterOperandConfig {
                integer_register_number_range: (24, 31),
                ..RegisterOperandConfig::new()
            },
            ..RandomConfig::new()
        };

        let err = CompressedSavedIntegerRegister::random_with_rng(&mut rng, &config)
            .expect_err("expected disjoint range error");
        assert_eq!(err.ty(), "CompressedSavedIntegerRegister");
        assert!(
            err.to_string()
                .contains("no CompressedSavedIntegerRegister values overlap")
        );
    }

    #[test]
    fn compressed_saved_integer_register_respects_physical_mapping() {
        let mut rng = rand::rng();
        let config = RandomConfig {
            register_operand_config: RegisterOperandConfig {
                integer_register_number_range: (21, 21),
                ..RegisterOperandConfig::new()
            },
            ..RandomConfig::new()
        };

        let reg = CompressedSavedIntegerRegister::random_with_rng(&mut rng, &config)
            .expect("expected valid compressed saved register");
        assert_eq!(reg.get(), 5);
        assert_eq!(reg.physical_index(), 21);
    }

    #[test]
    fn base_address_register_uses_mem_config_range() {
        let mut rng = rand::rng();
        let config = RandomConfig {
            register_operand_config: RegisterOperandConfig {
                integer_register_number_range: (20, 22),
                ..RegisterOperandConfig::new()
            },
            memory_access_config: MemoryAccessConfig {
                memory_base_register_number_range: (6, 6),
                ..MemoryAccessConfig::new()
            },
            ..RandomConfig::new()
        };

        let reg = BaseAddressRegister::random_with_rng(&mut rng, &config)
            .expect("expected valid base address register");
        assert_eq!(reg.get(), 6);
    }

    #[test]
    fn validated_value_random_range_uses_memory_immediate_constraints() {
        let config = RandomConfig {
            memory_access_config: MemoryAccessConfig {
                memory_offset_immediate_range: (-5, 7),
                ..MemoryAccessConfig::new()
            },
            ..RandomConfig::new()
        };

        let (min, max) =
            <Immediate<12, true> as ValidatedValueRandomRange<i32>>::configured_random_range(
                &config,
            )
            .expect("expected valid configured range");

        assert_eq!((min, max), (-5, 7));
    }

    #[test]
    fn validated_value_random_range_clamps_unsigned_memory_minimum() {
        let config = RandomConfig {
            memory_access_config: MemoryAccessConfig {
                memory_offset_immediate_range: (-11, 5),
                ..MemoryAccessConfig::new()
            },
            ..RandomConfig::new()
        };

        let (min, max) =
            <UImmediate<5, true> as ValidatedValueRandomRange<u32>>::configured_random_range(
                &config,
            )
            .expect("expected valid configured range");

        assert_eq!((min, max), (0, 5));
    }

    #[test]
    fn validated_value_random_range_rejects_negative_unsigned_maximum() {
        let config = RandomConfig {
            memory_access_config: MemoryAccessConfig {
                memory_offset_immediate_range: (-11, -1),
                ..MemoryAccessConfig::new()
            },
            ..RandomConfig::new()
        };

        let err = <UImmediate<5, true> as ValidatedValueRandomRange<u32>>::configured_random_range(
            &config,
        )
        .expect_err("expected negative unsigned maximum to be rejected");

        assert_eq!(err.ty(), "UImmediate");
        assert!(err.to_string().contains("configured max is negative"));
    }

    #[test]
    fn validated_value_random_range_keeps_non_memory_values_unrestricted() {
        let config = RandomConfig {
            memory_access_config: MemoryAccessConfig {
                memory_offset_immediate_range: (100, 100),
                ..MemoryAccessConfig::new()
            },
            ..RandomConfig::new()
        };

        let (min, max) =
            <RoundingMode as ValidatedValueRandomRange<u8>>::configured_random_range(&config)
                .expect("expected valid configured range");

        assert_eq!((min, max), (RoundingMode::MIN, RoundingMode::MAX));
    }

    #[test]
    fn pseudo_instruction_parses_canonical_asm() {
        let load_address = "la x1, 0x10"
            .parse::<PseudoInstruction>()
            .expect("expected `la` to parse");
        assert_eq!(
            load_address,
            PseudoInstruction::LoadAddress {
                rd: IntegerRegister::new(1).expect("valid register"),
                address: 0x10,
            }
        );
        assert_eq!(load_address.to_string(), "la x1, 0x10");

        let load_immediate = "li x2, -4"
            .parse::<PseudoInstruction>()
            .expect("expected `li` to parse");
        assert_eq!(
            load_immediate,
            PseudoInstruction::LoadImmediate {
                rd: IntegerRegister::new(2).expect("valid register"),
                immediate: -4,
                purpose: LoadImmediatePurpose::Generic,
            }
        );
        assert_eq!(load_immediate.to_string(), "li x2, -4");

        let load_label = "lla x3, label_7"
            .parse::<PseudoInstruction>()
            .expect("expected `lla` to parse");
        assert_eq!(
            load_label,
            PseudoInstruction::LoadLabelAddress {
                rd: IntegerRegister::new(3).expect("valid register"),
                label: "label_7".to_string(),
            }
        );
        assert_eq!(load_label.to_string(), "lla x3, label_7");

        let read_fflags = "csrrs x4, fflags, x0"
            .parse::<PseudoInstruction>()
            .expect("expected pseudo `csrrs` to parse");
        assert_eq!(
            read_fflags,
            PseudoInstruction::ReadFflags {
                rd: IntegerRegister::new(4).expect("valid register"),
            }
        );
        assert_eq!(read_fflags.to_string(), "csrrs x4, fflags, x0");
    }

    #[test]
    fn pseudo_instruction_falls_back_to_raw_asm() {
        let raw = "custom.op x1, x2"
            .parse::<PseudoInstruction>()
            .expect("raw assembly should be preserved");

        assert_eq!(
            raw,
            PseudoInstruction::Raw {
                asm: "custom.op x1, x2".to_string(),
            }
        );
        assert_eq!(raw.to_string(), "custom.op x1, x2");
    }

    #[test]
    fn asm_operand_parsers_roundtrip_special_operands() {
        let rounding_mode = RoundingMode::parse_asm_operand("dyn")
            .expect("expected canonical rounding mode to parse");
        assert_eq!(rounding_mode.to_string(), "dyn");

        let fence_mode =
            FenceMode::parse_asm_operand("iorw").expect("expected canonical fence mode to parse");
        assert_eq!(fence_mode.to_string(), "iorw");

        let fli_constant =
            FliConstant::parse_asm_operand("0x1.0p-16").expect("expected FLI constant to parse");
        assert_eq!(fli_constant, FliConstant::PowerOfTwoN16);
        assert_eq!(fli_constant.to_string(), "0x1.0p-16");

        let saved_reg_list = SavedRegListWithStackAdjRv32::parse_display_parts("{ra, s0-s1}", 32)
            .expect("expected saved register list to parse");
        assert_eq!(saved_reg_list.to_string(), "{ra, s0-s1}, 32");

        let readable_csr =
            ReadableCsr::parse_asm_operand("fflags").expect("expected readable CSR to parse");
        assert_eq!(readable_csr.to_string(), "fflags");

        let writable_csr =
            WritableCsr::parse_asm_operand("frm").expect("expected writable CSR to parse");
        assert_eq!(writable_csr.to_string(), "frm");
    }

    #[test]
    fn parse_asm_sign_extended_literal_supports_c_lui_display_form() {
        let parsed = parse_asm_sign_extended_literal("0xfffff", 20)
            .expect("expected c.lui display literal to parse");
        assert_eq!(parsed, -1);
    }

    #[test]
    fn instruction_sequence_parser_accepts_label_raw_lines() {
        let label = parse_instruction_sequence_pseudo_line(".Lloop:")
            .expect("expected canonical label raw line to parse");
        assert_eq!(
            label,
            PseudoInstruction::Raw {
                asm: ".Lloop:".to_string(),
            }
        );
    }

    #[test]
    fn instruction_sequence_parser_rejects_non_label_raw_lines() {
        let err = parse_instruction_sequence_pseudo_line("addi x1, x2, 3")
            .expect_err("non-pseudo non-label line should be rejected");
        assert_eq!(err.kind(), AsmParseErrorKind::InvalidInstruction);
    }
}
