//! Symbol-relative address and input provenance, never a result oracle.

use std::collections::{BTreeMap, BTreeSet};

use riscv_instruction_schema::MemoryConcurrencyClass;
use riscv_instruction_types::{
    InstructionSequenceHints, PseudoInstruction, RegisterBank, RuntimeMemoryAccess,
    RuntimeOperandAccess, RuntimeOperandUsage, RuntimeRegisterOperand, XLen,
};

use crate::{RiscvInstruction, march_util::InstructionMetadataLookup};

use crate::instruction_policy::{ModeledFpCsrTarget, modeled_fp_csr_target};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Value {
    Unknown,
    Constant(u64),
    Address(u64),
    Loaded { offset: u64, width: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum CsrValueFact {
    #[default]
    Unmodelled,
    DeterministicUnknown,
    Constant(u64),
}

impl CsrValueFact {
    fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Constant(left), Self::Constant(right)) if left == right => Self::Constant(left),
            // DeterministicUnknown says that each value is stable across
            // implementations; it does not say that the values on these two
            // paths are equal. A join may keep only facts established on both
            // paths with the same concrete value.
            _ => Self::Unmodelled,
        }
    }

    fn deterministic(self) -> bool {
        !matches!(self, Self::Unmodelled)
    }

    fn map_bits(self, operand: Self, op: CsrBitOperation, mask: u64) -> Self {
        // CSRRW/CSRRWI swap writes do not depend on the old CSR value. This is
        // also true for `rd=x0`, where the architectural read is suppressed.
        if matches!(op, CsrBitOperation::Write) {
            return mask_csr_fact(operand, mask);
        }
        match (self, operand) {
            (Self::Constant(left), Self::Constant(right)) => {
                let value = match op {
                    CsrBitOperation::Write => unreachable!("swap writes returned above"),
                    CsrBitOperation::Set => left | right,
                    CsrBitOperation::Clear => left & !right,
                };
                Self::Constant(value & mask)
            }
            (left, right) if left.deterministic() && right.deterministic() => {
                Self::DeterministicUnknown
            }
            _ => Self::Unmodelled,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum CsrBitOperation {
    Write,
    Set,
    Clear,
}

#[derive(Debug, Clone, Copy)]
enum ModeledVectorCsrTarget {
    Vstart,
    Vxrm,
    Vxsat,
    Vcsr,
    Vl,
    Vtype,
    Vlenb,
}

/// Supervisor and virtual-supervisor status CSRs expose the FS and VS fields
/// relevant to the active FP/Vector state facts. `sstatus` is a restricted
/// view of `mstatus`; `vsstatus` is the corresponding virtual-supervisor CSR.
/// We intentionally do not model other privilege/status fields or claim a
/// value for a complete status-CSR read.
#[derive(Debug, Clone, Copy)]
enum ModeledStatusCsrTarget {
    Mstatus,
    Sstatus,
    Vsstatus,
}

fn modeled_status_csr_target(token: &str) -> Option<ModeledStatusCsrTarget> {
    let token = token.trim().to_ascii_lowercase();
    match token.as_str() {
        "mstatus" => Some(ModeledStatusCsrTarget::Mstatus),
        "sstatus" => Some(ModeledStatusCsrTarget::Sstatus),
        "vsstatus" => Some(ModeledStatusCsrTarget::Vsstatus),
        _ => {
            let address = token
                .strip_prefix("0x")
                .and_then(|value| u16::from_str_radix(value, 16).ok())
                .or_else(|| token.parse::<u16>().ok())?;
            match address {
                0x300 => Some(ModeledStatusCsrTarget::Mstatus),
                0x100 => Some(ModeledStatusCsrTarget::Sstatus),
                0x200 => Some(ModeledStatusCsrTarget::Vsstatus),
                _ => None,
            }
        }
    }
}

fn modeled_vector_csr_target(token: &str) -> Option<ModeledVectorCsrTarget> {
    let token = token.trim().to_ascii_lowercase();
    match token.as_str() {
        "vstart" => Some(ModeledVectorCsrTarget::Vstart),
        "vxrm" => Some(ModeledVectorCsrTarget::Vxrm),
        "vxsat" => Some(ModeledVectorCsrTarget::Vxsat),
        "vcsr" => Some(ModeledVectorCsrTarget::Vcsr),
        "vl" => Some(ModeledVectorCsrTarget::Vl),
        "vtype" => Some(ModeledVectorCsrTarget::Vtype),
        "vlenb" => Some(ModeledVectorCsrTarget::Vlenb),
        _ => {
            let address = token
                .strip_prefix("0x")
                .and_then(|value| u16::from_str_radix(value, 16).ok())
                .or_else(|| token.parse::<u16>().ok())?;
            match address {
                0x008 => Some(ModeledVectorCsrTarget::Vstart),
                0x00a => Some(ModeledVectorCsrTarget::Vxrm),
                0x009 => Some(ModeledVectorCsrTarget::Vxsat),
                0x00f => Some(ModeledVectorCsrTarget::Vcsr),
                0xc20 => Some(ModeledVectorCsrTarget::Vl),
                0xc21 => Some(ModeledVectorCsrTarget::Vtype),
                0xc22 => Some(ModeledVectorCsrTarget::Vlenb),
                _ => None,
            }
        }
    }
}

/// Abstract storage for the scalar FP CSR alias group. `fcsr[4:0]` aliases
/// `fflags`; `fcsr[7:5]` aliases `frm`. Any unsupported or ambiguous CSR
/// effect invalidates this whole group instead of assuming the named CSRs are
/// independent.
#[derive(Debug, Clone, Copy, Default)]
struct FpCsrAliasState {
    fflags: CsrValueFact,
    frm: CsrValueFact,
}

impl FpCsrAliasState {
    fn read(self, target: ModeledFpCsrTarget) -> CsrValueFact {
        match target {
            ModeledFpCsrTarget::Fflags => self.fflags,
            ModeledFpCsrTarget::Frm => self.frm,
            ModeledFpCsrTarget::Fcsr => match (self.fflags, self.frm) {
                (CsrValueFact::Constant(flags), CsrValueFact::Constant(rounding)) => {
                    CsrValueFact::Constant((flags & 0x1f) | ((rounding & 0x7) << 5))
                }
                (flags, rounding) if flags.deterministic() && rounding.deterministic() => {
                    CsrValueFact::DeterministicUnknown
                }
                _ => CsrValueFact::Unmodelled,
            },
        }
    }

    fn write(&mut self, target: ModeledFpCsrTarget, value: CsrValueFact) {
        match target {
            ModeledFpCsrTarget::Fflags => self.fflags = mask_csr_fact(value, 0x1f),
            // `frm` is WARL and only the standard rounding-mode encodings
            // 0..=4 are defined. A write of 5..=7 may be coerced differently
            // by otherwise-correct implementations, so the masked field is
            // not a portable constant. Likewise a deterministic-but-unknown
            // source does not prove that it avoids a reserved encoding.
            ModeledFpCsrTarget::Frm => {
                self.frm = legal_fp_rounding_mode(mask_csr_fact(value, 0x7));
            }
            ModeledFpCsrTarget::Fcsr => {
                self.fflags = match value {
                    CsrValueFact::Constant(bits) => CsrValueFact::Constant(bits & 0x1f),
                    CsrValueFact::DeterministicUnknown => CsrValueFact::DeterministicUnknown,
                    CsrValueFact::Unmodelled => CsrValueFact::Unmodelled,
                };
                self.frm = legal_fp_rounding_mode(match value {
                    CsrValueFact::Constant(bits) => CsrValueFact::Constant((bits >> 5) & 0x7),
                    CsrValueFact::DeterministicUnknown | CsrValueFact::Unmodelled => {
                        CsrValueFact::Unmodelled
                    }
                });
            }
        }
    }

    fn merge(self, other: Self) -> Self {
        Self {
            fflags: self.fflags.merge(other.fflags),
            frm: self.frm.merge(other.frm),
        }
    }
}

fn legal_fp_rounding_mode(value: CsrValueFact) -> CsrValueFact {
    match value {
        CsrValueFact::Constant(mode) if mode <= 4 => CsrValueFact::Constant(mode),
        CsrValueFact::Constant(_) | CsrValueFact::DeterministicUnknown | CsrValueFact::Unmodelled => {
            CsrValueFact::Unmodelled
        }
    }
}

/// Small effect model for vector control state. The `vcsr[2:1]` field aliases
/// `vxrm`, and `vcsr[0]` aliases `vxsat`. VL/VTYPE facts are retained only for
/// the supported, profile-bounded VSET forms below; unsupported configuration
/// changes invalidate them. VSTART is tracked separately because it is
/// XLEN-wide and is reset by successful vector instructions.
#[derive(Debug, Clone, Copy, Default)]
struct VectorCsrAliasState {
    vstart: CsrValueFact,
    vxrm: CsrValueFact,
    vxsat: CsrValueFact,
    vl: CsrValueFact,
    vtype: CsrValueFact,
    /// Optional profile facts used only to calculate VL when AVL is nonzero.
    /// They are never inferred from a VSET instruction or an assumed default.
    vlen_bits: Option<u32>,
    elen_bits: Option<u16>,
    /// Lane-zero transfers are deterministic only after a valid vector
    /// configuration with at least one active element has been established.
    /// This deliberately does not claim that the complete register group is
    /// deterministic.
    lane_zero_active: bool,
    /// Whether the current configuration is a supported undisturbed m1 form
    /// for the narrow lane-zero transfer rules below.
    lane_zero_shape_supported: bool,
}

impl VectorCsrAliasState {
    fn read(self, target: ModeledVectorCsrTarget) -> CsrValueFact {
        match target {
            ModeledVectorCsrTarget::Vstart => self.vstart,
            ModeledVectorCsrTarget::Vxrm => self.vxrm,
            ModeledVectorCsrTarget::Vxsat => self.vxsat,
            ModeledVectorCsrTarget::Vl => self.vl,
            ModeledVectorCsrTarget::Vtype => self.vtype,
            ModeledVectorCsrTarget::Vlenb => self
                .vlen_bits
                .map(|bits| CsrValueFact::Constant(u64::from(bits / 8)))
                .unwrap_or(CsrValueFact::Unmodelled),
            ModeledVectorCsrTarget::Vcsr => match (self.vxrm, self.vxsat) {
                (CsrValueFact::Constant(rounding), CsrValueFact::Constant(saturated)) => {
                    CsrValueFact::Constant(((rounding & 0b11) << 1) | (saturated & 1))
                }
                (rounding, saturated)
                    if rounding.deterministic() && saturated.deterministic() =>
                {
                    CsrValueFact::DeterministicUnknown
                }
                _ => CsrValueFact::Unmodelled,
            },
        }
    }

    fn write(&mut self, target: ModeledVectorCsrTarget, value: CsrValueFact) {
        match target {
            ModeledVectorCsrTarget::Vstart => self.vstart = value,
            ModeledVectorCsrTarget::Vxrm => self.vxrm = mask_csr_fact(value, 0b11),
            ModeledVectorCsrTarget::Vxsat => self.vxsat = mask_csr_fact(value, 1),
            // VL, VTYPE, and VLENB are architecturally read-only. A requested
            // write is handled as an unsupported/trapping access by the
            // caller; it must never be modeled as a successful state update.
            ModeledVectorCsrTarget::Vl
            | ModeledVectorCsrTarget::Vtype
            | ModeledVectorCsrTarget::Vlenb => {}
            ModeledVectorCsrTarget::Vcsr => {
                self.vxrm = match value {
                    CsrValueFact::Constant(bits) => CsrValueFact::Constant((bits >> 1) & 0b11),
                    CsrValueFact::DeterministicUnknown => CsrValueFact::DeterministicUnknown,
                    CsrValueFact::Unmodelled => CsrValueFact::Unmodelled,
                };
                self.vxsat = match value {
                    CsrValueFact::Constant(bits) => CsrValueFact::Constant(bits & 1),
                    CsrValueFact::DeterministicUnknown => CsrValueFact::DeterministicUnknown,
                    CsrValueFact::Unmodelled => CsrValueFact::Unmodelled,
                };
            }
        }
    }

    fn is_read_only(target: ModeledVectorCsrTarget) -> bool {
        matches!(
            target,
            ModeledVectorCsrTarget::Vl
                | ModeledVectorCsrTarget::Vtype
                | ModeledVectorCsrTarget::Vlenb
        )
    }

    fn merge(self, other: Self) -> Self {
        Self {
            vstart: self.vstart.merge(other.vstart),
            vxrm: self.vxrm.merge(other.vxrm),
            vxsat: self.vxsat.merge(other.vxsat),
            vl: self.vl.merge(other.vl),
            vtype: self.vtype.merge(other.vtype),
            vlen_bits: if self.vlen_bits == other.vlen_bits {
                self.vlen_bits
            } else {
                None
            },
            elen_bits: if self.elen_bits == other.elen_bits {
                self.elen_bits
            } else {
                None
            },
            lane_zero_active: self.lane_zero_active && other.lane_zero_active,
            lane_zero_shape_supported: self.lane_zero_shape_supported
                && other.lane_zero_shape_supported,
        }
    }
}

#[derive(Debug, Clone)]
struct VectorRegisterState {
    /// Knowledge of the complete physical vector register. This is stronger
    /// than `lane_zero_knowledge`: it is published only for an explicitly
    /// modeled, unmasked m1 operation with exact VSTART=0 and VL=VLMAX.
    /// Wider LMUL/EMUL groups and operations with implicit vector state remain
    /// unknown until a separate group contract models their full footprint.
    whole_register_knowledge: [RegisterKnowledge; 32],
    whole_register_dependencies: [BTreeSet<usize>; 32],
    lane_zero_knowledge: [RegisterKnowledge; 32],
    lane_zero_dependencies: [BTreeSet<usize>; 32],
    versions: [u64; 32],
}

impl VectorRegisterState {
    fn new() -> Self {
        Self {
            whole_register_knowledge: [RegisterKnowledge::Uninitialized; 32],
            whole_register_dependencies: std::array::from_fn(|_| BTreeSet::new()),
            lane_zero_knowledge: [RegisterKnowledge::Uninitialized; 32],
            lane_zero_dependencies: std::array::from_fn(|_| BTreeSet::new()),
            versions: [0; 32],
        }
    }

    fn invalidate_all(&mut self) {
        self.invalidate_whole_registers();
        for register in 0..32 {
            if self.lane_zero_knowledge[register] != RegisterKnowledge::Uninitialized {
                self.lane_zero_knowledge[register] =
                    RegisterKnowledge::ArchitecturallyNondeterministic;
            }
            self.lane_zero_dependencies[register].clear();
            self.versions[register] = self.versions[register].wrapping_add(1);
        }
    }

    /// Drop every complete-register fact after an instruction whose EMUL or
    /// implicit group footprint is outside the narrowly modeled m1 subset.
    /// Lane-zero facts remain separate so the existing scalar-transfer model
    /// can keep its independently justified facts.
    fn invalidate_whole_registers(&mut self) {
        for register in 0..32 {
            if self.whole_register_knowledge[register] != RegisterKnowledge::Uninitialized {
                self.whole_register_knowledge[register] =
                    RegisterKnowledge::ArchitecturallyNondeterministic;
            }
            self.whole_register_dependencies[register].clear();
        }
    }
}

fn mask_csr_fact(value: CsrValueFact, mask: u64) -> CsrValueFact {
    match value {
        CsrValueFact::Constant(bits) => CsrValueFact::Constant(bits & mask),
        other => other,
    }
}

#[derive(Debug, Clone, Copy)]
struct DecodedCsrInstruction {
    target: Option<ModeledFpCsrTarget>,
    vector_target: Option<ModeledVectorCsrTarget>,
    status_target: Option<ModeledStatusCsrTarget>,
    operation: CsrBitOperation,
    source: CsrValueFact,
    reads: bool,
    writes: bool,
    write_to_read_only_target: bool,
}

fn parse_integer_register(token: &str) -> Option<u8> {
    let number = token.trim().strip_prefix('x')?.parse::<u8>().ok()?;
    (number < 32).then_some(number)
}

fn parse_small_immediate(token: &str) -> Option<u8> {
    let token = token.trim();
    let value = if let Some(hex) = token.strip_prefix("0x") {
        u8::from_str_radix(hex, 16).ok()
    } else {
        token.parse::<u8>().ok()
    }?;
    (value < 32).then_some(value)
}

fn parse_unsigned_immediate(token: &str) -> Option<u64> {
    let token = token.trim();
    token
        .strip_prefix("0x")
        .and_then(|hex| u64::from_str_radix(hex, 16).ok())
        .or_else(|| token.parse::<u64>().ok())
}

/// Parse the library's numeric VTYPE spelling or the standard assembler
/// tuple (`eSEW,m1,ta|tu,ma|mu`). This transfer intentionally admits only the
/// integer-LMUL-one domain; fractional/wide groups and reserved encodings need
/// a richer shape contract and remain unmodelled.
fn parse_vector_vtype(operands: &[String]) -> Option<u64> {
    if operands.len() == 3 {
        return operands
            .get(2)
            .and_then(|value| parse_unsigned_immediate(value))
            .filter(|value| *value <= 0xff);
    }
    if operands.len() != 6 {
        return None;
    }
    let sew = operands[2].strip_prefix('e')?.parse::<u16>().ok()?;
    if !matches!(sew, 8 | 16 | 32 | 64 | 128) || operands[3] != "m1" {
        return None;
    }
    let tail_agnostic = match operands[4].as_str() {
        "ta" => 1u64,
        "tu" => 0,
        _ => return None,
    };
    let mask_agnostic = match operands[5].as_str() {
        "ma" => 1u64,
        "mu" => 0,
        _ => return None,
    };
    let vsew = u64::from(sew.trailing_zeros() - 3);
    Some((vsew << 3) | (tail_agnostic << 6) | (mask_agnostic << 7))
}

/// Return SEW only for an exactly decoded VTYPE that this small transfer can
/// reason about. With no explicit ELEN profile, e8 is the only shape admitted;
/// no implementation width is guessed.
fn supported_vector_vtype_sew(vtype: u64, elen_bits: Option<u16>) -> Option<u16> {
    if vtype > 0xff || vtype & 0b111 != 0 {
        return None;
    }
    let vsew = (vtype >> 3) & 0b111;
    let sew = 8u16.checked_shl(u32::try_from(vsew).ok()?)?;
    if sew > elen_bits.unwrap_or(8) {
        return None;
    }
    Some(sew)
}

fn combine_register_knowledge(inputs: &[RegisterKnowledge]) -> RegisterKnowledge {
    if inputs.contains(&RegisterKnowledge::Uninitialized) {
        RegisterKnowledge::Uninitialized
    } else if inputs
        .iter()
        .any(|knowledge| *knowledge != RegisterKnowledge::DeterministicUnknown)
    {
        RegisterKnowledge::ArchitecturallyNondeterministic
    } else {
        RegisterKnowledge::DeterministicUnknown
    }
}

fn is_deterministic_fp_gpr_result(mnemonic: &str) -> bool {
    // Direct scalar FEQ/FLT/FLE encodings are deterministic GPR producers
    // whenever their FPR sources are deterministic. They have no rounding
    // mode operand, so FRM is not an input to these comparisons. The fcvt.w*
    // and fcvt.l* prefixes below also cover their fixed (static) rounding
    // spellings; dynamic forms are gated separately by floating_inputs_knowledge.
    mnemonic.starts_with("fmv.x.")
        || mnemonic.starts_with("fclass.")
        || ["feq.", "flt.", "fle."]
            .iter()
            .any(|prefix| mnemonic.starts_with(prefix))
        || ["fcvt.w", "fcvt.wu", "fcvt.l", "fcvt.lu"]
            .iter()
            .any(|prefix| mnemonic.starts_with(prefix))
}

/// Whether a scalar FP instruction is known to leave accrued exception flags
/// unchanged, or may update them. `None` is deliberately fail-closed: a newly
/// modeled FP spelling must not inherit an old deterministic fflags fact.
fn scalar_fp_flag_effect(mnemonic: &str) -> Option<bool> {
    let operation = mnemonic.split('.').next()?;
    match operation {
        // FP comparisons may accrue NV for signaling NaNs (and FLT/FLE also
        // signal for quiet NaNs). The state transfer tracks only that the
        // flags may change; it deliberately does not infer exact fflags bits.
        "fadd" | "fsub" | "fmul" | "fdiv" | "fsqrt" | "fmadd" | "fmsub" | "fnmsub"
        | "fnmadd" | "fcvt" | "feq" | "flt" | "fle" | "fmin" | "fmax" => Some(true),
        "fmv" | "fli" | "fclass" | "fsgnj" | "fsgnjn" | "fsgnjx" | "flh" | "flw"
        | "fld" | "flq" | "fsh" | "fsw" | "fsd" | "fsq" => Some(false),
        _ => None,
    }
}

/// These exact Vector FP encodings only move an already-defined scalar FP
/// value into or out of vector element storage. They perform no FP arithmetic
/// and cannot accrue `fflags`. Keep the list spelling-specific so a new
/// `vfmv.*` encoding does not inherit this effect accidentally.
fn vector_fp_move_preserves_fflags(mnemonic: &str) -> bool {
    matches!(
        mnemonic,
        "vfmv.v.f" | "vfmv.s.f" | "vfmv.f.s"
    )
}

/// Exact non-arithmetic Vector FP operations that do not accrue scalar
/// `fflags`. Vector FP arithmetic can have only Vector-register operands (for
/// example `vfadd.vv`), so `touches_floating_point()` alone is not a complete
/// detector for implicit floating-point status effects.
fn vector_fp_operation_preserves_fflags(mnemonic: &str) -> bool {
    if vector_fp_move_preserves_fflags(mnemonic) {
        return true;
    }
    matches!(
        mnemonic.split('.').next().unwrap_or(mnemonic),
        "vfclass" | "vfsgnj" | "vfsgnjn" | "vfsgnjx"
    )
}

/// Whether a vector integer opcode has a result transfer in the bounded
/// whole-register model below. Keep target eligibility tied to this exact
/// operation family: a catalog-shaped `.vv`/`.vx`/`.vi` encoding alone does
/// not prove element-wise behavior (for example, vector crypto and Zvbc
/// operations can use similar operand banks while requiring different
/// state/element semantics).
pub(super) fn vector_integer_result_transfer_is_modeled(mnemonic: &str) -> bool {
    let Some((operation, form)) = mnemonic.rsplit_once('.') else {
        return false;
    };
    match operation {
        // These base vector arithmetic/logic instructions define all three
        // operand forms. In particular, subtraction has no `.vi` encoding;
        // immediate reverse subtraction is the separate `vrsub.vi` form,
        // which is intentionally outside this transfer family.
        "vadd" | "vand" | "vor" | "vxor" | "vsll" | "vsrl" | "vsra" => {
            matches!(form, "vv" | "vx" | "vi")
        }
        // Multiply, divide/remainder, and min/max define vector-vector and
        // vector-scalar forms, but no immediate form. Keep those impossible
        // spellings out of both whole-register and lane-zero result transfer.
        "vsub" | "vmul" | "vmulh" | "vmulhu" | "vmulhsu" | "vdiv" | "vdivu" | "vrem"
        | "vremu" | "vmin" | "vminu" | "vmax" | "vmaxu" => matches!(form, "vv" | "vx"),
        _ => false,
    }
}

/// Effect on the Vector `vxsat` sticky flag. `None` means the instruction is
/// outside this small effect directory and must invalidate the abstract flag
/// fact. In particular, an unfamiliar vector opcode must not inherit a
/// preservation rule merely because it is not one of the known saturating
/// operations.
fn vector_vxsat_effect(instruction: &RiscvInstruction, mnemonic: &str) -> Option<bool> {
    let operation = mnemonic.split('.').next().unwrap_or(mnemonic);
    if matches!(
        operation,
        "vsaddu" | "vsadd" | "vssubu" | "vssub" | "vsmul" | "vnclipu" | "vnclip"
    ) {
        return Some(true);
    }

    // These exact vector result families have explicit non-saturating result
    // transfers below. Their architectural arithmetic wraps or selects bits;
    // it does not update VXSAT.
    if vector_integer_result_transfer_is_modeled(mnemonic)
        || matches!(
            mnemonic,
            "vmv.v.i" | "vmv.v.x" | "vmv.s.x" | "vmv.v.v" | "vfmv.v.f" | "vfmv.s.f" | "vfmv.f.s"
        )
    {
        return Some(false);
    }

    // Vector loads/stores do not update VXSAT. Use the typed catalog memory
    // effect rather than a spelling prefix so future vector-like operations
    // do not acquire this rule accidentally.
    let memory_class = instruction
        .instruction_metadata()?
        .concurrency_semantics()?
        .class;
    if matches!(
        memory_class,
        MemoryConcurrencyClass::PlainLoad | MemoryConcurrencyClass::PlainStore
    ) && instruction
        .memory_operands()
        .iter()
        .any(|memory| memory.access == RuntimeMemoryAccess::Vector)
    {
        return Some(false);
    }

    None
}

fn is_deterministic_fp_register_result(
    instruction: &RiscvInstruction,
    mnemonic: &str,
) -> bool {
    if mnemonic.starts_with("fmv.")
        || ["fsgnj.", "fsgnjn.", "fsgnjx."]
            .iter()
            .any(|prefix| mnemonic.starts_with(prefix))
    {
        return true;
    }
    let sources = instruction
        .register_operands()
        .into_iter()
        .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
        .collect::<Vec<_>>();
    if sources.is_empty() {
        return false;
    }
    let operation = mnemonic.split('.').next().unwrap_or(mnemonic);
    let deterministic_scalar_arithmetic = matches!(
        operation,
        "fadd"
            | "fsub"
            | "fmul"
            | "fdiv"
            | "fsqrt"
            | "fmadd"
            | "fmsub"
            | "fnmsub"
            | "fnmadd"
            | "fmin"
            | "fmax"
    );
    let scalar_conversion = operation == "fcvt"
        && sources.iter().all(|operand| {
            matches!(
                operand.register.bank,
                RegisterBank::Integer | RegisterBank::FloatingPoint
            )
        });
    (deterministic_scalar_arithmetic || scalar_conversion)
        && sources.iter().all(|operand| {
            matches!(
                operand.register.bank,
                RegisterBank::Integer | RegisterBank::FloatingPoint
            )
        })
}

fn decode_csr_instruction(
    instruction: &RiscvInstruction,
    state: &RegisterValues,
) -> Option<DecodedCsrInstruction> {
    let rendered = instruction.to_string();
    let mut tokens = rendered.split_whitespace();
    let mnemonic = tokens.next()?;
    let operands = tokens.collect::<Vec<_>>().join(" ");
    let operands = operands
        .split(',')
        .map(str::trim)
        .collect::<Vec<_>>();
    let destination = parse_integer_register(*operands.first()?)?;
    let target_name = *operands.get(1)?;
    let target = modeled_fp_csr_target(target_name);
    let vector_target = modeled_vector_csr_target(target_name);
    let status_target = modeled_status_csr_target(target_name);
    let (operation, immediate_source, source_register, reads, writes) = match mnemonic {
        "csrrw" => (
            CsrBitOperation::Write,
            None,
            Some(parse_integer_register(*operands.get(2)?)?),
            destination != 0,
            true,
        ),
        "csrrs" => {
            let source = parse_integer_register(*operands.get(2)?)?;
            (
                CsrBitOperation::Set,
                None,
                Some(source),
                true,
                source != 0,
            )
        }
        "csrrc" => {
            let source = parse_integer_register(*operands.get(2)?)?;
            (
                CsrBitOperation::Clear,
                None,
                Some(source),
                true,
                source != 0,
            )
        }
        "csrrwi" => {
            let immediate = parse_small_immediate(*operands.get(2)?)?;
            (
                CsrBitOperation::Write,
                Some(immediate),
                None,
                destination != 0,
                true,
            )
        }
        "csrrsi" => {
            let immediate = parse_small_immediate(*operands.get(2)?)?;
            (
                CsrBitOperation::Set,
                Some(immediate),
                None,
                true,
                immediate != 0,
            )
        }
        "csrrci" => {
            let immediate = parse_small_immediate(*operands.get(2)?)?;
            (
                CsrBitOperation::Clear,
                Some(immediate),
                None,
                true,
                immediate != 0,
            )
        }
        _ => return None,
    };
    let source = if let Some(immediate) = immediate_source {
                CsrValueFact::Constant(u64::from(immediate))
    } else if let Some(register) = source_register {
        if register == 0 {
            CsrValueFact::Constant(0)
        } else {
            match (state.4[register as usize], state.0[register as usize]) {
                (RegisterKnowledge::DeterministicUnknown, Value::Constant(value)) => {
                    CsrValueFact::Constant(value)
                }
                (RegisterKnowledge::DeterministicUnknown, _) => {
                    CsrValueFact::DeterministicUnknown
                }
                _ => CsrValueFact::Unmodelled,
            }
        }
    } else {
        return None;
    };
    Some(DecodedCsrInstruction {
        target,
        vector_target,
        status_target,
        operation,
        source,
        reads,
        writes,
        write_to_read_only_target: writes
            && vector_target.is_some_and(VectorCsrAliasState::is_read_only),
    })
}

/// Cross-implementation knowledge of the current GPR value, separate from
/// whether this generator knows its concrete bits. `ArchitecturallyNondeterministic`
/// is used conservatively for effects this small transfer model cannot certify.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RegisterKnowledge {
    Uninitialized,
    DeterministicUnknown,
    ArchitecturallyNondeterministic,
}

/// Conservative unsigned interval for a deterministic GPR value.
/// `step_bytes == 0` denotes one exact value; otherwise every represented
/// value is congruent to `minimum` modulo `step_bytes`. The interval may
/// over-approximate holes, which is safe for rejecting bounded address sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScalarRange {
    pub minimum: u64,
    pub maximum: u64,
    pub step_bytes: u64,
}

impl ScalarRange {
    fn exact(value: u64) -> Self {
        Self {
            minimum: value,
            maximum: value,
            step_bytes: 0,
        }
    }

    fn shifted(self, delta: i64) -> Option<Self> {
        let shift = |value: u64| {
            if delta >= 0 {
                value.checked_add(delta as u64)
            } else {
                value.checked_sub(delta.unsigned_abs())
            }
        };
        Some(Self {
            minimum: shift(self.minimum)?,
            maximum: shift(self.maximum)?,
            step_bytes: self.step_bytes,
        })
    }

    fn shifted_left(self, amount: u32) -> Option<Self> {
        let scale = 1u64.checked_shl(amount)?;
        Some(Self {
            minimum: self.minimum.checked_mul(scale)?,
            maximum: self.maximum.checked_mul(scale)?,
            step_bytes: if self.step_bytes == 0 {
                0
            } else {
                self.step_bytes.checked_mul(scale)?
            },
        })
    }

    fn added(self, other: Self) -> Option<Self> {
        Some(Self {
            minimum: self.minimum.checked_add(other.minimum)?,
            maximum: self.maximum.checked_add(other.maximum)?,
            step_bytes: gcd(self.step_bytes, other.step_bytes),
        })
    }

    /// Bound a non-wrapping unsigned subtraction. The lower interval bound
    /// uses `other.maximum`, which need not itself be reachable for a
    /// conservative range (for example, `[0, 3]` with stride 2 represents
    /// only even values). Include that endpoint's displacement when
    /// constructing the congruence; otherwise the lower bound can claim the
    /// wrong residue and make later address-alignment checks unsound.
    fn subtracted(self, other: Self) -> Option<Self> {
        let minimum = self.minimum.checked_sub(other.maximum)?;
        let maximum = self.maximum.checked_sub(other.minimum)?;
        let endpoint_displacement = other.maximum.checked_sub(other.minimum)?;
        Some(Self {
            minimum,
            maximum,
            step_bytes: gcd(
                gcd(self.step_bytes, other.step_bytes),
                endpoint_displacement,
            ),
        })
    }

    /// Return a congruence-safe hull containing values from either range.
    /// The difference between the range origins is part of the stride: simply
    /// taking the GCD of the two strides would be unsound when their values
    /// occupy different residues (for example, one range contains odds and
    /// the other evens).
    fn joined(self, other: Self) -> Self {
        let minimum = self.minimum.min(other.minimum);
        let maximum = self.maximum.max(other.maximum);
        let step_bytes = gcd(
            gcd(self.step_bytes, other.step_bytes),
            self.minimum.abs_diff(other.minimum),
        );
        Self {
            minimum,
            maximum,
            step_bytes,
        }
    }

}

/// Bounded symbol-relative addresses that a deterministic GPR may hold.
/// Offsets are inclusive and `step_bytes` has the same meaning as in
/// [`ScalarRange`]. The generator currently owns one data symbol per pair, so
/// keeping this fact symbol-relative is sufficient for private-window checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddressDomain {
    pub minimum_offset: u64,
    pub maximum_offset: u64,
    pub step_bytes: u64,
}

impl AddressDomain {
    fn exact(offset: u64) -> Self {
        Self {
            minimum_offset: offset,
            maximum_offset: offset,
            step_bytes: 0,
        }
    }

    fn shifted(self, delta: i64) -> Option<Self> {
        let shift = |value: u64| {
            if delta >= 0 {
                value.checked_add(delta as u64)
            } else {
                value.checked_sub(delta.unsigned_abs())
            }
        };
        Some(Self {
            minimum_offset: shift(self.minimum_offset)?,
            maximum_offset: shift(self.maximum_offset)?,
            step_bytes: self.step_bytes,
        })
    }

    fn added(self, scalar: ScalarRange) -> Option<Self> {
        Some(Self {
            minimum_offset: self.minimum_offset.checked_add(scalar.minimum)?,
            maximum_offset: self.maximum_offset.checked_add(scalar.maximum)?,
            step_bytes: gcd(self.step_bytes, scalar.step_bytes),
        })
    }

}

fn gcd(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

/// Versioned identity of one architectural GPR value within a hart's
/// instruction stream. The register number identifies physical allocation;
/// the version distinguishes an older value from later WAW definitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct RegisterVersion {
    pub register: u8,
    pub version: u64,
}

/// Version identity for a floating-point architectural register. This distinct
/// type keeps an `fN` version separate from the numerically equal `xN` one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct FloatingRegisterVersion {
    pub register: u8,
    pub version: u64,
}

/// Identity for one vector architectural-register version. `lane_zero` facts
/// are intentionally narrow and are not interchangeable with whole-register
/// contents or group shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct VectorRegisterVersion {
    pub register: u8,
    pub version: u64,
}

#[derive(Debug, Clone)]
struct FloatingRegisterState {
    knowledge: [RegisterKnowledge; 32],
    versions: [u64; 32],
    dependencies: [BTreeSet<usize>; 32],
}

impl FloatingRegisterState {
    fn new() -> Self {
        Self {
            knowledge: [RegisterKnowledge::Uninitialized; 32],
            versions: [0; 32],
            dependencies: std::array::from_fn(|_| BTreeSet::new()),
        }
    }

    fn invalidate_all(&mut self) {
        for register in 0..32 {
            if self.knowledge[register] != RegisterKnowledge::Uninitialized {
                self.knowledge[register] = RegisterKnowledge::ArchitecturallyNondeterministic;
            }
            self.versions[register] = self.versions[register].wrapping_add(1);
            self.dependencies[register].clear();
        }
    }
}

/// Per-byte provenance for the most recent statically modeled memory write.
/// `store_site` is the hart-local architectural instruction ordinal. A missing
/// site means the byte came from the input image or from an effect this small
/// model does not identify. GPR and FPR source versions are kept separately;
/// `certain` is false for conditional or skipped writes, where the candidate
/// store is not guaranteed to be the read source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MemoryByteVersion {
    pub byte_offset: u64,
    pub store_site: Option<usize>,
    pub store_version: u64,
    pub store_byte_index: u8,
    pub data_register: Option<u8>,
    pub data_register_version: Option<u64>,
    pub floating_data_register: Option<u8>,
    pub floating_data_register_version: Option<u64>,
    /// Whole-vector source register for the narrowly modeled VLEN=128,
    /// e8/m1 vector-memory path. A group count is recorded explicitly so a
    /// byte readback cannot silently reinterpret a future wider group.
    pub vector_data_register: Option<u8>,
    pub vector_data_register_version: Option<u64>,
    pub vector_data_register_count: Option<u8>,
    pub vector_data_knowledge: Option<RegisterKnowledge>,
    /// Whether the value of this write-time GPR version is cross-implementation
    /// deterministic. This does not assert that the write is the eventual
    /// reads-from source; `certain` carries that separate fact.
    pub data_deterministic: bool,
    pub certain: bool,
}

#[derive(Debug, Clone, Copy)]
struct MemoryAccessPlan {
    address: u64,
    width: u8,
    reads: bool,
    writes: bool,
    conditional_write: bool,
    data_register: Option<u8>,
    floating_data_register: Option<u8>,
    vector_memory: bool,
    vector_data_register: Option<u8>,
    vector_data_register_count: Option<u8>,
}

/// Values and syntactic load provenance are deliberately separate. `xor r,r`
/// has a known zero value while still carrying the dependencies of `r`.
#[derive(Clone)]
pub(crate) struct RegisterValues(
    pub [Value; 32],
    [BTreeSet<usize>; 32],
    [Option<usize>; 32],
    [u64; 32],
    [RegisterKnowledge; 32],
    BTreeMap<u64, MemoryByteVersion>,
    u64,
    Vec<MemoryByteVersion>,
    bool,
    [Option<ScalarRange>; 32],
    [Option<AddressDomain>; 32],
    [Value; 32],
    FpCsrAliasState,
    VectorCsrAliasState,
    FloatingRegisterState,
    VectorRegisterState,
    Option<XLen>,
);

impl RegisterValues {
    pub fn new() -> Self {
        Self::new_with_optional_xlen(None)
    }

    pub fn new_with_xlen(xlen: XLen) -> Self {
        Self::new_with_optional_xlen(Some(xlen))
    }

    fn new_with_optional_xlen(xlen: Option<XLen>) -> Self {
        let mut values = [Value::Unknown; 32];
        values[0] = Value::Constant(0);
        let mut knowledge = [RegisterKnowledge::Uninitialized; 32];
        // x0 is always defined. `knowledge()` already special-cases it, but
        // transfers also inspect the backing array directly when propagating
        // source knowledge, so keep both views consistent.
        knowledge[0] = RegisterKnowledge::DeterministicUnknown;
        let mut scalar_ranges = [None; 32];
        scalar_ranges[0] = Some(ScalarRange::exact(0));
        let mut fact_values = [Value::Unknown; 32];
        fact_values[0] = Value::Constant(0);
        Self(
            values,
            std::array::from_fn(|_| BTreeSet::new()),
            [None; 32],
            [0; 32],
            knowledge,
            BTreeMap::new(),
            0,
            Vec::new(),
            false,
            scalar_ranges,
            [None; 32],
            fact_values,
            FpCsrAliasState::default(),
            VectorCsrAliasState::default(),
            FloatingRegisterState::new(),
            VectorRegisterState::new(),
            xlen,
        )
    }

    fn gpr_width_mask(&self) -> u64 {
        match self.16 {
            Some(XLen::X32) => u64::from(u32::MAX),
            Some(XLen::X64) | None => u64::MAX,
        }
    }

    fn normalize_gpr_constant(&self, value: u64) -> u64 {
        value & self.gpr_width_mask()
    }

    fn valid_shift_amount(&self, amount: i64) -> Option<u32> {
        let width = i64::from(self.16.map(XLen::bits).unwrap_or(64));
        (0..width).contains(&amount).then_some(amount as u32)
    }

    /// Evaluate the bounded scalar integer subset whose inputs are exact.
    /// The caller uses this only when XLEN is known, so RV32 wraparound,
    /// signed comparisons, and word-result sign extension are handled using
    /// the actual architectural width. Unsupported families remain
    /// deterministic-unknown in the separate knowledge lattice.
    fn integer_constant_result(
        &self,
        mnemonic: &str,
        sources: &[usize],
        immediate: Option<i64>,
    ) -> Option<u64> {
        let xlen = self.16?;
        let width = xlen.bits();
        let mask = self.gpr_width_mask();
        let source = |index: usize| match self.0.get(index).copied()? {
            Value::Constant(value) => Some(value & mask),
            _ => None,
        };
        let signed = |value: u64| -> i64 {
            match xlen {
                XLen::X32 => i64::from(value as u32 as i32),
                XLen::X64 => value as i64,
            }
        };
        let carryless_product = |left: u64, right: u64| {
            let mut product = 0u128;
            for bit in 0..width {
                if (right >> bit) & 1 != 0 {
                    product ^= u128::from(left) << bit;
                }
            }
            product
        };
        let shift_mask = u32::from(width - 1);
        let result = match (mnemonic, sources) {
            ("add", [left, right]) => source(*left)?.wrapping_add(source(*right)?),
            ("c.add", [left, right]) => source(*left)?.wrapping_add(source(*right)?),
            ("c.addw", [left, right]) if xlen == XLen::X64 => {
                (source(*left)? as u32).wrapping_add(source(*right)? as u32) as i32 as i64 as u64
            }
            ("sub", [left, right]) => source(*left)?.wrapping_sub(source(*right)?),
            // C.SUB/C.SUBW read the old destination as the left operand.
            // The compact encoding exposes the other source separately, so
            // the read-modify-write source is appended by the common state
            // transfer after the explicit source list.
            ("c.sub", [other, old_destination]) => {
                source(*old_destination)?.wrapping_sub(source(*other)?)
            }
            ("c.subw", [other, old_destination]) if xlen == XLen::X64 => {
                (source(*old_destination)? as u32).wrapping_sub(source(*other)? as u32) as i32
                    as i64 as u64
            }
            ("and", [left, right]) => source(*left)? & source(*right)?,
            ("c.and", [left, right]) => source(*left)? & source(*right)?,
            ("or", [left, right]) => source(*left)? | source(*right)?,
            ("c.or", [left, right]) => source(*left)? | source(*right)?,
            ("xor", [left, right]) => source(*left)? ^ source(*right)?,
            ("c.xor", [left, right]) => source(*left)? ^ source(*right)?,
            ("xnor", [left, right]) => !(source(*left)? ^ source(*right)?),
            ("orn", [left, right]) => source(*left)? | !source(*right)?,
            ("andn", [left, right]) => source(*left)? & !source(*right)?,
            ("slt", [left, right]) => u64::from(signed(source(*left)?) < signed(source(*right)?)),
            ("sltu", [left, right]) => u64::from(source(*left)? < source(*right)?),
            ("min", [left, right]) => {
                let left = source(*left)?;
                let right = source(*right)?;
                if signed(left) <= signed(right) { left } else { right }
            }
            ("max", [left, right]) => {
                let left = source(*left)?;
                let right = source(*right)?;
                if signed(left) >= signed(right) { left } else { right }
            }
            ("minu", [left, right]) => source(*left)?.min(source(*right)?),
            ("maxu", [left, right]) => source(*left)?.max(source(*right)?),
            // Zicond conditionally zeros the first source based on whether
            // the second source compares equal or unequal to zero. Keep the
            // operand order from the decoded instruction: reversing these
            // sources would silently turn a deterministic constant transfer
            // into the wrong value for all non-zero data operands.
            ("czero.eqz", [value, condition]) => {
                if source(*condition)? == 0 {
                    0
                } else {
                    source(*value)?
                }
            }
            ("czero.nez", [value, condition]) => {
                if source(*condition)? != 0 {
                    0
                } else {
                    source(*value)?
                }
            }
            ("sll", [value, amount]) => {
                source(*value)?.wrapping_shl((source(*amount)? as u32) & shift_mask)
            }
            ("srl", [value, amount]) => {
                source(*value)? >> ((source(*amount)? as u32) & shift_mask)
            }
            ("sra", [value, amount]) => {
                let amount = (source(*amount)? as u32) & shift_mask;
                match xlen {
                    XLen::X32 => u64::from(((source(*value)? as u32 as i32) >> amount) as u32),
                    XLen::X64 => ((source(*value)? as i64) >> amount) as u64,
                }
            }
            ("rol", [value, amount]) => match xlen {
                XLen::X32 => u64::from(
                    (source(*value)? as u32)
                        .rotate_left((source(*amount)? as u32) & shift_mask),
                ),
                XLen::X64 => source(*value)?.rotate_left((source(*amount)? as u32) & shift_mask),
            },
            ("ror", [value, amount]) => match xlen {
                XLen::X32 => u64::from(
                    (source(*value)? as u32)
                        .rotate_right((source(*amount)? as u32) & shift_mask),
                ),
                XLen::X64 => source(*value)?.rotate_right((source(*amount)? as u32) & shift_mask),
            },
            ("rolw", [value, amount]) if xlen == XLen::X64 => {
                ((source(*value)? as u32)
                    .rotate_left((source(*amount)? as u32) & 0x1f)
                    as i32 as i64) as u64
            }
            ("rorw", [value, amount]) if xlen == XLen::X64 => {
                ((source(*value)? as u32)
                    .rotate_right((source(*amount)? as u32) & 0x1f)
                    as i32 as i64) as u64
            }
            ("bset", [value, bit]) => {
                source(*value)? | (1u64 << ((source(*bit)? as u32) & shift_mask))
            }
            ("bclr", [value, bit]) => {
                source(*value)? & !(1u64 << ((source(*bit)? as u32) & shift_mask))
            }
            ("binv", [value, bit]) => {
                source(*value)? ^ (1u64 << ((source(*bit)? as u32) & shift_mask))
            }
            ("bext", [value, bit]) => {
                (source(*value)? >> ((source(*bit)? as u32) & shift_mask)) & 1
            }
            ("sh1add", [left, right]) => {
                source(*left)?.wrapping_shl(1).wrapping_add(source(*right)?)
            }
            ("sh2add", [left, right]) => {
                source(*left)?.wrapping_shl(2).wrapping_add(source(*right)?)
            }
            ("sh3add", [left, right]) => {
                source(*left)?.wrapping_shl(3).wrapping_add(source(*right)?)
            }
            ("sh1add.uw", [left, right]) if xlen == XLen::X64 => {
                u64::from(source(*left)? as u32)
                    .wrapping_shl(1)
                    .wrapping_add(source(*right)?)
            }
            ("sh2add.uw", [left, right]) if xlen == XLen::X64 => {
                u64::from(source(*left)? as u32)
                    .wrapping_shl(2)
                    .wrapping_add(source(*right)?)
            }
            ("sh3add.uw", [left, right]) if xlen == XLen::X64 => {
                u64::from(source(*left)? as u32)
                    .wrapping_shl(3)
                    .wrapping_add(source(*right)?)
            }
            ("add.uw", [left, right]) if xlen == XLen::X64 => {
                u64::from(source(*left)? as u32).wrapping_add(source(*right)?)
            }
            ("pack", [left, right]) => {
                let half_width = width / 2;
                let half_mask = (1u64 << half_width) - 1;
                ((source(*right)? & half_mask) << half_width) | (source(*left)? & half_mask)
            }
            ("packh", [left, right]) => {
                ((source(*right)? as u8 as u64) << 8) | (source(*left)? as u8 as u64)
            }
            ("packw", [left, right]) if xlen == XLen::X64 => {
                let packed = ((source(*right)? as u16 as u32) << 16)
                    | (source(*left)? as u16 as u32);
                (packed as i32 as i64) as u64
            }
            ("xperm.n", [source_register, indices]) => {
                let value = source(*source_register)?;
                let selectors = source(*indices)?;
                let count = width / 4;
                let mut result = 0u64;
                for output in 0..count {
                    let index = (selectors >> (output * 4)) & 0xf;
                    if index < count as u64 {
                        result |= ((value >> (index * 4)) & 0xf) << (output * 4);
                    }
                }
                result
            }
            ("xperm4", [source_register, indices]) => {
                let value = source(*source_register)?;
                let selectors = source(*indices)?;
                let count = width / 4;
                let mut result = 0u64;
                for output in 0..count {
                    let index = (selectors >> (output * 4)) & 0xf;
                    if index < count as u64 {
                        result |= ((value >> (index * 4)) & 0xf) << (output * 4);
                    }
                }
                result
            }
            ("xperm.b", [source_register, indices]) => {
                let value = source(*source_register)?;
                let selectors = source(*indices)?;
                let count = width / 8;
                let mut result = 0u64;
                for output in 0..count {
                    let index = (selectors >> (output * 8)) & 0xff;
                    if index < count as u64 {
                        result |= ((value >> (index * 8)) & 0xff) << (output * 8);
                    }
                }
                result
            }
            ("xperm8", [source_register, indices]) => {
                let value = source(*source_register)?;
                let selectors = source(*indices)?;
                let count = width / 8;
                let mut result = 0u64;
                for output in 0..count {
                    let index = (selectors >> (output * 8)) & 0xff;
                    if index < count as u64 {
                        result |= ((value >> (index * 8)) & 0xff) << (output * 8);
                    }
                }
                result
            }
            ("zip", [source_register]) if xlen == XLen::X32 => {
                let input = source(*source_register)? as u32;
                let mut result = 0u32;
                for bit in 0..16 {
                    result |= ((input >> bit) & 1) << (2 * bit);
                    result |= ((input >> (bit + 16)) & 1) << (2 * bit + 1);
                }
                u64::from(result)
            }
            ("unzip", [source_register]) if xlen == XLen::X32 => {
                let input = source(*source_register)? as u32;
                let mut result = 0u32;
                for bit in 0..16 {
                    result |= ((input >> (2 * bit)) & 1) << bit;
                    result |= ((input >> (2 * bit + 1)) & 1) << (bit + 16);
                }
                u64::from(result)
            }
            ("addi" | "c.addi" | "c.addi16sp" | "c.addi4spn", [source_register]) => {
                source(*source_register)?.wrapping_add(immediate? as u64)
            }
            ("c.li", []) => immediate? as u64,
            ("c.li", [source_register]) if source(*source_register) == Some(0) => immediate? as u64,
            // The canonical c.lui renderer prints the encoded unsigned
            // 20-bit field in hexadecimal. Reconstruct the sign-extended
            // 32-bit LUI result after the common immediate parser below.
            ("c.lui", []) => {
                let upper = (immediate? as u64) & 0x000f_ffff;
                ((upper << 12) as u32 as i32 as i64) as u64
            }
            ("lui", []) => {
                let upper = (immediate? as u64) & 0x000f_ffff;
                ((upper << 12) as u32 as i32 as i64) as u64
            }
            ("c.addiw", [source_register]) if xlen == XLen::X64 => {
                let result = (source(*source_register)? as u32).wrapping_add(immediate? as u32);
                (result as i32 as i64) as u64
            }
            ("andi" | "c.andi", [source_register]) => source(*source_register)? & immediate? as u64,
            ("ori", [source_register]) => source(*source_register)? | immediate? as u64,
            ("xori", [source_register]) => source(*source_register)? ^ immediate? as u64,
            ("slti", [source_register]) => {
                let immediate = self.normalize_gpr_constant(immediate? as u64);
                u64::from(signed(source(*source_register)?) < signed(immediate))
            }
            ("sltiu", [source_register]) => {
                let immediate = self.normalize_gpr_constant(immediate? as u64);
                u64::from(source(*source_register)? < immediate)
            }
            ("slli" | "c.slli", [source_register]) => {
                source(*source_register)?.wrapping_shl(self.valid_shift_amount(immediate?)?)
            }
            ("srli" | "c.srli", [source_register]) => {
                source(*source_register)? >> self.valid_shift_amount(immediate?)?
            }
            ("srai" | "c.srai", [source_register]) => {
                let amount = self.valid_shift_amount(immediate?)?;
                match xlen {
                    XLen::X32 => u64::from(((source(*source_register)? as u32 as i32) >> amount) as u32),
                    XLen::X64 => ((source(*source_register)? as i64) >> amount) as u64,
                }
            }
            ("rori", [source_register]) => match xlen {
                XLen::X32 => u64::from(
                    (source(*source_register)? as u32)
                        .rotate_right(self.valid_shift_amount(immediate?)?),
                ),
                XLen::X64 => source(*source_register)?
                    .rotate_right(self.valid_shift_amount(immediate?)?),
            },
            ("roriw", [source_register]) if xlen == XLen::X64 => {
                let amount = u32::try_from(immediate?).ok()?;
                if amount >= 32 {
                    return None;
                }
                ((source(*source_register)? as u32).rotate_right(amount) as i32 as i64) as u64
            }
            ("bseti", [source_register]) => {
                source(*source_register)? | (1u64 << self.valid_shift_amount(immediate?)?)
            }
            ("bclri", [source_register]) => {
                source(*source_register)? & !(1u64 << self.valid_shift_amount(immediate?)?)
            }
            ("binvi", [source_register]) => {
                source(*source_register)? ^ (1u64 << self.valid_shift_amount(immediate?)?)
            }
            ("bexti", [source_register]) => {
                (source(*source_register)? >> self.valid_shift_amount(immediate?)?) & 1
            }
            ("clz", [source_register]) => {
                match xlen {
                    XLen::X32 => u64::from((source(*source_register)? as u32).leading_zeros()),
                    XLen::X64 => u64::from(source(*source_register)?.leading_zeros()),
                }
            }
            ("ctz", [source_register]) => {
                match xlen {
                    XLen::X32 => u64::from((source(*source_register)? as u32).trailing_zeros()),
                    XLen::X64 => u64::from(source(*source_register)?.trailing_zeros()),
                }
            }
            ("cpop", [source_register]) => {
                match xlen {
                    XLen::X32 => u64::from((source(*source_register)? as u32).count_ones()),
                    XLen::X64 => u64::from(source(*source_register)?.count_ones()),
                }
            }
            ("clzw", [source_register]) if xlen == XLen::X64 => {
                u64::from((source(*source_register)? as u32).leading_zeros())
            }
            ("ctzw", [source_register]) if xlen == XLen::X64 => {
                u64::from((source(*source_register)? as u32).trailing_zeros())
            }
            ("cpopw", [source_register]) if xlen == XLen::X64 => {
                u64::from((source(*source_register)? as u32).count_ones())
            }
            ("sext.b" | "c.sext.b", [source_register]) => {
                (source(*source_register)? as u8 as i8 as i64) as u64
            }
            ("sext.h" | "c.sext.h", [source_register]) => {
                (source(*source_register)? as u16 as i16 as i64) as u64
            }
            ("zext.b" | "c.zext.b", [source_register]) => {
                u64::from(source(*source_register)? as u8)
            }
            ("zext.h" | "c.zext.h", [source_register]) => {
                u64::from(source(*source_register)? as u16)
            }
            ("zext.w" | "c.zext.w", [source_register]) if xlen == XLen::X64 => {
                u64::from(source(*source_register)? as u32)
            }
            ("sext.w", [source_register]) if xlen == XLen::X64 => {
                (source(*source_register)? as u32 as i32 as i64) as u64
            }
            ("rev8", [source_register]) => match xlen {
                XLen::X32 => u64::from((source(*source_register)? as u32).swap_bytes()),
                XLen::X64 => source(*source_register)?.swap_bytes(),
            },
            ("brev8", [source_register]) => {
                let input = source(*source_register)?;
                let bytes = width / 8;
                let mut result = 0u64;
                for byte in 0..bytes {
                    let value = (input >> (byte * 8)) as u8;
                    result |= u64::from(value.reverse_bits()) << (byte * 8);
                }
                result
            }
            ("orc.b", [source_register]) => {
                let input = source(*source_register)?;
                let bytes = width / 8;
                let mut result = 0u64;
                for byte in 0..bytes {
                    if ((input >> (byte * 8)) & 0xff) != 0 {
                        result |= 0xffu64 << (byte * 8);
                    }
                }
                result
            }
            ("sha256sig0", [source_register]) => {
                let input = source(*source_register)? as u32;
                let result = input.rotate_right(7) ^ input.rotate_right(18) ^ (input >> 3);
                match xlen {
                    XLen::X32 => u64::from(result),
                    XLen::X64 => (result as i32 as i64) as u64,
                }
            }
            ("sha256sig1", [source_register]) => {
                let input = source(*source_register)? as u32;
                let result = input.rotate_right(17) ^ input.rotate_right(19) ^ (input >> 10);
                match xlen {
                    XLen::X32 => u64::from(result),
                    XLen::X64 => (result as i32 as i64) as u64,
                }
            }
            ("sha256sum0", [source_register]) => {
                let input = source(*source_register)? as u32;
                let result =
                    input.rotate_right(2) ^ input.rotate_right(13) ^ input.rotate_right(22);
                match xlen {
                    XLen::X32 => u64::from(result),
                    XLen::X64 => (result as i32 as i64) as u64,
                }
            }
            ("sha256sum1", [source_register]) => {
                let input = source(*source_register)? as u32;
                let result =
                    input.rotate_right(6) ^ input.rotate_right(11) ^ input.rotate_right(25);
                match xlen {
                    XLen::X32 => u64::from(result),
                    XLen::X64 => (result as i32 as i64) as u64,
                }
            }
            ("sha512sig0", [source_register]) if xlen == XLen::X64 => {
                let input = source(*source_register)?;
                input.rotate_right(1) ^ input.rotate_right(8) ^ (input >> 7)
            }
            ("sha512sig1", [source_register]) if xlen == XLen::X64 => {
                let input = source(*source_register)?;
                input.rotate_right(19) ^ input.rotate_right(61) ^ (input >> 6)
            }
            ("sha512sum0", [source_register]) if xlen == XLen::X64 => {
                let input = source(*source_register)?;
                input.rotate_right(28) ^ input.rotate_right(34) ^ input.rotate_right(39)
            }
            ("sha512sum1", [source_register]) if xlen == XLen::X64 => {
                let input = source(*source_register)?;
                input.rotate_right(14) ^ input.rotate_right(18) ^ input.rotate_right(41)
            }
            ("sm3p0", [source_register]) => {
                let input = source(*source_register)? as u32;
                let result = input ^ input.rotate_left(9) ^ input.rotate_left(17);
                (result as i32 as i64) as u64
            }
            ("sm3p1", [source_register]) => {
                let input = source(*source_register)? as u32;
                let result = input ^ input.rotate_left(15) ^ input.rotate_left(23);
                (result as i32 as i64) as u64
            }
            ("slli.uw", [source_register]) if xlen == XLen::X64 => {
                u64::from(source(*source_register)? as u32)
                    .wrapping_shl(self.valid_shift_amount(immediate?)?)
            }
            ("addiw", [source_register]) if xlen == XLen::X64 => {
                let word = (source(*source_register)? as u32)
                    .wrapping_add(immediate? as u32) as i32;
                word as i64 as u64
            }
            ("addw", [left, right]) if xlen == XLen::X64 => {
                (source(*left)? as u32).wrapping_add(source(*right)? as u32) as i32 as i64 as u64
            }
            ("subw", [left, right]) if xlen == XLen::X64 => {
                (source(*left)? as u32).wrapping_sub(source(*right)? as u32) as i32 as i64 as u64
            }
            ("sllw", [value, amount]) if xlen == XLen::X64 => {
                let amount = (source(*amount)? as u32) & 0x1f;
                ((source(*value)? as u32).wrapping_shl(amount) as i32) as i64 as u64
            }
            ("srlw", [value, amount]) if xlen == XLen::X64 => {
                let amount = (source(*amount)? as u32) & 0x1f;
                (((source(*value)? as u32) >> amount) as i32) as i64 as u64
            }
            ("sraw", [value, amount]) if xlen == XLen::X64 => {
                let amount = (source(*amount)? as u32) & 0x1f;
                (((source(*value)? as u32 as i32) >> amount) as i64) as u64
            }
            ("slliw", [source_register]) if xlen == XLen::X64 => {
                let amount = u32::try_from(immediate?).ok()?;
                if amount >= 32 { return None; }
                ((source(*source_register)? as u32).wrapping_shl(amount) as i32) as i64 as u64
            }
            ("srliw", [source_register]) if xlen == XLen::X64 => {
                let amount = u32::try_from(immediate?).ok()?;
                if amount >= 32 { return None; }
                (((source(*source_register)? as u32) >> amount) as i32) as i64 as u64
            }
            ("sraiw", [source_register]) if xlen == XLen::X64 => {
                let amount = u32::try_from(immediate?).ok()?;
                if amount >= 32 { return None; }
                (((source(*source_register)? as u32 as i32) >> amount) as i64) as u64
            }
            ("mv", [source_register]) => source(*source_register)?,
            ("not", [source_register]) => !source(*source_register)?,
            ("neg", [source_register]) => 0u64.wrapping_sub(source(*source_register)?),
            ("negw", [source_register]) if xlen == XLen::X64 => {
                0u32.wrapping_sub(source(*source_register)? as u32) as i32 as i64 as u64
            }
            ("seqz", [source_register]) => u64::from(source(*source_register)? == 0),
            ("snez", [source_register]) => u64::from(source(*source_register)? != 0),
            ("sltz", [source_register]) => u64::from(signed(source(*source_register)?) < 0),
            ("sgtz", [source_register]) => u64::from(signed(source(*source_register)?) > 0),
            ("mul", [left, right]) => source(*left)?.wrapping_mul(source(*right)?),
            ("c.mul", [left, right]) => source(*left)?.wrapping_mul(source(*right)?),
            ("c.mv", [source_register]) => source(*source_register)?,
            ("c.not", [source_register]) => !source(*source_register)?,
            ("mulh", [left, right]) => {
                let left = source(*left)?;
                let right = source(*right)?;
                match xlen {
                    XLen::X32 => {
                        (((left as u32 as i32 as i64) * (right as u32 as i32 as i64)) >> 32)
                            as u32 as u64
                    }
                    XLen::X64 => (((left as i64 as i128) * (right as i64 as i128)) >> 64) as u64,
                }
            }
            ("mulhsu", [left, right]) => {
                let left = source(*left)?;
                let right = source(*right)?;
                match xlen {
                    XLen::X32 => {
                        (((left as u32 as i32 as i64) * i64::from(right as u32)) >> 32) as u32
                            as u64
                    }
                    XLen::X64 => (((left as i64 as i128) * (right as u128 as i128)) >> 64) as u64,
                }
            }
            ("mulhu", [left, right]) => {
                let left = source(*left)?;
                let right = source(*right)?;
                match xlen {
                    XLen::X32 => {
                        (((u64::from(left as u32) * u64::from(right as u32)) >> 32) as u32) as u64
                    }
                    XLen::X64 => (((left as u128) * (right as u128)) >> 64) as u64,
                }
            }
            ("clmul", [left, right]) => {
                carryless_product(source(*left)?, source(*right)?) as u64
            }
            ("clmulh", [left, right]) => {
                (carryless_product(source(*left)?, source(*right)?) >> width) as u64
            }
            ("clmulr", [left, right]) => {
                (carryless_product(source(*left)?, source(*right)?) >> (width - 1)) as u64
            }
            ("divu", [left, right]) => {
                let dividend = source(*left)?;
                let divisor = source(*right)?;
                if divisor == 0 { mask } else { dividend / divisor }
            }
            ("remu", [left, right]) => {
                let dividend = source(*left)?;
                let divisor = source(*right)?;
                if divisor == 0 { dividend } else { dividend % divisor }
            }
            ("mulw", [left, right]) if xlen == XLen::X64 => {
                (source(*left)? as u32).wrapping_mul(source(*right)? as u32) as i32 as i64 as u64
            }
            ("divuw", [left, right]) if xlen == XLen::X64 => {
                let dividend = source(*left)? as u32;
                let divisor = source(*right)? as u32;
                let quotient = if divisor == 0 { u32::MAX } else { dividend / divisor };
                (quotient as i32 as i64) as u64
            }
            ("remuw", [left, right]) if xlen == XLen::X64 => {
                let dividend = source(*left)? as u32;
                let divisor = source(*right)? as u32;
                let remainder = if divisor == 0 { dividend } else { dividend % divisor };
                (remainder as i32 as i64) as u64
            }
            ("divw", [left, right]) if xlen == XLen::X64 => {
                let dividend = source(*left)? as u32 as i32;
                let divisor = source(*right)? as u32 as i32;
                let quotient = if divisor == 0 {
                    -1
                } else if dividend == i32::MIN && divisor == -1 {
                    i32::MIN
                } else {
                    dividend / divisor
                };
                (quotient as i64) as u64
            }
            ("remw", [left, right]) if xlen == XLen::X64 => {
                let dividend = source(*left)? as u32 as i32;
                let divisor = source(*right)? as u32 as i32;
                let remainder = if divisor == 0 {
                    dividend
                } else if dividend == i32::MIN && divisor == -1 {
                    0
                } else {
                    dividend % divisor
                };
                (remainder as i64) as u64
            }
            ("div", [left, right]) => {
                let left = signed(source(*left)?);
                let right = signed(source(*right)?);
                let quotient = if right == 0 {
                    -1
                } else if (width == 64 && left == i64::MIN && right == -1)
                    || (width == 32 && left == i32::MIN as i64 && right == -1)
                {
                    left
                } else {
                    left / right
                };
                self.normalize_gpr_constant(quotient as u64)
            }
            ("rem", [left, right]) => {
                let left = signed(source(*left)?);
                let right = signed(source(*right)?);
                let remainder = if right == 0 {
                    left
                } else if (width == 64 && left == i64::MIN && right == -1)
                    || (width == 32 && left == i32::MIN as i64 && right == -1)
                {
                    0
                } else {
                    left % right
                };
                self.normalize_gpr_constant(remainder as u64)
            }
            _ => return None,
        };
        Some(result & mask)
    }

    /// State used by input planning and randomized-slot precondition checks.
    pub fn knowledge(&self, register: u8) -> RegisterKnowledge {
        if register == 0 {
            RegisterKnowledge::DeterministicUnknown
        } else {
            self.4[register as usize]
        }
    }

    pub fn mark_deterministic_unknown(&mut self, register: u8) {
        if register > 0 && (register as usize) < self.4.len() {
            let index = register as usize;
            // This helper represents a real architectural definition whose
            // result is known to be deterministic across implementations,
            // while this local transfer model does not know its bits (for
            // example, a result produced by an installed code capsule). Do
            // not leave facts from the previous physical-register version
            // attached to the new definition.
            self.0[index] = Value::Unknown;
            self.1[index].clear();
            self.2[index] = None;
            self.3[index] = self.3[index].wrapping_add(1);
            self.4[index] = RegisterKnowledge::DeterministicUnknown;
            self.9[index] = None;
            self.10[index] = None;
            self.11[index] = Value::Unknown;
        }
    }

    pub(crate) fn exact_modeled_fp_csr_value(&self, target: &str) -> Option<u8> {
        let target = modeled_fp_csr_target(target)?;
        match self.12.read(target) {
            CsrValueFact::Constant(value) => u8::try_from(value).ok(),
            CsrValueFact::DeterministicUnknown | CsrValueFact::Unmodelled => None,
        }
    }

    pub(crate) fn exact_modeled_vector_csr_value(&self, target: &str) -> Option<u8> {
        let target = modeled_vector_csr_target(target)?;
        match self.13.read(target) {
            CsrValueFact::Constant(value) => u8::try_from(value).ok(),
            CsrValueFact::DeterministicUnknown | CsrValueFact::Unmodelled => None,
        }
    }

    pub(crate) fn floating_register_knowledge(&self, register: u8) -> RegisterKnowledge {
        self.14
            .knowledge
            .get(register as usize)
            .copied()
            .unwrap_or(RegisterKnowledge::Uninitialized)
    }

    pub(crate) fn floating_register_version(
        &self,
        register: u8,
    ) -> Option<FloatingRegisterVersion> {
        Some(FloatingRegisterVersion {
            register,
            version: *self.14.versions.get(register as usize)?,
        })
    }

    pub(crate) fn vector_register_knowledge(&self, register: u8) -> RegisterKnowledge {
        self.15
            .lane_zero_knowledge
            .get(register as usize)
            .copied()
            .unwrap_or(RegisterKnowledge::Uninitialized)
    }

    /// Knowledge of every bit in one physical vector register. This is kept
    /// distinct from the lane-zero projection used by scalar extraction.
    pub(crate) fn vector_full_register_knowledge(&self, register: u8) -> RegisterKnowledge {
        self.15
            .whole_register_knowledge
            .get(register as usize)
            .copied()
            .unwrap_or(RegisterKnowledge::Uninitialized)
    }

    pub(crate) fn vector_full_register_depends_on(&self, register: u8, site: usize) -> bool {
        self.15
            .whole_register_dependencies
            .get(register as usize)
            .is_some_and(|dependencies| dependencies.contains(&site))
    }

    /// Conservative knowledge for a physical register group. Each member
    /// must have a full-register fact; caller-side VTYPE/EMUL validation is
    /// still required before interpreting the selected registers as one ISA
    /// operand group.
    pub(crate) fn vector_register_group_knowledge(
        &self,
        first_register: u8,
        register_count: u8,
    ) -> RegisterKnowledge {
        if register_count == 0 {
            return RegisterKnowledge::Uninitialized;
        }
        let Some(end) = first_register.checked_add(register_count) else {
            return RegisterKnowledge::Uninitialized;
        };
        if end > 32 {
            return RegisterKnowledge::Uninitialized;
        }
        let group = &self.15.whole_register_knowledge
            [first_register as usize..end as usize];
        if group.contains(&RegisterKnowledge::Uninitialized) {
            RegisterKnowledge::Uninitialized
        } else if group
            .iter()
            .all(|knowledge| *knowledge == RegisterKnowledge::DeterministicUnknown)
        {
            RegisterKnowledge::DeterministicUnknown
        } else {
            RegisterKnowledge::ArchitecturallyNondeterministic
        }
    }

    pub(crate) fn vector_register_version(
        &self,
        register: u8,
    ) -> Option<VectorRegisterVersion> {
        Some(VectorRegisterVersion {
            register,
            version: *self.15.versions.get(register as usize)?,
        })
    }

    pub(crate) fn vector_start_is_exact_zero(&self) -> bool {
        matches!(
            self.13.vstart,
            CsrValueFact::Constant(0)
        )
    }

    /// Install explicit vector implementation bounds for a replay that has
    /// already passed its complete execution-profile gate. No VLEN/ELEN value
    /// is inferred by this transfer model.
    pub(crate) fn set_vector_implementation_profile(
        &mut self,
        vlen_bits: Option<u32>,
        elen_bits: Option<u16>,
    ) {
        let profile_is_valid = vlen_bits.is_some_and(|vlen| {
            vlen.is_power_of_two()
                && (128..=4096).contains(&vlen)
                && elen_bits.is_some_and(|elen| {
                    elen.is_power_of_two() && elen >= 32 && u32::from(elen) <= vlen
                })
        });
        self.13.vlen_bits = if profile_is_valid { vlen_bits } else { None };
        self.13.elen_bits = if profile_is_valid { elen_bits } else { None };
    }

    /// Whether the current configuration is proved to have the requested
    /// exact architectural VL/VTYPE values. Unknown or unsupported shapes do
    /// not satisfy this query.
    pub(crate) fn vector_configuration_is_exact(&self, vl: u64, vtype: u64) -> bool {
        matches!(self.13.vl, CsrValueFact::Constant(value) if value == vl)
            && matches!(self.13.vtype, CsrValueFact::Constant(value) if value == vtype)
    }

    fn advance_csr_instruction(&mut self, instruction: &RiscvInstruction, site: usize) {
        let decoded = decode_csr_instruction(instruction, self);
        let mut read_value = CsrValueFact::Unmodelled;
        let mut next_fp_state = self.12;
        let mut next_vector_state = self.13;
        let mut performs_read = false;
        let mut invalidates_extension_registers = false;
        if !decoded.is_some_and(|decoded| {
            decoded.target.is_some()
                || decoded.vector_target.is_some()
                || decoded.status_target.is_some()
        }) {
            // An unsupported CSR may alias or alter either modeled status
            // group, including the FS/VS fields that gate architectural FP
            // and Vector state. Preserve no derived state facts across it.
            next_fp_state = FpCsrAliasState::default();
            next_vector_state = VectorCsrAliasState::default();
            next_vector_state.vlen_bits = self.13.vlen_bits;
            next_vector_state.elen_bits = self.13.elen_bits;
            invalidates_extension_registers = true;
        }
        let mut write_to_read_only_target = false;
        if let Some(decoded) = decoded {
            write_to_read_only_target = decoded.write_to_read_only_target;
            if let Some(target) = decoded.target {
                performs_read = decoded.reads;
                if performs_read {
                    read_value = self.12.read(target);
                }
                if decoded.writes {
                    let width_mask = match target {
                        ModeledFpCsrTarget::Fflags => 0x1f,
                        ModeledFpCsrTarget::Frm => 0x7,
                        ModeledFpCsrTarget::Fcsr => 0xff,
                    };
                    let updated = self
                        .12
                        .read(target)
                        .map_bits(decoded.source, decoded.operation, width_mask);
                    next_fp_state.write(target, updated);
                }
            } else if let Some(target) = decoded.vector_target {
                performs_read = decoded.reads;
                if performs_read {
                    read_value = self.13.read(target);
                }
                if decoded.writes && !VectorCsrAliasState::is_read_only(target) {
                    let width_mask = match target {
                        ModeledVectorCsrTarget::Vstart => u64::MAX,
                        ModeledVectorCsrTarget::Vxrm => 0b11,
                        ModeledVectorCsrTarget::Vxsat => 1,
                        ModeledVectorCsrTarget::Vcsr => 0b111,
                        ModeledVectorCsrTarget::Vl
                        | ModeledVectorCsrTarget::Vtype
                        | ModeledVectorCsrTarget::Vlenb => unreachable!(
                            "read-only vector CSR writes are handled as unsupported accesses"
                        ),
                    };
                    let updated = self
                        .13
                        .read(target)
                        .map_bits(decoded.source, decoded.operation, width_mask);
                    next_vector_state.write(target, updated);
                }
            } else if decoded.status_target.is_some() {
                // mstatus/sstatus and vsstatus expose FS/VS state for their
                // respective active privilege contexts. A complete read
                // still includes unmodelled privilege state, so its GPR
                // destination remains unknown. A read-only CSRRS/CSRRC (zero
                // source) has no state effect and preserves FP/V facts. Any
                // actual write may change FS or VS, so discard dependent
                // facts rather than assuming field values or WARL behavior.
                performs_read = decoded.reads;
                if decoded.writes {
                    next_fp_state = FpCsrAliasState::default();
                    next_vector_state = VectorCsrAliasState::default();
                    next_vector_state.vlen_bits = self.13.vlen_bits;
                    next_vector_state.elen_bits = self.13.elen_bits;
                    invalidates_extension_registers = true;
                }
            }
        }
        if write_to_read_only_target {
            // A write-intent CSRRS/CSRRC form against VL/VTYPE/VLENB is not a
            // legal normal completion. The fragment's exception/skip path is
            // not represented by this linear transfer, so invalidate the
            // affected vector configuration and prevent the destination from
            // becoming a trusted input to later slots.
            next_vector_state.vl = CsrValueFact::Unmodelled;
            next_vector_state.vtype = CsrValueFact::Unmodelled;
            next_vector_state.lane_zero_active = false;
            next_vector_state.lane_zero_shape_supported = false;
        }

        let destinations = instruction
            .register_operands()
            .into_iter()
            .filter(|operand| {
                operand.usage == RuntimeOperandUsage::Destination
                    && operand.register.bank == RegisterBank::Integer
            })
            .map(|operand| operand.register.physical_number)
            .filter(|register| *register != 0 && (*register as usize) < self.0.len())
            .collect::<BTreeSet<_>>();
        for register in destinations {
            let (value, knowledge) = if write_to_read_only_target {
                (Value::Unknown, RegisterKnowledge::ArchitecturallyNondeterministic)
            } else if performs_read {
                match read_value {
                    CsrValueFact::Constant(value) => (
                        Value::Constant(u64::from(value)),
                        RegisterKnowledge::DeterministicUnknown,
                    ),
                    CsrValueFact::DeterministicUnknown => (
                        Value::Unknown,
                        RegisterKnowledge::DeterministicUnknown,
                    ),
                    CsrValueFact::Unmodelled => (
                        Value::Unknown,
                        RegisterKnowledge::ArchitecturallyNondeterministic,
                    ),
                }
            } else {
                (
                    Value::Unknown,
                    RegisterKnowledge::ArchitecturallyNondeterministic,
                )
            };
            let index = register as usize;
            self.0[index] = value;
            self.1[index].clear();
            if performs_read && site != usize::MAX {
                self.1[index].insert(site);
            }
            self.2[index] = None;
            self.3[index] = self.3[index].wrapping_add(1);
            self.4[index] = knowledge;
            self.9[index] = match value {
                Value::Constant(value) => Some(ScalarRange::exact(value)),
                _ => None,
            };
            self.10[index] = None;
            self.11[index] = value;
        }
        self.12 = next_fp_state;
        self.13 = next_vector_state;
        if invalidates_extension_registers {
            self.14.invalidate_all();
            self.15.invalidate_all();
        }
    }

    /// Return the exact current value version for a physical register.
    pub fn version(&self, register: u8) -> RegisterVersion {
        RegisterVersion {
            register,
            version: self.3[register as usize],
        }
    }

    /// Return a numeric range fact only when the current architectural value
    /// is deterministic. Exact constants retain their concrete value and use
    /// any matching conservative range established by their instruction
    /// stream (such as an ANDI mask).
    pub fn scalar_range(&self, register: u8) -> Option<ScalarRange> {
        if register == 0 {
            return Some(ScalarRange::exact(0));
        }
        if register >= 32 {
            return None;
        }
        if self.knowledge(register) != RegisterKnowledge::DeterministicUnknown {
            return None;
        }
        let index = register as usize;
        let value = self.0[index];
        if self.11[index] != value {
            return None;
        }
        match (value, self.9[index]) {
            // Keep the exact concrete representative for instruction effects,
            // while allowing a separately proven range (for example the
            // mask bound established by ANDI) to drive conservative address
            // permissions. The range transfer is rebuilt from the typed
            // instruction stream by the independent validator.
            (Value::Constant(value), Some(range))
                if range.minimum <= value && value <= range.maximum =>
            {
                Some(range)
            }
            (Value::Constant(value), _) => Some(ScalarRange::exact(value)),
            (Value::Unknown, range) => range,
            _ => None,
        }
    }

    /// Retain a conservative range for a deterministic register while
    /// preserving its exact value for concrete effect reconstruction. This is
    /// useful when a later instruction consumes a masked selector: the range
    /// proves the complete permitted address envelope, while the exact value
    /// continues to identify this generated instance's relocated register
    /// write. The bound must be established by the emitted instruction (for
    /// example, an ANDI mask), and the current value must already fit it.
    pub(crate) fn widen_deterministic_scalar_range(
        &mut self,
        register: u8,
        maximum: u64,
    ) -> bool {
        let index = usize::from(register);
        if register == 0
            || index >= self.0.len()
            || self.knowledge(register) != RegisterKnowledge::DeterministicUnknown
            || maximum > self.gpr_width_mask()
        {
            return false;
        }
        let Some(current) = self.scalar_range(register) else {
            return false;
        };
        if current.maximum > maximum {
            return false;
        }

        self.9[index] = Some(ScalarRange {
            minimum: 0,
            maximum,
            step_bytes: if maximum == 0 { 0 } else { 1 },
        });
        true
    }

    /// Return a symbol-relative address domain, including an exact address
    /// installed directly in the legacy value state.
    pub fn address_domain(&self, register: u8) -> Option<AddressDomain> {
        if register == 0
            || register >= 32
            || self.knowledge(register) != RegisterKnowledge::DeterministicUnknown
        {
            return None;
        }
        let index = register as usize;
        let value = self.0[index];
        if self.11[index] != value {
            return None;
        }
        match (value, self.10[index]) {
            // As for scalar ranges, preserve both the exact representative
            // and the independently reconstructible conservative envelope.
            (Value::Address(offset), Some(domain))
                if domain.minimum_offset <= offset
                    && offset <= domain.maximum_offset
                    && (domain.step_bytes == 0
                        || (offset - domain.minimum_offset) % domain.step_bytes == 0) =>
            {
                Some(domain)
            }
            (Value::Address(offset), _) => Some(AddressDomain::exact(offset)),
            (Value::Unknown, domain) => domain,
            _ => None,
        }
    }

    /// Account for a write whose value cannot be propagated from the source
    /// instruction stream, such as a dynamically executed code slot.
    pub fn invalidate_after_write(&mut self, register: u8) {
        let index = register as usize;
        if index == 0 || index >= self.0.len() {
            return;
        }
        self.0[index] = Value::Unknown;
        self.1[index].clear();
        self.2[index] = None;
        self.3[index] = self.3[index].wrapping_add(1);
        self.4[index] = RegisterKnowledge::ArchitecturallyNondeterministic;
        self.9[index] = None;
        self.10[index] = None;
        self.11[index] = Value::Unknown;
    }

    pub fn depends_on(&self, register: u8, site: usize) -> bool {
        self.1[register as usize].contains(&site)
    }

    pub fn loaded_at(&self, register: u8) -> Option<usize> {
        self.2[register as usize]
    }

    /// Byte-level reads-from facts for the most recently advanced memory
    /// instruction. Unknown input bytes remain present with no local store
    /// site, so callers cannot mistake a partial match for a complete source.
    pub fn last_memory_read_sources(&self) -> &[MemoryByteVersion] {
        &self.7
    }

    /// Clear the previous read-source snapshot when a load is known to trap
    /// before producing an architectural value.
    pub fn clear_last_memory_read_sources(&mut self) {
        self.7.clear();
    }

    /// Return a byte's current statically modeled write source. Absence means
    /// the source is external to this local transfer history or uninitialized.
    pub fn memory_byte_source(&self, offset: u64) -> Option<MemoryByteVersion> {
        self.5.get(&offset).copied()
    }

    /// Whether every byte in a static AMO footprint has a prior, definite
    /// deterministic definition. Permission and owner-private status are
    /// separate caller obligations; this predicate establishes only the
    /// initialized-value part of that proof.
    pub(crate) fn memory_footprint_is_initialized_deterministic(
        &self,
        offset: u64,
        width: u8,
        before_site: usize,
    ) -> bool {
        width != 0
            && offset.checked_add(u64::from(width)).is_some()
            && (0..width).all(|byte| {
                let address = offset + u64::from(byte);
                self.5.get(&address).is_some_and(|source| {
                    source.byte_offset == address
                        && source
                            .store_site
                            .is_some_and(|store_site| store_site < before_site)
                        && source.certain
                        && source.data_deterministic
                })
            })
    }

    pub fn memory_address(&self, instruction: &RiscvInstruction) -> Option<u64> {
        let operands = instruction.memory_operands();
        if operands.len() != 1 {
            return None;
        }
        let memory = operands.first()?;
        if memory.index_register.is_some() || memory.fixed_base.is_some() {
            return None;
        }
        let register = memory.base_register.as_ref()?.register.physical_number as usize;
        let Value::Address(base) = self.0[register] else {
            return None;
        };
        memory.effective_address_from_base_value(base)
    }

    pub fn advance(&mut self, instruction: &RiscvInstruction) {
        self.advance_at(instruction, usize::MAX);
    }

    pub fn advance_at(&mut self, instruction: &RiscvInstruction, site: usize) {
        self.advance_at_with_stable_load(instruction, site, false);
    }

    /// Advance state while consuming an independently established stable-load
    /// certificate. This transfer never derives the certificate from a
    /// reference execution or from the concrete memory representative.
    pub fn advance_at_with_stable_load(
        &mut self,
        instruction: &RiscvInstruction,
        site: usize,
        stable_scalar_load: bool,
    ) {
        self.advance_at_with_certified_poll_control(instruction, site, stable_scalar_load, false);
    }

    /// Advance an instruction that belongs to a poll load/branch pair already
    /// validated against the fragment's exact poll record. The successful
    /// poll token is fixed by that adapter, so the poll's retry backedge does
    /// not make following straight-line BODY stores conditional. This does
    /// not forgive data writes: the poll adapter separately restricts its
    /// access to the declared control word, and every non-poll branch keeps
    /// the conservative control-flow taint below.
    pub(crate) fn advance_at_with_verified_poll(
        &mut self,
        instruction: &RiscvInstruction,
        site: usize,
    ) {
        self.advance_at_with_certified_poll_control(instruction, site, false, true);
    }

    fn advance_at_with_certified_poll_control(
        &mut self,
        instruction: &RiscvInstruction,
        site: usize,
        stable_scalar_load: bool,
        verified_poll: bool,
    ) {
        self.7.clear();
        let csr_effect = instruction.instruction_metadata().is_some_and(|metadata| {
            metadata.reads_csr() || metadata.writes_csr()
        });
        let csr_spelling = instruction
            .to_string()
            .split_whitespace()
            .next()
            .is_some_and(|mnemonic| mnemonic.starts_with("csr"));
        if csr_effect || csr_spelling {
            self.advance_csr_instruction(instruction, site);
            return;
        }
        let vector_register_instruction = instruction
            .instruction_metadata()
            .is_some_and(|metadata| metadata.touches_vector_registers())
            && instruction
                .register_operands()
                .iter()
                .any(|operand| operand.register.bank == RegisterBank::Vector);
        let vector_start_was_zero = self.vector_start_is_exact_zero();
        self.advance_vector_configuration(instruction);
        if let Some(metadata) = instruction.instruction_metadata() {
            if metadata.touches_vector_registers() {
                // Vector FP arithmetic may update accrued flags. The exact
                // scalar/vector bit-transfer forms below are flag-preserving;
                // they can therefore carry an existing `fflags` producer to
                // a later CSR readback without interpreting FP values.
                let instruction_text = instruction.to_string();
                let mnemonic = instruction_text
                    .split_whitespace()
                    .next()
                    .unwrap_or_default();
                if (metadata.touches_floating_point() || mnemonic.starts_with("vf"))
                    && !vector_fp_operation_preserves_fflags(mnemonic)
                {
                    self.12.fflags = CsrValueFact::Unmodelled;
                }
            } else if metadata.touches_floating_point() {
                let rendered = instruction.to_string();
                let mnemonic = rendered.split_whitespace().next().unwrap_or_default();
                match scalar_fp_flag_effect(mnemonic) {
                    Some(false) => {}
                    Some(true) => {
                        let inputs = self.floating_inputs_knowledge(instruction);
                        self.12.fflags = if self.12.fflags.deterministic()
                            && inputs == RegisterKnowledge::DeterministicUnknown
                        {
                            // The exact accrued bits are not computed here.
                            // Equal deterministic inputs, a deterministic
                            // initial flag state, and a controlled dynamic
                            // rounding mode are sufficient to preserve the
                            // cross-implementation relation.
                            CsrValueFact::DeterministicUnknown
                        } else {
                            CsrValueFact::Unmodelled
                        };
                    }
                    None => self.12.fflags = CsrValueFact::Unmodelled,
                }
            }
        }
        if vector_register_instruction {
            // Saturating fixed-point operations can set VXSAT. Other vector
            // instructions leave this sticky CSR unchanged, so preserving a
            // known alias fact across them is part of the CSR state transfer
            // contract. Unknown vector mnemonics do not match this explicit
            // architectural writer set and remain subject to their separate
            // effect admission checks.
            let rendered = instruction.to_string();
            let mnemonic = rendered.split_whitespace().next().unwrap_or_default();
            match vector_vxsat_effect(instruction, mnemonic) {
                Some(true) => {
                    // VXSAT is sticky: a saturating operation can set it, but
                    // cannot clear an already-set bit. Preserve that one exact
                    // fact while refusing to guess whether this operation
                    // saturates when the prior bit is zero or unknown.
                    if !matches!(self.13.vxsat, CsrValueFact::Constant(1)) {
                        self.13.vxsat = CsrValueFact::Unmodelled;
                    }
                }
                Some(false) => {}
                None => self.13.vxsat = CsrValueFact::Unmodelled,
            }
            // The Vector ISA specifies that a successfully completed vector
            // instruction clears VSTART. Expected-trap instructions do not
            // reach this transfer at emission time; the V15 verifier also
            // restricts this transition to its required, observed capsule
            // instructions before using it as a restore proof.
        }
        // This transfer function walks the emitted instruction list once; it
        // does not execute CFG edges or merge loop backedges. From the first
        // control-flow instruction onward, a later syntactic store may be
        // skipped, repeated, or bypassed by a jump. Keep its bytes as useful
        // candidate provenance, but never certify a unique reads-from source
        // within this linear model. Pseudo branches need explicit handling:
        // they have no catalog metadata to report control flow.
        if instruction_has_control_flow(instruction) && !verified_poll {
            self.8 = true;
            for source in self.5.values_mut() {
                source.certain = false;
            }
            // The linear transfer does not follow CFG edges or merge
            // floating-register values at joins. Invalidate facts here so a
            // later slot cannot treat one textual path as the unique path.
            self.14.invalidate_all();
            self.15.invalidate_all();
            self.13.lane_zero_active = false;
            self.13.lane_zero_shape_supported = false;
            self.13.vl = CsrValueFact::Unmodelled;
            self.13.vtype = CsrValueFact::Unmodelled;
        }
        // A `call`/`tail` pseudo is not represented as an architectural
        // register destination, although its expansion changes control state
        // and may execute an arbitrary callee before the next emitted
        // instruction. Do not let the caller's pre-call GPR or memory facts
        // flow through that opaque region: this source-level transfer cannot
        // reconstruct the assembler expansion or the callee's effects.
        if matches!(
            instruction,
            RiscvInstruction::Pseudo(
                PseudoInstruction::Call { .. } | PseudoInstruction::Tail { .. }
            )
        ) {
            for register in 1..32 {
                self.invalidate_after_write(register);
            }
            self.5.clear();
            return;
        }
        let memory_plan = self.memory_access_plan(instruction);
        // An unsupported or dynamically addressed memory instruction may
        // alias any byte already tracked by this small model. Drop those
        // local candidates rather than carrying a stale source across it.
        if memory_plan.is_none() && !instruction.memory_operands().is_empty() {
            self.5.clear();
        }
        let memory_sources = memory_plan
            .filter(|plan| plan.reads)
            .map(|plan| self.read_memory_sources(plan.address, plan.width))
            .unwrap_or_default();
        self.7 = memory_sources.clone();
        self.advance_floating_registers(
            instruction,
            memory_plan,
            &memory_sources,
            site,
            vector_start_was_zero,
            stable_scalar_load,
        );
        self.advance_vector_registers(
            instruction,
            memory_plan,
            &memory_sources,
            site,
            vector_start_was_zero,
        );
        let stored_register = memory_plan.and_then(|plan| plan.data_register);
        let stored_register_version =
            stored_register.map(|register| self.version(register).version);
        let stored_data_deterministic = stored_register.is_some_and(|register| {
            self.knowledge(register) == RegisterKnowledge::DeterministicUnknown
        });

        let operands = instruction.register_operands();
        let mut destinations = BTreeMap::<u8, &RuntimeRegisterOperand>::new();
        for operand in &operands {
            if operand.usage == RuntimeOperandUsage::Destination
                && operand.register.bank == riscv_instruction_types::RegisterBank::Integer
            {
                destinations
                    .entry(operand.register.physical_number)
                    .or_insert(operand);
            }
        }
        if destinations.is_empty() {
            self.apply_memory_write(
                memory_plan,
                site,
                stored_register,
                stored_register_version,
                stored_data_deterministic,
            );
            if vector_register_instruction {
                self.13.vstart = CsrValueFact::Constant(0);
            }
            return;
        }
        let mut sources: Vec<_> = operands
            .iter()
            .filter(|operand| {
                operand.register.bank == riscv_instruction_types::RegisterBank::Integer
                    && matches!(
                        operand.usage,
                        RuntimeOperandUsage::Source | RuntimeOperandUsage::MemoryBase
                    )
            })
            .map(|operand| operand.register.physical_number as usize)
            .collect();
        // Some forms encode a read-modify-write result with one destination
        // operand rather than a second explicit source (for example c.addi).
        // Preserve that pre-instruction value in the state transfer instead
        // of treating the result as a source-free constructor.
        for destination in destinations.values() {
            let register = destination.register.physical_number as usize;
            if instruction
                .sequence_result_spec(destination.name)
                .reads_destination
                && !sources.contains(&register)
            {
                sources.push(register);
            }
        }
        let metadata = instruction.instruction_metadata();
        let base_deterministic_gpr_operation = match instruction {
            RiscvInstruction::Pseudo(
                PseudoInstruction::LoadImmediate { .. }
                | PseudoInstruction::LoadLabelAddress { .. }
                | PseudoInstruction::LoadAddress { .. },
            ) => true,
            RiscvInstruction::Pseudo(PseudoInstruction::Move { .. }) => true,
            _ => metadata.is_some_and(|metadata| {
                !metadata.has_control_flow()
                    && !metadata.reads_csr()
                    && !metadata.writes_csr()
                    && !metadata.touches_floating_point()
                    && !metadata.touches_vector_registers()
                    && metadata.concurrency_semantics().is_none()
                    && instruction.memory_operands().is_empty()
            }),
        };
        let source_knowledge = sources
            .iter()
            .map(|source| self.knowledge(*source as u8))
            .collect::<Vec<_>>();
        let text = instruction.to_string();
        let mnemonic = text.split_whitespace().next().unwrap_or("");
        let has_floating_source = operands.iter().any(|operand| {
            operand.usage == RuntimeOperandUsage::Source
                && operand.register.bank == RegisterBank::FloatingPoint
        });
        let floating_to_gpr = has_floating_source
            && !destinations.is_empty()
            && metadata.is_some_and(|metadata| metadata.touches_floating_point());
        let floating_input_knowledge = floating_to_gpr.then(|| {
            if is_deterministic_fp_gpr_result(mnemonic) {
                self.floating_inputs_knowledge(instruction)
            } else {
                RegisterKnowledge::ArchitecturallyNondeterministic
            }
        });
        let has_vector_source = operands.iter().any(|operand| {
            operand.usage == RuntimeOperandUsage::Source
                && operand.register.bank == RegisterBank::Vector
        });
        let vector_to_gpr = has_vector_source
            && !destinations.is_empty()
            && mnemonic == "vmv.x.s";
        let vector_input_knowledge = vector_to_gpr
            .then(|| self.vector_inputs_knowledge(instruction, vector_start_was_zero));
        let deterministic_gpr_operation = base_deterministic_gpr_operation
            || floating_input_knowledge == Some(RegisterKnowledge::DeterministicUnknown)
            || vector_input_knowledge == Some(RegisterKnowledge::DeterministicUnknown);
        let mut effective_source_knowledge = source_knowledge.clone();
        if let Some(knowledge) = floating_input_knowledge {
            effective_source_knowledge.push(knowledge);
        }
        if let Some(knowledge) = vector_input_knowledge {
            effective_source_knowledge.push(knowledge);
        }
        let independent_constant_fold = matches!(
            (mnemonic, sources.as_slice()),
            ("xor" | "sub" | "subw" | "slt" | "sltu" | "andn", [left, right])
                if left == right
        );
        // An uninitialized input keeps a result uninitialized even when a
        // different input or the operation itself is architecturally
        // nondeterministic. Several slot builders use `knowledge !=
        // Uninitialized` as their initialized-value gate, so letting
        // nondeterminism dominate here would incorrectly admit a value whose
        // dataflow still depends on an uninitialized register.
        let destination_knowledge = if effective_source_knowledge
            .contains(&RegisterKnowledge::Uninitialized)
        {
            RegisterKnowledge::Uninitialized
        } else if matches!(mnemonic, "vsetivli" | "vsetvli")
            && matches!(self.13.vl, CsrValueFact::Constant(_))
        {
            // VSETVLI/VSETIVLI return the selected VL in rd. The vector
            // configuration transfer above has already derived that value
            // for the bounded, supported VTYPE/AVL cases. Keep this result
            // available to ordinary GPR consumers instead of treating the
            // Vector-state metadata as an opaque GPR effect.
            RegisterKnowledge::DeterministicUnknown
        } else if mnemonic == "vsetvl" {
            // The register-AVL form consumes a runtime VTYPE value. Its
            // resulting VTYPE/VL (and the selected VL returned in rd) depend
            // on profile-specific legality and AVL rules that this transfer
            // does not model. Do not promote known inputs into a deterministic
            // result merely because the instruction has ordinary GPR operands.
            RegisterKnowledge::ArchitecturallyNondeterministic
        } else if independent_constant_fold {
            // These equal-source operations produce a known constant even if
            // their initialized input was schedule-derived or otherwise
            // architecturally nondeterministic. Keep the syntactic source
            // provenance below so a dependency-carrying constant fold still
            // retains its load-to-store edge.
            RegisterKnowledge::DeterministicUnknown
        } else if stable_scalar_load
            && source_knowledge
                .iter()
                .all(|knowledge| *knowledge == RegisterKnowledge::DeterministicUnknown)
        {
            RegisterKnowledge::DeterministicUnknown
        } else if !deterministic_gpr_operation
            || (mnemonic_starts_with_atomic(instruction) && !sources.is_empty())
        {
            RegisterKnowledge::ArchitecturallyNondeterministic
        } else if effective_source_knowledge
            .contains(&RegisterKnowledge::ArchitecturallyNondeterministic)
        {
            RegisterKnowledge::ArchitecturallyNondeterministic
        } else {
            // A source-free deterministic constant constructor (for example
            // LUI) is also defined, even though the concrete transfer below
            // may not currently retain its bits.
            RegisterKnowledge::DeterministicUnknown
        };
        let immediate = text.rsplit(',').next().and_then(|value| {
            let value = value.trim();
            value
                .strip_prefix("0x")
                .and_then(|digits| i64::from_str_radix(digits, 16).ok())
                .or_else(|| value.parse::<i64>().ok())
        });
        let exact_integer_result =
            self.integer_constant_result(mnemonic, &sources, immediate);
        let mut dependencies = BTreeSet::new();
        for source in &sources {
            dependencies.extend(self.1[*source].iter().copied());
        }
        if vector_to_gpr {
            dependencies.extend(self.vector_input_dependencies(instruction));
        }
        if floating_to_gpr {
            for operand in operands.iter().filter(|operand| {
                operand.usage == RuntimeOperandUsage::Source
                    && operand.register.bank == RegisterBank::FloatingPoint
            }) {
                dependencies.extend(
                    self.14.dependencies[operand.register.physical_number as usize]
                        .iter()
                        .copied(),
                );
            }
        }
        // LR is a load for provenance/dependency purposes, including its
        // aq/rl ordering spellings (for example `lr.d.aqrl`).  The rendered
        // mnemonic includes those suffixes, so exact matching here silently
        // omitted the LR event from the dependency chain.
        let lr_mnemonic = matches!(mnemonic, "lr.w" | "lr.d")
            || ["lr.w.", "lr.d."]
                .iter()
                .any(|prefix| mnemonic.starts_with(prefix));
        // Ordered scalar loads retain their plain mnemonic as the prefix
        // (for example `ld.aqrl`). Count them as reads so their value carries
        // the memory event's dependency edge just like an unordered load.
        let scalar_mnemonic = mnemonic.split('.').next().unwrap_or(mnemonic);
        let load = matches!(
            scalar_mnemonic,
            "lb" | "lbu" | "lh" | "lhu" | "lw" | "lwu" | "ld"
        ) || lr_mnemonic
            || mnemonic.starts_with("amo");
        if load && site != usize::MAX {
            dependencies.insert(site);
        }
        let value = match instruction {
            // Keep the selected-VL result opaque alongside the conservative
            // knowledge above. In particular, do not retain a constant,
            // address, or range inferred from rs1/rs2.
            _ if matches!(mnemonic, "vsetivli" | "vsetvli") => match self.13.vl {
                CsrValueFact::Constant(value) => {
                    Value::Constant(self.normalize_gpr_constant(value))
                }
                CsrValueFact::DeterministicUnknown | CsrValueFact::Unmodelled => Value::Unknown,
            },
            _ if mnemonic == "vsetvl" => Value::Unknown,
            RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate { immediate, .. }) => {
                Value::Constant(self.normalize_gpr_constant(immediate.as_i64() as u64))
            }
            RiscvInstruction::Pseudo(PseudoInstruction::LoadLabelAddress { label, .. })
                if label == super::DATA_SYMBOL =>
            {
                Value::Address(0)
            }
            RiscvInstruction::Pseudo(PseudoInstruction::Move { .. }) if !sources.is_empty() => {
                self.0[sources[0]]
            }
            _ if exact_integer_result.is_some() => {
                Value::Constant(exact_integer_result.unwrap_or_default())
            }
            _ => match (mnemonic, sources.as_slice()) {
                ("xor" | "sub" | "subw" | "slt" | "sltu" | "andn", [a, b])
                    if a == b =>
                {
                    Value::Constant(0)
                }
                (
                    "addi" | "c.addi" | "c.addi16sp" | "c.addi4spn",
                    [source],
                ) => match (self.0[*source], immediate) {
                    (Value::Address(base), Some(delta)) => if delta >= 0 {
                        base.checked_add(delta as u64)
                    } else {
                        base.checked_sub(delta.unsigned_abs())
                    }
                    .map(Value::Address)
                    .unwrap_or(Value::Unknown),
                    (Value::Constant(base), Some(input)) => {
                        Value::Constant(base.wrapping_add(input as u64))
                    }
                    _ => Value::Unknown,
                },
                ("andi", [source]) if immediate == Some(0) => Value::Constant(0),
                ("sltiu", [_source]) if immediate == Some(0) => Value::Constant(0),
                ("ori" | "xori" | "andi", [source]) => match (self.0[*source], immediate) {
                    (Value::Constant(base), Some(input)) => Value::Constant(match mnemonic {
                        "ori" => base | input as u64,
                        "xori" => base ^ input as u64,
                        _ => base & input as u64,
                    }),
                    _ => Value::Unknown,
                },
                ("slli", [source]) => match (self.0[*source], immediate) {
                    (Value::Constant(value), Some(amount)) if (0..64).contains(&amount) => {
                        Value::Constant(value.wrapping_shl(amount as u32))
                    }
                    _ => Value::Unknown,
                },
                ("add" | "c.add", [a, b]) => match (self.0[*a], self.0[*b]) {
                    (Value::Address(base), Value::Constant(0))
                    | (Value::Constant(0), Value::Address(base)) => Value::Address(base),
                    (Value::Address(base), Value::Constant(delta))
                    | (Value::Constant(delta), Value::Address(base)) => base
                        .checked_add(delta)
                        .map(Value::Address)
                        .unwrap_or(Value::Unknown),
                    (Value::Constant(a), Value::Constant(b)) => Value::Constant(a.wrapping_add(b)),
                    _ => Value::Unknown,
                },
                ("c.mv", [source]) => self.0[*source],
                (_, _)
                    if matches!(
                        scalar_mnemonic,
                        "lb" | "lbu" | "lh" | "lhu" | "lw" | "lwu" | "ld"
                    ) =>
                {
                    let width = match scalar_mnemonic {
                        "lb" | "lbu" => 1,
                        "lh" | "lhu" => 2,
                        "lw" | "lwu" => 4,
                        _ => 8,
                    };
                    self.memory_address(instruction)
                        .map(|offset| Value::Loaded { offset, width })
                        .unwrap_or(Value::Unknown)
                }
                _ => Value::Unknown,
            },
        };
        // Keep bounded numeric/address facts alongside exact symbolic values.
        // The legacy `Value` remains deliberately small because validators
        // often need exact constants or exact reads-from identities; range
        // facts are used only for conservative resource-domain checks.
        let scalar_range = if destination_knowledge != RegisterKnowledge::DeterministicUnknown {
            None
        } else if matches!(mnemonic, "andi" | "c.andi") {
            // A concrete generation seed still has a conservative result
            // range defined by the instruction's mask. Keep that proof next
            // to the exact representative instead of replacing the latter
            // with Unknown; downstream address construction needs both.
            immediate.map(|mask| {
                let maximum = (mask as u64) & self.gpr_width_mask();
                ScalarRange {
                    minimum: 0,
                    maximum,
                    step_bytes: if maximum == 0 { 0 } else { 1 },
                }
            })
        } else if matches!(mnemonic, "slli" | "c.slli") {
            sources.first().and_then(|source| {
                immediate
                    .and_then(|amount| u32::try_from(amount).ok())
                    .and_then(|amount| {
                        self.scalar_range(*source as u8)
                            .and_then(|range| range.shifted_left(amount))
                    })
                    .filter(|range| range.maximum <= self.gpr_width_mask())
            })
        } else if let Value::Constant(value) = value {
            Some(ScalarRange::exact(value))
        } else {
            match instruction {
                RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate { .. }) => None,
                RiscvInstruction::Pseudo(PseudoInstruction::Move { .. }) => sources
                    .first()
                    .and_then(|source| self.scalar_range(*source as u8)),
                _ => match (mnemonic, sources.as_slice()) {
                    (
                        "addi" | "c.addi" | "c.addi16sp" | "c.addi4spn",
                        [source],
                    ) => immediate.and_then(|delta| {
                        self.scalar_range(*source as u8)
                            .and_then(|range| range.shifted(delta))
                            .filter(|range| range.maximum <= self.gpr_width_mask())
                    }),
                    // Integer comparisons always produce one of the two
                    // architectural Boolean values. Keep the comparison
                    // result abstract instead of evaluating its concrete
                    // inputs; downstream masks/shifts can then prove a
                    // bounded but non-exact runtime address domain.
                    ("slt" | "sltu", [_, _])
                    | ("slti" | "sltiu", [_])
                    | ("seqz" | "snez" | "sltz" | "sgtz", [_]) => Some(ScalarRange {
                        minimum: 0,
                        maximum: 1,
                        step_bytes: 1,
                    }),
                    // Bit extraction is also Boolean even when the selected
                    // bit and source value are not known concretely.
                    ("bext", [_, _]) | ("bexti", [_]) => Some(ScalarRange {
                        minimum: 0,
                        maximum: 1,
                        step_bytes: 1,
                    }),
                    // Population/leading/trailing-zero counts are bounded by
                    // the architectural operation width. The word forms
                    // operate on exactly 32 bits and sign-extend that small
                    // non-negative result on RV64.
                    ("clz" | "ctz" | "cpop", [_]) => Some(ScalarRange {
                        minimum: 0,
                        maximum: u64::from(self.16.map(XLen::bits).unwrap_or(64)),
                        step_bytes: 1,
                    }),
                    ("clzw" | "ctzw" | "cpopw", [_]) => Some(ScalarRange {
                        minimum: 0,
                        maximum: 32,
                        step_bytes: 1,
                    }),
                    ("zext.b" | "c.zext.b", [_]) => Some(ScalarRange {
                        minimum: 0,
                        maximum: u8::MAX.into(),
                        step_bytes: 1,
                    }),
                    ("zext.h" | "c.zext.h", [_]) => Some(ScalarRange {
                        minimum: 0,
                        maximum: u16::MAX.into(),
                        step_bytes: 1,
                    }),
                    ("zext.w" | "c.zext.w", [_]) if self.16 == Some(XLen::X64) => {
                        Some(ScalarRange {
                            minimum: 0,
                            maximum: u64::from(u32::MAX),
                            step_bytes: 1,
                        })
                    }
                    // min/max return one of their two operands. Their union
                    // hull is a safe range even for signed comparisons because
                    // the stored GPR representations remain unsigned values.
                    ("min" | "max" | "minu" | "maxu", [left, right]) => self
                        .scalar_range(*left as u8)
                        .zip(self.scalar_range(*right as u8))
                        .map(|(left, right)| left.joined(right)),
                    ("andi" | "c.andi", [_source]) => immediate.map(|mask| {
                        let width_mask = self.gpr_width_mask();
                        let maximum = (mask as u64) & width_mask;
                        ScalarRange {
                            minimum: 0,
                            maximum,
                            step_bytes: if maximum == 0 { 0 } else { 1 },
                        }
                    }),
                    ("slli" | "c.slli", [source]) => immediate
                        .and_then(|amount| u32::try_from(amount).ok())
                        .and_then(|amount| {
                            self.scalar_range(*source as u8)
                                .and_then(|range| range.shifted_left(amount))
                        })
                        .filter(|range| range.maximum <= self.gpr_width_mask()),
                    ("srli" | "c.srli", [source]) => immediate
                        .and_then(|amount| self.valid_shift_amount(amount))
                        .and_then(|amount| {
                            self.scalar_range(*source as u8).map(|range| ScalarRange {
                                minimum: range.minimum >> amount,
                                maximum: range.maximum >> amount,
                                step_bytes: 1,
                            })
                        }),
                    ("sll", [source, amount_register]) => self
                        .scalar_range(*source as u8)
                        .zip(self.scalar_range(*amount_register as u8))
                        .and_then(|(source, amount)| {
                            let width = u64::from(self.16.map(XLen::bits).unwrap_or(64));
                            if source.minimum > source.maximum
                                || amount.minimum > amount.maximum
                                || amount.maximum >= width
                            {
                                return None;
                            }
                            let minimum_shift = u32::try_from(amount.minimum).ok()?;
                            let maximum_shift = u32::try_from(amount.maximum).ok()?;
                            let minimum_scale = 1u64.checked_shl(minimum_shift)?;
                            let maximum_scale = 1u64.checked_shl(maximum_shift)?;
                            let minimum = source.minimum.checked_mul(minimum_scale)?;
                            let maximum = source.maximum.checked_mul(maximum_scale)?;
                            (maximum <= self.gpr_width_mask()).then_some(ScalarRange {
                                minimum,
                                maximum,
                                step_bytes: if minimum == maximum { 0 } else { 1 },
                            })
                        }),
                    ("srl", [source, amount_register]) => self
                        .scalar_range(*source as u8)
                        .zip(self.scalar_range(*amount_register as u8))
                        .and_then(|(source, amount)| {
                            let width = u64::from(self.16.map(XLen::bits).unwrap_or(64));
                            if source.minimum > source.maximum
                                || amount.minimum > amount.maximum
                                || amount.maximum >= width
                            {
                                return None;
                            }
                            let minimum_shift = u32::try_from(amount.minimum).ok()?;
                            let maximum_shift = u32::try_from(amount.maximum).ok()?;
                            let minimum = source.minimum >> maximum_shift;
                            let maximum = source.maximum >> minimum_shift;
                            Some(ScalarRange {
                                minimum,
                                maximum,
                                step_bytes: if minimum == maximum { 0 } else { 1 },
                            })
                        }),
                    ("mul", [left, right]) => self
                        .scalar_range(*left as u8)
                        .and_then(|left| {
                            self.scalar_range(*right as u8).and_then(|right| {
                                let minimum = left.minimum.checked_mul(right.minimum)?;
                                let maximum = left.maximum.checked_mul(right.maximum)?;
                                (maximum <= self.gpr_width_mask()).then_some(ScalarRange {
                                    minimum,
                                    maximum,
                                    step_bytes: 1,
                                })
                            })
                        }),
                    ("c.mv", [source]) => self.scalar_range(*source as u8),
                    ("add" | "c.add", [left, right]) => self.scalar_range(*left as u8).and_then(|left| {
                        self.scalar_range(*right as u8)
                            .and_then(|right| left.added(right))
                            .filter(|range| range.maximum <= self.gpr_width_mask())
                    }),
                    // C.SUB renders the explicitly encoded non-rd source
                    // first, followed by its read-modify-write destination.
                    // Reverse those operands here to model rd_old - rs2.
                    ("c.sub", [other, old_destination]) => self
                        .scalar_range(*old_destination as u8)
                        .and_then(|old| {
                            self.scalar_range(*other as u8)
                                .and_then(|other| old.subtracted(other))
                        })
                        .filter(|range| range.maximum <= self.gpr_width_mask()),
                    ("sub", [left, right]) => self
                        .scalar_range(*left as u8)
                        .and_then(|left| {
                            self.scalar_range(*right as u8)
                                .and_then(|right| left.subtracted(right))
                        })
                        .filter(|range| range.maximum <= self.gpr_width_mask()),
                    _ => None,
                },
            }
        };
        let address_domain = if destination_knowledge != RegisterKnowledge::DeterministicUnknown {
            None
        } else {
            match instruction {
                RiscvInstruction::Pseudo(PseudoInstruction::LoadLabelAddress {
                    label, ..
                }) if label == super::DATA_SYMBOL => Some(AddressDomain::exact(0)),
                RiscvInstruction::Pseudo(PseudoInstruction::Move { .. }) => sources
                    .first()
                    .and_then(|source| self.address_domain(*source as u8)),
                _ => match (mnemonic, sources.as_slice()) {
                    ("addi" | "c.addi" | "c.addi16sp" | "c.addi4spn", [source]) => {
                        immediate.and_then(|delta| {
                            self.address_domain(*source as u8)
                                .and_then(|domain| domain.shifted(delta))
                        })
                    }
                    ("add" | "c.add", [left, right]) => self
                        .address_domain(*left as u8)
                        .and_then(|domain| {
                            self.scalar_range(*right as u8)
                                .and_then(|range| domain.added(range))
                        })
                        .or_else(|| {
                            self.address_domain(*right as u8).and_then(|domain| {
                                self.scalar_range(*left as u8)
                                    .and_then(|range| domain.added(range))
                            })
                        }),
                    ("c.mv", [source]) => self.address_domain(*source as u8),
                    _ => None,
                },
            }
                .or_else(|| match value {
                    Value::Address(offset) => Some(AddressDomain::exact(offset)),
                    _ => None,
                })
        };
        let has_multiple_destinations = destinations.len() > 1;
        let value = if !has_multiple_destinations {
            value
        } else {
            // The small value transfer below models one output at a time. Do
            // not copy one result's constant/address fact, source provenance,
            // or determinism onto every output of a multi-destination
            // instruction. Without per-result semantics, none of those facts
            // is safe to attribute to an individual destination.
            Value::Unknown
        };
        let constant_constructor = matches!(
            instruction,
            RiscvInstruction::Pseudo(
                PseudoInstruction::LoadImmediate { .. }
                    | PseudoInstruction::LoadLabelAddress { .. }
                    | PseudoInstruction::LoadAddress { .. }
            )
        );
        let loaded_at = if load && site != usize::MAX {
            Some(site)
        } else if matches!(
            instruction,
            RiscvInstruction::Pseudo(PseudoInstruction::Move { .. })
        ) {
            sources.first().and_then(|source| self.2[*source])
        } else {
            None
        };
        for register in destinations.keys().copied().map(usize::from) {
            if register == 0 || register >= self.0.len() {
                continue;
            }
            self.0[register] = value;
            self.1[register] = if constant_constructor || has_multiple_destinations {
                BTreeSet::new()
            } else {
                dependencies.clone()
            };
            self.2[register] = if has_multiple_destinations {
                None
            } else {
                loaded_at
            };
            self.3[register] = self.3[register].wrapping_add(1);
            // The transfer model lacks per-destination result semantics, but
            // that does not make an architecturally deterministic operation
            // nondeterministic across implementations. Keep the source-based
            // architectural knowledge while discarding only the concrete
            // value/provenance facts above.
            self.4[register] = destination_knowledge;
            self.9[register] = if !has_multiple_destinations {
                scalar_range
            } else {
                None
            };
            self.10[register] = if !has_multiple_destinations {
                address_domain
            } else {
                None
            };
            self.11[register] = value;
        }
        self.apply_memory_write(
            memory_plan,
            site,
            stored_register,
            stored_register_version,
            stored_data_deterministic,
        );
        if vector_register_instruction {
            self.13.vstart = CsrValueFact::Constant(0);
        }
    }

    /// Advance an AMO after its caller has independently bound the exact
    /// LocalAccess pair to an owner-private Scene role and proved its complete
    /// byte envelope disjoint from every peer/shared/control region. The
    /// ordinary transfer remains conservative; only this context-bearing path
    /// may promote the returned old value and a deterministic RMW byte image.
    pub(crate) fn advance_at_with_owner_private_atomic_rmw(
        &mut self,
        instruction: &RiscvInstruction,
        site: usize,
        offset: u64,
        width: u8,
    ) {
        let plan = self.memory_access_plan(instruction);
        let old_sources = plan
            .filter(|plan| plan.address == offset && plan.width == width && plan.reads && plan.writes)
            .map(|plan| self.read_memory_sources(plan.address, plan.width))
            .unwrap_or_default();
        let metadata = instruction.instruction_metadata();
        let atomic_rmw = metadata
            .and_then(|metadata| metadata.concurrency_semantics())
            .is_some_and(|semantics| semantics.class == MemoryConcurrencyClass::AtomicRmw);
        let old_value_deterministic = atomic_rmw
            && !self.8
            && width != 0
            && offset % u64::from(width) == 0
            && old_sources.len() == usize::from(width)
            && old_sources.iter().enumerate().all(|(byte, source)| {
                source.byte_offset == offset + byte as u64
                    && source.store_site.is_some_and(|store_site| store_site < site)
                    && source.certain
                    && source.data_deterministic
            });
        let replacement_is_deterministic = metadata
            .and_then(|metadata| metadata.concurrency_semantics())
            .and_then(|semantics| semantics.data_operand.as_deref())
            .and_then(|name| {
                instruction
                    .register_operands()
                    .into_iter()
                    .find(|operand| operand.name == name)
            })
            .filter(|operand| {
                operand.register.bank == RegisterBank::Integer
                    && operand.usage == RuntimeOperandUsage::Source
            })
            .is_some_and(|operand| {
                self.knowledge(operand.register.physical_number)
                    == RegisterKnowledge::DeterministicUnknown
            });
        let destinations = instruction
            .register_operands()
            .into_iter()
            .filter(|operand| {
                operand.usage == RuntimeOperandUsage::Destination
                    && operand.register.bank == RegisterBank::Integer
            })
            .map(|operand| operand.register.physical_number)
            .collect::<BTreeSet<_>>();

        self.advance_at_with_stable_load(instruction, site, false);

        if old_value_deterministic {
            if let [register] = destinations.iter().copied().collect::<Vec<_>>().as_slice()
                && *register != 0
                && (*register as usize) < self.0.len()
            {
                let index = *register as usize;
                self.0[index] = Value::Unknown;
                self.1[index] = old_sources
                    .iter()
                    .filter_map(|source| source.store_site)
                    .chain((site != usize::MAX).then_some(site))
                    .collect();
                self.4[index] = RegisterKnowledge::DeterministicUnknown;
                self.9[index] = None;
                self.10[index] = None;
                self.11[index] = Value::Unknown;
            }
        }

        // The RMW's new byte image is deterministic only if both the old
        // initialized bytes and the replacement operand are deterministic.
        // Do not attach rs2 as a plain-store data source: an AMO's bytes are a
        // function of its old value and operation as well.
        if old_value_deterministic && replacement_is_deterministic {
            for byte in 0..width {
                if let Some(source) = self.5.get_mut(&(offset + u64::from(byte)))
                    && source.store_site == (site != usize::MAX).then_some(site)
                {
                    source.data_deterministic = true;
                    source.certain = true;
                }
            }
        }
    }

    /// Conservatively account for a RANDOM_BODY instruction whose
    /// synchronous exception may be handled by skipping the instruction.
    /// The successful path advances normally; the skipped path retains the
    /// old destination. This is a must-fact join: only facts valid on both
    /// paths survive, and the merged destination receives a fresh version so
    /// it cannot be mistaken for either input definition.
    pub fn advance_with_exception_skip_at(&mut self, instruction: &RiscvInstruction, site: usize) {
        let before = self.clone();
        self.advance_at(instruction, site);
        self.12 = before.12.merge(self.12);
        self.13 = before.13.merge(self.13);
        // The successful path may have read memory, but the handler can also
        // skip the instruction before that read takes effect. The latest-read
        // snapshot therefore has no source common to both paths. In
        // particular, do not expose a skipped load as an executed producer.
        self.7.clear();

        // A synchronous fault may skip a store as well as a load. Preserve an
        // unchanged byte source; when success and skip paths differ, retain
        // the possible store site but mark it as an uncertain reads-from fact.
        let changed_memory_bytes = before
            .5
            .keys()
            .chain(self.5.keys())
            .copied()
            .collect::<BTreeSet<_>>();
        for address in changed_memory_bytes {
            if before.5.get(&address) == self.5.get(&address) {
                continue;
            }
            let mut candidate = self.5.get(&address).copied().unwrap_or(MemoryByteVersion {
                byte_offset: address,
                store_site: None,
                store_version: 0,
                store_byte_index: 0,
                data_register: None,
                data_register_version: None,
                floating_data_register: None,
                floating_data_register_version: None,
                vector_data_register: None,
                vector_data_register_version: None,
                vector_data_register_count: None,
                vector_data_knowledge: None,
                data_deterministic: false,
                certain: false,
            });
            candidate.certain = false;
            self.5.insert(address, candidate);
        }

        let floating_destinations = instruction
            .register_operands()
            .into_iter()
            .filter(|operand| {
                operand.usage == RuntimeOperandUsage::Destination
                    && operand.register.bank == RegisterBank::FloatingPoint
            })
            .map(|operand| operand.register.physical_number)
            .filter(|register| *register < 32)
            .collect::<BTreeSet<_>>();
        for register in floating_destinations {
            let index = register as usize;
            let old_version = before.14.versions[index];
            let new_version = self.14.versions[index];
            let old_knowledge = before.14.knowledge[index];
            let new_knowledge = self.14.knowledge[index];
            self.14.versions[index] = old_version.max(new_version).wrapping_add(1);
            self.14.knowledge[index] = if old_version == new_version {
                old_knowledge
            } else if old_knowledge == RegisterKnowledge::Uninitialized
                || new_knowledge == RegisterKnowledge::Uninitialized
            {
                RegisterKnowledge::Uninitialized
            } else {
                // This model does not retain exact FP bits, so it cannot
                // prove that a skipped write and a successful write agree.
                RegisterKnowledge::ArchitecturallyNondeterministic
            };
            self.14.dependencies[index] = if old_version == new_version {
                before.14.dependencies[index].clone()
            } else {
                // A skipped FPR write creates two possible versions. Without
                // a bit-level equality proof, neither path's dependency set
                // is a sound must-dependence fact for the merged value.
                BTreeSet::new()
            };
        }

        // Vector facts retain no concrete bits. A skipped vector destination
        // can therefore be merged only as an unchanged old value when both
        // paths have the same version; otherwise the old and successful
        // whole-register and lane-zero values may differ. Keep both projections
        // architecturally nondeterministic instead of treating a successful
        // vector write as an unconditional initialization.
        let vector_destinations = instruction
            .register_operands()
            .into_iter()
            .filter(|operand| {
                operand.usage == RuntimeOperandUsage::Destination
                    && operand.register.bank == RegisterBank::Vector
            })
            .map(|operand| operand.register.physical_number)
            .filter(|register| *register < 32)
            .collect::<BTreeSet<_>>();
        for register in vector_destinations {
            let index = register as usize;
            let old_version = before.15.versions[index];
            let new_version = self.15.versions[index];
            let old_whole_knowledge = before.15.whole_register_knowledge[index];
            let new_whole_knowledge = self.15.whole_register_knowledge[index];
            let old_knowledge = before.15.lane_zero_knowledge[index];
            let new_knowledge = self.15.lane_zero_knowledge[index];
            let whole_dependencies: BTreeSet<usize> = before.15.whole_register_dependencies[index]
                .intersection(&self.15.whole_register_dependencies[index])
                .copied()
                .collect();
            let dependencies: BTreeSet<usize> = before.15.lane_zero_dependencies[index]
                .intersection(&self.15.lane_zero_dependencies[index])
                .copied()
                .collect();
            self.15.versions[index] = old_version.max(new_version).wrapping_add(1);
            self.15.whole_register_dependencies[index] = whole_dependencies;
            self.15.whole_register_knowledge[index] = if old_version == new_version {
                old_whole_knowledge
            } else if old_whole_knowledge == RegisterKnowledge::Uninitialized
                || new_whole_knowledge == RegisterKnowledge::Uninitialized
            {
                RegisterKnowledge::Uninitialized
            } else {
                RegisterKnowledge::ArchitecturallyNondeterministic
            };
            self.15.lane_zero_dependencies[index] = dependencies;
            self.15.lane_zero_knowledge[index] = if old_version == new_version {
                old_knowledge
            } else if old_knowledge == RegisterKnowledge::Uninitialized
                || new_knowledge == RegisterKnowledge::Uninitialized
            {
                RegisterKnowledge::Uninitialized
            } else {
                RegisterKnowledge::ArchitecturallyNondeterministic
            };
        }

        let destinations = instruction
            .register_operands()
            .into_iter()
            .filter(|operand| {
                operand.usage == RuntimeOperandUsage::Destination
                    && operand.register.bank == riscv_instruction_types::RegisterBank::Integer
            })
            .map(|operand| operand.register.physical_number as usize)
            .filter(|register| *register != 0 && *register < self.0.len())
            .collect::<BTreeSet<_>>();
        if destinations.is_empty() {
            return;
        }

        for rd in destinations {
            let successful_value = self.0[rd];
            let skipped_value = before.0[rd];
            let successful_knowledge = self.4[rd];
            let skipped_knowledge = before.4[rd];
            let exact_same_value = matches!(
                (skipped_value, successful_value),
                (Value::Constant(left), Value::Constant(right)) if left == right
            ) || matches!(
                (skipped_value, successful_value),
                (Value::Address(left), Value::Address(right)) if left == right
            );

            self.0[rd] = if exact_same_value {
                successful_value
            } else {
                Value::Unknown
            };
            // Only dependencies that exist on both paths remain guaranteed.
            // In particular, a load/AMO site exists only on the successful
            // path and cannot certify a source after the handler skipped it.
            let dependencies = before.1[rd].intersection(&self.1[rd]).copied().collect();
            let loaded_at = (before.2[rd] == self.2[rd]).then_some(self.2[rd]).flatten();
            self.1[rd] = dependencies;
            self.2[rd] = loaded_at;
            // The merged definition is a new phi-like identity. It must not
            // be mistaken for either the older value or the successful write.
            self.3[rd] = self.3[rd].max(before.3[rd]).wrapping_add(1);
            self.4[rd] = if skipped_knowledge == RegisterKnowledge::Uninitialized
                || successful_knowledge == RegisterKnowledge::Uninitialized
            {
                RegisterKnowledge::Uninitialized
            } else if exact_same_value {
                // The exact value fact is stronger than the coarse source
                // knowledge: for example, masking any input with zero yields
                // the same constant on both paths even when the input itself
                // is not modeled precisely.
                RegisterKnowledge::DeterministicUnknown
            } else {
                RegisterKnowledge::ArchitecturallyNondeterministic
            };
            // A range or address domain describes a deterministic value in
            // this state model. If skip and success can leave different
            // values, their numeric union may bound both outcomes but does
            // not make the value deterministic across CPUs. Keep an exact
            // fact only when both paths establish the same exact scalar or
            // symbol-relative address; otherwise drop the projections along
            // with the value fact.
            self.9[rd] = if self.4[rd] == RegisterKnowledge::DeterministicUnknown {
                match self.0[rd] {
                    Value::Constant(value) => Some(ScalarRange::exact(value)),
                    _ => None,
                }
            } else {
                None
            };
            self.10[rd] = if self.4[rd] == RegisterKnowledge::DeterministicUnknown {
                match self.0[rd] {
                    Value::Address(offset) => Some(AddressDomain::exact(offset)),
                    _ => None,
                }
            } else {
                None
            };
            self.11[rd] = self.0[rd];
        }
    }

    fn floating_inputs_knowledge(&self, instruction: &RiscvInstruction) -> RegisterKnowledge {
        let Some(metadata) = instruction.instruction_metadata() else {
            return RegisterKnowledge::ArchitecturallyNondeterministic;
        };
        if !metadata.touches_floating_point()
            || metadata.touches_vector_registers()
            || metadata.has_control_flow()
            || metadata.reads_csr()
            || metadata.writes_csr()
        {
            return RegisterKnowledge::ArchitecturallyNondeterministic;
        }

        let operands = instruction.register_operands();
        let mut input_knowledge = operands
            .iter()
            .filter(|operand| {
                operand.usage == RuntimeOperandUsage::Source
                    || (operand.usage == RuntimeOperandUsage::MemoryBase
                        && operand.register.bank == RegisterBank::Integer)
            })
            .map(|operand| match operand.register.bank {
                RegisterBank::Integer => self.knowledge(operand.register.physical_number),
                RegisterBank::FloatingPoint => {
                    self.floating_register_knowledge(operand.register.physical_number)
                }
                _ => RegisterKnowledge::ArchitecturallyNondeterministic,
            })
            .collect::<Vec<_>>();

        let text = instruction.to_string();
        let mnemonic = text.split_whitespace().next().unwrap_or_default();
        let has_dynamic_rounding = mnemonic.starts_with('f')
            && text
                .rsplit(',')
                .next()
                .is_some_and(|operand| operand.trim() == "dyn");
        if has_dynamic_rounding {
            // A merely deterministic-but-unknown FRM fact is insufficient:
            // encodings 5..=7 are reserved and their behavior is not a
            // portable input domain. Require the exact current mode to be a
            // defined architectural rounding mode before treating a dynamic
            // rounding operation as a deterministic input.
            input_knowledge.push(if matches!(self.12.frm, CsrValueFact::Constant(mode) if mode <= 4) {
                RegisterKnowledge::DeterministicUnknown
            } else {
                RegisterKnowledge::ArchitecturallyNondeterministic
            });
        }

        if input_knowledge.contains(&RegisterKnowledge::Uninitialized) {
            RegisterKnowledge::Uninitialized
        } else if input_knowledge
            .iter()
            .any(|knowledge| *knowledge != RegisterKnowledge::DeterministicUnknown)
        {
            RegisterKnowledge::ArchitecturallyNondeterministic
        } else {
            RegisterKnowledge::DeterministicUnknown
        }
    }

    fn vector_inputs_knowledge(
        &self,
        instruction: &RiscvInstruction,
        vector_start_was_zero: bool,
    ) -> RegisterKnowledge {
        let Some(metadata) = instruction.instruction_metadata() else {
            return RegisterKnowledge::ArchitecturallyNondeterministic;
        };
        if !metadata.touches_vector_registers()
            || metadata.has_control_flow()
            || metadata.reads_csr()
            || metadata.writes_csr()
            || !self.13.lane_zero_shape_supported
            || !self.13.lane_zero_active
            || !vector_start_was_zero
        {
            return RegisterKnowledge::ArchitecturallyNondeterministic;
        }

        let Some(source) = self.vector_scalar_extract_source(instruction) else {
            return RegisterKnowledge::ArchitecturallyNondeterministic;
        };
        self.vector_register_knowledge(source)
    }

    /// Return the single vector source only for the direct scalar extraction
    /// forms whose operand banks and destination geometry are fully modeled.
    fn vector_scalar_extract_source(&self, instruction: &RiscvInstruction) -> Option<u8> {
        let metadata = instruction.instruction_metadata()?;
        let mnemonic = metadata.mnemonic();
        let destination_bank = match mnemonic {
            "vmv.x.s" => RegisterBank::Integer,
            "vfmv.f.s" => RegisterBank::FloatingPoint,
            _ => return None,
        };
        if !metadata.touches_vector_registers()
            || metadata.has_control_flow()
            || metadata.reads_csr()
            || metadata.writes_csr()
            || !instruction.memory_operands().is_empty()
            || instruction.to_string().contains("v0.t")
        {
            return None;
        }
        let operands = instruction.register_operands();
        let sources = operands
            .iter()
            .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
            .collect::<Vec<_>>();
        let destinations = operands
            .iter()
            .filter(|operand| operand.usage == RuntimeOperandUsage::Destination)
            .collect::<Vec<_>>();
        if sources.len() != 1
            || sources[0].register.bank != RegisterBank::Vector
            || sources[0].register.physical_number >= 32
            || destinations.len() != 1
            || destinations[0].register.bank != destination_bank
            || destinations[0].register.physical_number >= 32
        {
            return None;
        }
        Some(sources[0].register.physical_number)
    }

    /// Recognize only `vmv.s.x`'s one-register, one-scalar source geometry.
    /// The caller separately decides whether the current VL/VTYPE/VSTART
    /// facts are strong enough to certify lane zero.
    fn vector_scalar_insert_source(&self, instruction: &RiscvInstruction) -> Option<(u8, u8)> {
        let metadata = instruction.instruction_metadata()?;
        if metadata.mnemonic() != "vmv.s.x"
            || !metadata.touches_vector_registers()
            || metadata.has_control_flow()
            || metadata.reads_csr()
            || metadata.writes_csr()
            || !instruction.memory_operands().is_empty()
            || instruction.to_string().contains("v0.t")
        {
            return None;
        }
        let operands = instruction.register_operands();
        let sources = operands
            .iter()
            .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
            .collect::<Vec<_>>();
        let destinations = operands
            .iter()
            .filter(|operand| operand.usage == RuntimeOperandUsage::Destination)
            .collect::<Vec<_>>();
        if sources.len() != 1
            || sources[0].register.bank != RegisterBank::Integer
            || sources[0].register.physical_number >= 32
            || destinations.len() != 1
            || destinations[0].register.bank != RegisterBank::Vector
            || destinations[0].register.physical_number >= 32
        {
            return None;
        }
        Some((
            destinations[0].register.physical_number,
            sources[0].register.physical_number,
        ))
    }

    fn vector_input_dependencies(&self, instruction: &RiscvInstruction) -> BTreeSet<usize> {
        let mnemonic = instruction
            .instruction_metadata()
            .map(|metadata| metadata.mnemonic());
        if matches!(mnemonic, Some("vmv.x.s" | "vfmv.f.s")) {
            return self
                .vector_scalar_extract_source(instruction)
                .and_then(|register| self.15.lane_zero_dependencies.get(register as usize))
                .cloned()
                .unwrap_or_default();
        }
        instruction
            .register_operands()
            .into_iter()
            .filter(|operand| {
                operand.usage == RuntimeOperandUsage::Source
                    && operand.register.bank == RegisterBank::Vector
            })
            .filter_map(|operand| {
                self.15
                    .lane_zero_dependencies
                    .get(operand.register.physical_number as usize)
            })
            .flat_map(|dependencies| dependencies.iter().copied())
            .collect()
    }

    /// The whole-register transfer below needs one exact, fully active m1
    /// configuration. This excludes tail/mask lanes entirely instead of
    /// assigning deterministic facts to agnostic or preserved bits.
    fn vector_full_register_shape_is_active(&self) -> bool {
        if !self.vector_start_is_exact_zero() {
            return false;
        }
        let CsrValueFact::Constant(vtype) = self.13.vtype else {
            return false;
        };
        if vtype & 0b111 != 0 {
            return false;
        }
        let Some(sew) = supported_vector_vtype_sew(vtype, self.13.elen_bits) else {
            return false;
        };
        let Some(vlmax) = self.vector_vlmax(sew) else {
            return false;
        };
        matches!(self.13.vl, CsrValueFact::Constant(vl) if vl == vlmax)
    }

    /// `vfmv.v.f` is defined only for the supported FP element widths. Keep
    /// its scalar-to-vector fact separate from integer `vmv.v.x`, whose
    /// element-width domain is broader.
    fn vector_fp_scalar_transfer_shape_is_supported(&self) -> bool {
        let CsrValueFact::Constant(vtype) = self.13.vtype else {
            return false;
        };
        matches!(
            supported_vector_vtype_sew(vtype, self.13.elen_bits),
            Some(16 | 32 | 64)
        )
    }

    /// Return a full-register deterministic fact only for the straight-line,
    /// normal-completion subset whose encoded effects are complete here:
    /// unmasked m1 moves and common element-wise integer arithmetic. The
    /// caller's complete Vector/CSR observation profile is required before
    /// this state object receives a VLEN/ELEN profile. Unsupported opcodes,
    /// masked forms, memory operations, and non-m1 groups fail closed.
    fn modeled_whole_vector_result(
        &self,
        instruction: &RiscvInstruction,
        site: usize,
    ) -> Option<(RegisterKnowledge, BTreeSet<usize>)> {
        let metadata = instruction.instruction_metadata()?;
        if !metadata.touches_vector_registers()
            || metadata.has_control_flow()
            || metadata.reads_csr()
            || metadata.writes_csr()
            || !instruction.memory_operands().is_empty()
            || !self.vector_full_register_shape_is_active()
        {
            return None;
        }
        let rendered = instruction.to_string();
        if rendered.contains("v0.t") {
            return None;
        }
        let mut pieces = rendered.split_whitespace();
        let mnemonic = pieces.next()?.to_ascii_lowercase();
        let operands = instruction.register_operands();
        let destinations = operands
            .iter()
            .filter(|operand| {
                operand.usage == RuntimeOperandUsage::Destination
                    && operand.register.bank == RegisterBank::Vector
            })
            .collect::<Vec<_>>();
        if destinations.len() != 1 {
            return None;
        }
        let sources = operands
            .iter()
            .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
            .collect::<Vec<_>>();

        let mut input_knowledge = Vec::new();
        let mut dependencies = BTreeSet::new();
        let move_is_modeled = match mnemonic.as_str() {
            "vmv.v.i" => {
                let immediate_is_present = rendered
                    .rsplit(',')
                    .next()
                    .is_some_and(|token| token.trim().parse::<i64>().is_ok());
                immediate_is_present && sources.is_empty()
            }
            "vmv.v.x" => {
                if sources.len() == 1 && sources[0].register.bank == RegisterBank::Integer {
                    let register = sources[0].register.physical_number as usize;
                    input_knowledge.push(self.knowledge(register as u8));
                    dependencies.extend(self.1[register].iter().copied());
                    if let Some(load_site) = self.2[register] {
                        dependencies.insert(load_site);
                    }
                    true
                } else {
                    false
                }
            }
            "vmv.s.x" => {
                if let Some((destination, source)) =
                    self.vector_scalar_insert_source(instruction)
                {
                    let destination = destination as usize;
                    let source = source as usize;
                    input_knowledge.push(
                        self.vector_register_group_knowledge(destination as u8, 1),
                    );
                    input_knowledge.push(self.knowledge(source as u8));
                    dependencies.extend(
                        self.15.whole_register_dependencies[destination]
                            .iter()
                            .copied(),
                    );
                    dependencies.extend(self.1[source].iter().copied());
                    if let Some(load_site) = self.2[source] {
                        dependencies.insert(load_site);
                    }
                    true
                } else {
                    false
                }
            }
            "vmv.v.v" => {
                if sources.len() == 1 && sources[0].register.bank == RegisterBank::Vector {
                    let register = sources[0].register.physical_number;
                    input_knowledge.push(self.vector_register_group_knowledge(register, 1));
                    dependencies.extend(
                        self.15.whole_register_dependencies[register as usize]
                            .iter()
                            .copied(),
                    );
                    true
                } else {
                    false
                }
            }
            "vfmv.v.f" => {
                if self.vector_fp_scalar_transfer_shape_is_supported()
                    && sources.len() == 1
                    && sources[0].register.bank == RegisterBank::FloatingPoint
                {
                    let register = sources[0].register.physical_number as usize;
                    input_knowledge.push(self.floating_register_knowledge(register as u8));
                    dependencies.extend(self.14.dependencies[register].iter().copied());
                    true
                } else {
                    false
                }
            }
            _ => false,
        };

        let operation_is_modeled = if move_is_modeled {
            true
        } else {
            let Some((_operation, form)) = mnemonic.rsplit_once('.') else {
                return None;
            };
            if !vector_integer_result_transfer_is_modeled(&mnemonic) {
                return None;
            }
            let source_shape_is_exact = match form {
                "vv" => {
                    sources.len() == 2
                        && sources
                            .iter()
                            .all(|operand| operand.register.bank == RegisterBank::Vector)
                }
                "vx" => {
                    sources.len() == 2
                        && sources
                            .iter()
                            .filter(|operand| operand.register.bank == RegisterBank::Vector)
                            .count()
                            == 1
                        && sources
                            .iter()
                            .filter(|operand| operand.register.bank == RegisterBank::Integer)
                            .count()
                            == 1
                }
                "vi" => {
                    sources.len() == 1
                        && sources[0].register.bank == RegisterBank::Vector
                        && rendered
                            .rsplit(',')
                            .next()
                            .is_some_and(|token| token.trim().parse::<i64>().is_ok())
                }
                _ => false,
            };
            if !source_shape_is_exact {
                return None;
            }
            for source in &sources {
                match source.register.bank {
                    RegisterBank::Vector => {
                        let register = source.register.physical_number;
                        input_knowledge
                            .push(self.vector_register_group_knowledge(register, 1));
                        dependencies.extend(
                            self.15.whole_register_dependencies[register as usize]
                                .iter()
                                .copied(),
                        );
                    }
                    RegisterBank::Integer => {
                        let register = source.register.physical_number as usize;
                        input_knowledge.push(self.knowledge(register as u8));
                        dependencies.extend(self.1[register].iter().copied());
                        if let Some(load_site) = self.2[register] {
                            dependencies.insert(load_site);
                        }
                    }
                    RegisterBank::FloatingPoint => return None,
                }
            }
            true
        };
        if !operation_is_modeled {
            return None;
        }
        dependencies.extend(self.vector_input_dependencies(instruction));
        if site != usize::MAX {
            dependencies.insert(site);
        }
        Some((
            combine_register_knowledge(&input_knowledge),
            dependencies,
        ))
    }

    /// Reconstruct a full vector-loadback result only when all sixteen e8/m1
    /// bytes come from one certain, complete vector-store version. Scalar
    /// stores, mixed ages, partial ranges, unknown sources, other EMULs, and
    /// masked/tail-active forms never acquire a full-group fact.
    fn modeled_vector_loadback_result(
        &self,
        instruction: &RiscvInstruction,
        plan: Option<MemoryAccessPlan>,
        byte_sources: &[MemoryByteVersion],
        site: usize,
    ) -> Option<(RegisterKnowledge, BTreeSet<usize>)> {
        let plan = plan?;
        let metadata = instruction.instruction_metadata()?;
        let mnemonic = metadata.mnemonic();
        if !plan.vector_memory
            || !plan.reads
            || plan.writes
            || plan.width != 16
            || mnemonic != "vle8.v"
            || !metadata.touches_vector_registers()
            || metadata.has_control_flow()
            || metadata.reads_csr()
            || metadata.writes_csr()
            || !instruction.to_string().contains("vle8.v")
            || instruction.to_string().contains("v0.t")
            || !self.vector_full_register_shape_is_active()
            || self.13.vlen_bits != Some(128)
            || !matches!(self.13.vtype, CsrValueFact::Constant(0))
            || byte_sources.len() != 16
        {
            return None;
        }
        let vector_destinations = instruction
            .register_operands()
            .into_iter()
            .filter(|operand| {
                operand.usage == RuntimeOperandUsage::Destination
                    && operand.register.bank == RegisterBank::Vector
            })
            .collect::<Vec<_>>();
        if vector_destinations.len() != 1 {
            return None;
        }
        let first = *byte_sources.first()?;
        let source_register = first.vector_data_register?;
        let source_version = first.vector_data_register_version?;
        let store_site = first.store_site?;
        let store_version = first.store_version;
        let source_count = first.vector_data_register_count?;
        let source_knowledge = first.vector_data_knowledge?;
        let source_index = usize::from(source_register);
        let source_dependencies = self.15.whole_register_dependencies.get(source_index)?;
        if source_count != 1
            || plan.vector_data_register_count != Some(source_count)
            || !first.certain
            || first.data_deterministic
                != (source_knowledge == RegisterKnowledge::DeterministicUnknown)
            || self.15.versions.get(source_index).copied() != Some(source_version)
            || self.vector_full_register_knowledge(source_register) != source_knowledge
        {
            return None;
        }
        for (byte_index, source) in byte_sources.iter().enumerate() {
            if source.byte_offset != plan.address.checked_add(byte_index as u64)?
                || source.store_site != Some(store_site)
                || source.store_version != store_version
                || source.store_byte_index != byte_index as u8
                || source.vector_data_register != Some(source_register)
                || source.vector_data_register_version != Some(source_version)
                || source.vector_data_register_count != Some(source_count)
                || source.vector_data_knowledge != Some(source_knowledge)
                || source.data_deterministic != first.data_deterministic
                || !source.certain
            {
                return None;
            }
        }
        let mut dependencies = (*source_dependencies).clone();
        dependencies.insert(store_site);
        if site != usize::MAX {
            dependencies.insert(site);
        }
        Some((source_knowledge, dependencies))
    }

    /// Track only the small configuration domain needed by lane-zero
    /// transfers. Dynamic `vsetvl`, fractional/wide LMUL, and unsupported
    /// element widths deliberately disable the fact instead of guessing the
    /// active shape or AVL result.
    fn advance_vector_configuration(&mut self, instruction: &RiscvInstruction) {
        let rendered = instruction.to_string();
        let mut pieces = rendered.split_whitespace();
        let Some(mnemonic) = pieces.next().map(str::to_ascii_lowercase) else {
            return;
        };
        if !mnemonic.starts_with("vset") {
            let fault_only_first_load = instruction
                .instruction_metadata()
                .is_some_and(|metadata| {
                    metadata.touches_vector_registers()
                        && metadata.mnemonic().ends_with("ff.v")
                        && metadata.concurrency_semantics().is_some_and(|semantics| {
                            semantics.class == MemoryConcurrencyClass::PlainLoad
                        })
                })
                && instruction
                    .memory_operands()
                    .iter()
                    .any(|memory| memory.access == RuntimeMemoryAccess::Vector);
            if fault_only_first_load {
                // Fault-only-first vector loads may shorten VL when a later
                // element encounters a fault. The linear transfer has no
                // page/access outcome model, so retain VTYPE but discard any
                // exact VL and active-lane fact before a later vector slot can
                // rely on the old configuration.
                self.13.vl = CsrValueFact::Unmodelled;
                self.13.lane_zero_active = false;
            }
            return;
        }

        // A configuration-changing instruction that is not modeled below
        // invalidates both facts. Do this before parsing operands so malformed
        // or newly-added VSET spellings cannot preserve a stale baseline.
        let previous_vl = self.13.vl;
        let previous_vtype = self.13.vtype;
        let previous_active = self.13.lane_zero_active;
        self.13.vl = CsrValueFact::Unmodelled;
        self.13.vtype = CsrValueFact::Unmodelled;
        self.13.lane_zero_active = false;
        self.13.lane_zero_shape_supported = false;
        if mnemonic == "vsetvl" {
            // The dynamic register form can select implementation-dependent
            // VL/VTYPE behavior. Keep no vector configuration or value-shape
            // facts alive across it. VSTART is architecturally preserved by
            // VSET instructions, so retain its existing fact: a known zero
            // remains a valid prerequisite for a later vector transfer, while
            // an unknown/nonzero value remains just as restrictive as before.
            self.15.invalidate_all();
            return;
        }
        if !matches!(mnemonic.as_str(), "vsetvli" | "vsetivli") {
            return;
        }

        let operands = pieces
            .flat_map(|piece| piece.split(','))
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .collect::<Vec<_>>();
        let Some(destination) = operands.first().and_then(|value| parse_integer_register(value))
        else {
            return;
        };
        let Some(vtype) = parse_vector_vtype(&operands) else {
            return;
        };
        let Some(sew) = supported_vector_vtype_sew(vtype, self.13.elen_bits) else {
            return;
        };
        let preserves_current_vl = mnemonic == "vsetvli"
            && destination == 0
            && operands
                .get(1)
                .and_then(|value| parse_integer_register(value))
                == Some(0)
            && matches!(previous_vtype, CsrValueFact::Constant(previous) if previous == vtype);

        self.13.vtype = CsrValueFact::Constant(vtype);
        self.13.lane_zero_shape_supported = vtype & 0b111 == 0 && sew <= 32;

        let avl = match mnemonic.as_str() {
            "vsetivli" => operands
                .get(1)
                .and_then(|value| parse_unsigned_immediate(value))
                .filter(|value| *value < 32)
                .map(CsrValueFact::Constant),
            "vsetvli" => {
                let source = operands.get(1).and_then(|value| parse_integer_register(value));
                match source {
                    Some(0) if destination == 0 => Some(previous_vl),
                    Some(0) => self
                        .vector_vlmax(sew)
                        .map(CsrValueFact::Constant),
                    Some(register) => match self.0[register as usize] {
                        Value::Constant(value) => Some(CsrValueFact::Constant(value)),
                        _ => Some(CsrValueFact::Unmodelled),
                    },
                    None => None,
                }
            }
            _ => None,
        };
        let Some(avl) = avl else {
            return;
        };
        self.13.vl = if preserves_current_vl {
            previous_vl
        } else {
            match avl {
                CsrValueFact::Constant(avl) => self
                    .vector_effective_vl(avl, sew)
                    .map(CsrValueFact::Constant)
                    .unwrap_or(CsrValueFact::Unmodelled),
                CsrValueFact::DeterministicUnknown | CsrValueFact::Unmodelled => {
                    CsrValueFact::Unmodelled
                }
            }
        };

        self.13.lane_zero_active = if !self.13.lane_zero_shape_supported {
            false
        } else if matches!(self.13.vl, CsrValueFact::Constant(value) if value > 0) {
            true
        } else if matches!(self.13.vl, CsrValueFact::Constant(0)) {
            false
        } else {
            match mnemonic.as_str() {
                "vsetivli" => operands
                    .get(1)
                    .and_then(|value| parse_unsigned_immediate(value))
                    .is_some_and(|avl| avl > 0),
                "vsetvli" => operands
                    .get(1)
                    .and_then(|register| parse_integer_register(register))
                    .is_some_and(|register| {
                        if register == 0 {
                            if destination == 0 {
                                previous_active
                            } else {
                                true
                            }
                        } else {
                            self.scalar_range(register)
                                .is_some_and(|range| range.minimum > 0)
                        }
                    }),
                _ => false,
            }
        };
    }

    fn vector_vlmax(&self, sew: u16) -> Option<u64> {
        let vlen = u64::from(self.13.vlen_bits?);
        let elements = vlen / u64::from(sew);
        (elements > 0).then_some(elements)
    }

    /// Compute VL only in the portions of the V specification where its
    /// result is unique. In the AVL interval (VLMAX, 2*VLMAX), implementations
    /// may choose different legal VL values, so the fact remains unknown.
    fn vector_effective_vl(&self, avl: u64, sew: u16) -> Option<u64> {
        if avl == 0 {
            return Some(0);
        }
        let vlmax = self.vector_vlmax(sew)?;
        if avl <= vlmax {
            Some(avl)
        } else if avl >= vlmax.checked_mul(2)? {
            Some(vlmax)
        } else {
            None
        }
    }

    fn advance_vector_registers(
        &mut self,
        instruction: &RiscvInstruction,
        memory_plan: Option<MemoryAccessPlan>,
        memory_sources: &[MemoryByteVersion],
        site: usize,
        vector_start_was_zero: bool,
    ) {
        let operands = instruction.register_operands();
        let destinations = operands
            .iter()
            .filter(|operand| {
                operand.usage == RuntimeOperandUsage::Destination
                    && operand.register.bank == RegisterBank::Vector
            })
            .map(|operand| operand.register.physical_number)
            .filter(|register| *register < 32)
            .collect::<BTreeSet<_>>();
        if destinations.is_empty() {
            return;
        }

        let scalar_insert = self.vector_scalar_insert_source(instruction);
        let whole_register_result = self
            .modeled_vector_loadback_result(instruction, memory_plan, memory_sources, site)
            .or_else(|| self.modeled_whole_vector_result(instruction, site));
        if whole_register_result.is_none() {
            if let Some((destination, _)) = scalar_insert {
                // `vmv.s.x` has one scalar source and one single-register
                // destination. If its complete old register value or the
                // current configuration is outside the full-register model,
                // invalidate only that destination's whole-register fact;
                // its lane-zero result is handled independently below.
                let index = destination as usize;
                if self.15.whole_register_knowledge[index]
                    != RegisterKnowledge::Uninitialized
                {
                    self.15.whole_register_knowledge[index] =
                        RegisterKnowledge::ArchitecturallyNondeterministic;
                }
                self.15.whole_register_dependencies[index].clear();
            } else {
                // The instruction's destination group or implicit state is
                // not covered by the complete-register subset. Invalidate
                // all vector facts so a widening/EMUL write cannot leave
                // stale provenance in an adjacent vN.
                self.15.invalidate_all();
            }
        }

        let rendered = instruction.to_string();
        let mnemonic = rendered.split_whitespace().next().unwrap_or_default();
        let lane_zero_can_be_updated = self.13.lane_zero_shape_supported
            && self.13.lane_zero_active
            && vector_start_was_zero
            && !rendered.contains("v0.t");
        let mut dependencies = BTreeSet::new();
        for source in operands.iter().filter(|operand| {
            matches!(
                operand.usage,
                RuntimeOperandUsage::Source | RuntimeOperandUsage::MemoryBase
            )
        }) {
            match source.register.bank {
                RegisterBank::Integer => {
                    dependencies.extend(self.1[source.register.physical_number as usize].iter().copied());
                }
                RegisterBank::Vector => {
                    dependencies.extend(
                        self.15.lane_zero_dependencies[source.register.physical_number as usize]
                            .iter()
                            .copied(),
                    );
                }
                RegisterBank::FloatingPoint => {
                    dependencies.extend(
                        self.14.dependencies[source.register.physical_number as usize]
                            .iter()
                            .copied(),
                    );
                }
            }
        }
        if mnemonic.starts_with("vl") && site != usize::MAX {
            dependencies.insert(site);
        }
        if mnemonic == "vmv.s.x" && site != usize::MAX {
            dependencies.insert(site);
        }
        let knowledge = if !lane_zero_can_be_updated {
            RegisterKnowledge::ArchitecturallyNondeterministic
        } else {
            match mnemonic {
                "vmv.v.i" => {
                    let has_immediate = rendered
                        .rsplit(',')
                        .next()
                        .is_some_and(|token| token.trim().parse::<i64>().is_ok());
                    let has_no_register_sources = operands
                        .iter()
                        .all(|operand| operand.usage != RuntimeOperandUsage::Source);
                    if has_immediate && has_no_register_sources {
                        RegisterKnowledge::DeterministicUnknown
                    } else {
                        RegisterKnowledge::ArchitecturallyNondeterministic
                    }
                }
                "vmv.s.x" => {
                    scalar_insert.map_or(
                        RegisterKnowledge::ArchitecturallyNondeterministic,
                        |(_, source)| self.knowledge(source),
                    )
                }
                "vmv.v.x" => {
                    let sources = operands
                        .iter()
                        .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
                        .collect::<Vec<_>>();
                    if sources.len() == 1
                        && sources[0].register.bank == RegisterBank::Integer
                    {
                        self.knowledge(sources[0].register.physical_number)
                    } else {
                        RegisterKnowledge::ArchitecturallyNondeterministic
                    }
                }
                "vfmv.s.f" => {
                    let sources = operands
                        .iter()
                        .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
                        .collect::<Vec<_>>();
                    if sources.len() == 1
                        && sources[0].register.bank == RegisterBank::FloatingPoint
                    {
                        self.floating_register_knowledge(sources[0].register.physical_number)
                    } else {
                        RegisterKnowledge::ArchitecturallyNondeterministic
                    }
                }
                "vfmv.v.f" => {
                    let sources = operands
                        .iter()
                        .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
                        .collect::<Vec<_>>();
                    if self.vector_fp_scalar_transfer_shape_is_supported()
                        && sources.len() == 1
                        && sources[0].register.bank == RegisterBank::FloatingPoint
                    {
                        self.floating_register_knowledge(
                            sources[0].register.physical_number,
                        )
                    } else {
                        RegisterKnowledge::ArchitecturallyNondeterministic
                    }
                }
                "vmv.v.v" => {
                    let sources = operands
                        .iter()
                        .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
                        .collect::<Vec<_>>();
                    if sources.len() == 1
                        && sources[0].register.bank == RegisterBank::Vector
                    {
                        self.vector_register_knowledge(sources[0].register.physical_number)
                    } else {
                        RegisterKnowledge::ArchitecturallyNondeterministic
                    }
                }
                // Keep lane-zero transfer eligibility tied to the same
                // operation/form matrix as the whole-register transfer.
                mnemonic if vector_integer_result_transfer_is_modeled(mnemonic) => {
                    let source_operands = operands
                        .iter()
                        .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
                        .collect::<Vec<_>>();
                    let source_shape_is_supported = match mnemonic.rsplit('.').next() {
                        Some("vv") => {
                            source_operands.len() == 2
                                && source_operands.iter().all(|operand| {
                                    operand.register.bank == RegisterBank::Vector
                                })
                        }
                        Some("vx") => {
                            source_operands.len() == 2
                                && source_operands.iter().filter(|operand| {
                                    operand.register.bank == RegisterBank::Vector
                                }).count() == 1
                                && source_operands.iter().filter(|operand| {
                                    operand.register.bank == RegisterBank::Integer
                                }).count() == 1
                        }
                        Some("vi") => {
                            source_operands.len() == 1
                                && source_operands[0].register.bank == RegisterBank::Vector
                        }
                        _ => false,
                    };
                    let source_knowledge = source_operands
                        .iter()
                        .map(|operand| match operand.register.bank {
                            RegisterBank::Vector => {
                                self.vector_register_knowledge(operand.register.physical_number)
                            }
                            RegisterBank::Integer => {
                                self.knowledge(operand.register.physical_number)
                            }
                            _ => RegisterKnowledge::ArchitecturallyNondeterministic,
                        })
                        .collect::<Vec<_>>();
                    if !source_shape_is_supported || source_knowledge.is_empty() {
                        RegisterKnowledge::ArchitecturallyNondeterministic
                    } else {
                        combine_register_knowledge(&source_knowledge)
                    }
                }
                _ => RegisterKnowledge::ArchitecturallyNondeterministic,
            }
        };

        for register in destinations {
            let index = register as usize;
            self.15.versions[index] = self.15.versions[index].wrapping_add(1);
            self.15.lane_zero_knowledge[index] = knowledge;
            self.15.lane_zero_dependencies[index] = dependencies.clone();
            if let Some((whole_knowledge, whole_dependencies)) = &whole_register_result {
                self.15.whole_register_knowledge[index] = *whole_knowledge;
                self.15.whole_register_dependencies[index] = whole_dependencies.clone();
            } else if scalar_insert.is_some_and(|(destination, _)| destination == register) {
                // The one-register scalar insertion's incomplete full-value
                // fact was invalidated precisely above; retain UNINITIALIZED
                // when old non-lane bits were never established.
            } else {
                self.15.whole_register_knowledge[index] =
                    RegisterKnowledge::ArchitecturallyNondeterministic;
                self.15.whole_register_dependencies[index].clear();
            }
        }
    }

    fn advance_floating_registers(
        &mut self,
        instruction: &RiscvInstruction,
        memory_plan: Option<MemoryAccessPlan>,
        memory_sources: &[MemoryByteVersion],
        site: usize,
        vector_start_was_zero: bool,
        stable_scalar_load: bool,
    ) {
        let operands = instruction.register_operands();
        let destinations = operands
            .iter()
            .filter(|operand| {
                operand.usage == RuntimeOperandUsage::Destination
                    && operand.register.bank == RegisterBank::FloatingPoint
            })
            .map(|operand| operand.register.physical_number)
            .filter(|register| *register < 32)
            .collect::<BTreeSet<_>>();
        if destinations.is_empty() {
            return;
        }

        let text = instruction.to_string();
        let mnemonic = text.split_whitespace().next().unwrap_or_default();
        let scalar_load = matches!(
            mnemonic.split('.').next().unwrap_or(mnemonic),
            "flh" | "flw" | "fld" | "flq"
        );
        let vector_to_fp = mnemonic == "vfmv.f.s";
        let vector_input_knowledge = vector_to_fp
            .then(|| self.vector_inputs_knowledge(instruction, vector_start_was_zero));
        let knowledge = if scalar_load {
            let complete_stable_bytes = memory_plan.is_some_and(|plan| {
                plan.reads
                    && memory_sources.len() == usize::from(plan.width)
                    && memory_sources
                        .iter()
                        .all(|source| {
                            (source.certain || stable_scalar_load) && source.data_deterministic
                        })
            });
            if complete_stable_bytes {
                RegisterKnowledge::DeterministicUnknown
            } else {
                RegisterKnowledge::ArchitecturallyNondeterministic
            }
        } else if mnemonic.starts_with("fli.") {
            RegisterKnowledge::DeterministicUnknown
        } else if let Some(knowledge) = vector_input_knowledge {
            knowledge
        } else if is_deterministic_fp_register_result(instruction, mnemonic) {
            self.floating_inputs_knowledge(instruction)
        } else {
            RegisterKnowledge::ArchitecturallyNondeterministic
        };

        // Carry source provenance through FPR versions so a producer, FP
        // operation, optional memory round trip, and later FP-to-GPR
        // conversion remain connected. This records syntactic dependency
        // origins only; it does not interpret floating-point values.
        let mut dependencies = BTreeSet::new();
        for operand in operands.iter().filter(|operand| {
            matches!(
                operand.usage,
                RuntimeOperandUsage::Source | RuntimeOperandUsage::MemoryBase
            )
        }) {
            match operand.register.bank {
                RegisterBank::Integer => {
                    let register = operand.register.physical_number as usize;
                    dependencies.extend(self.1[register].iter().copied());
                    if let Some(load_site) = self.2[register] {
                        dependencies.insert(load_site);
                    }
                }
                RegisterBank::FloatingPoint => {
                    dependencies.extend(
                        self.14.dependencies[operand.register.physical_number as usize]
                            .iter()
                            .copied(),
                    );
                }
                RegisterBank::Vector => {
                    dependencies.extend(
                        self.15.lane_zero_dependencies[operand.register.physical_number as usize]
                            .iter()
                            .copied(),
                    );
                }
            }
        }
        if memory_plan.is_some_and(|plan| plan.reads) {
            dependencies.extend(memory_sources.iter().filter_map(|source| source.store_site));
            if site != usize::MAX {
                dependencies.insert(site);
            }
        }

        for register in destinations {
            let index = register as usize;
            self.14.versions[index] = self.14.versions[index].wrapping_add(1);
            self.14.knowledge[index] = knowledge;
            self.14.dependencies[index] = dependencies.clone();
        }
    }

    fn complete_vector_memory_access_plan(
        &self,
        instruction: &RiscvInstruction,
    ) -> Option<MemoryAccessPlan> {
        let metadata = instruction.instruction_metadata()?;
        let rendered = instruction.to_string();
        let mut rendered = rendered.split_whitespace();
        let mnemonic = rendered.next()?.to_ascii_lowercase();
        let memories = instruction.memory_operands();
        if memories.len() != 1
            || memories[0].access != RuntimeMemoryAccess::Vector
            || !metadata.touches_vector_registers()
            || metadata.has_control_flow()
            || metadata.reads_csr()
            || metadata.writes_csr()
            || metadata.touches_floating_point()
            || !matches!(mnemonic.as_str(), "vle8.v" | "vse8.v")
            || !self.vector_full_register_shape_is_active()
            || self.13.vlen_bits != Some(128)
            || !matches!(self.13.vtype, CsrValueFact::Constant(0))
            || instruction.to_string().contains("v0.t")
        {
            return None;
        }
        let memory = &memories[0];
        if memory.fixed_base.is_some()
            || memory.index_register.is_some()
            || memory.offset_value.unwrap_or(0) != 0
            || memory.base_register.as_ref().is_none_or(|base| {
                base.register.bank != RegisterBank::Integer
            })
        {
            return None;
        }
        let address = self.memory_address(instruction)?;
        if address.checked_add(16).is_none() {
            return None;
        }
        let operands = instruction.register_operands();
        let vector_sources = operands
            .iter()
            .filter(|operand| {
                operand.usage == RuntimeOperandUsage::Source
                    && operand.register.bank == RegisterBank::Vector
            })
            .collect::<Vec<_>>();
        let vector_destinations = operands
            .iter()
            .filter(|operand| {
                operand.usage == RuntimeOperandUsage::Destination
                    && operand.register.bank == RegisterBank::Vector
            })
            .collect::<Vec<_>>();
        let (reads, writes, vector_data_register) = match mnemonic.as_str() {
            "vse8.v" if vector_sources.len() == 1 && vector_destinations.is_empty() => {
                (false, true, Some(vector_sources[0].register.physical_number))
            }
            "vle8.v" if vector_sources.is_empty() && vector_destinations.len() == 1 => {
                (true, false, None)
            }
            _ => return None,
        };
        Some(MemoryAccessPlan {
            address,
            width: 16,
            reads,
            writes,
            conditional_write: false,
            data_register: None,
            floating_data_register: None,
            vector_memory: true,
            vector_data_register,
            vector_data_register_count: vector_data_register.map(|_| 1),
        })
    }

    fn memory_access_plan(&self, instruction: &RiscvInstruction) -> Option<MemoryAccessPlan> {
        let metadata = instruction.instruction_metadata()?;
        let memory = instruction.memory_operands();
        if memory.len() != 1 {
            return None;
        }
        if memory[0].access == RuntimeMemoryAccess::Vector {
            return self.complete_vector_memory_access_plan(instruction);
        }
        let width = match memory[0].access {
            RuntimeMemoryAccess::Fixed { bytes } => u8::try_from(bytes).ok()?,
            RuntimeMemoryAccess::Vector
            | RuntimeMemoryAccess::CacheBlock
            | RuntimeMemoryAccess::Prefetch => return None,
        };
        let address = self.memory_address(instruction)?;
        // The byte-version map and byte-permission checks use half-open
        // offsets. Reject a footprint that cannot be represented in that
        // domain before `read_memory_sources` or `apply_memory_write` adds
        // per-byte offsets; wrapping here could alias a high byte onto the
        // beginning of the tracked object and manufacture a false source.
        if width == 0 || address.checked_add(u64::from(width)).is_none() {
            return None;
        }
        // Scalar FP loads/stores have an exact byte footprint but may not
        // carry the generic concurrency classification used by integer
        // memory instructions. Preserve their local byte versions so a
        // later FP load can be checked against the exact preceding store.
        if metadata.concurrency_semantics().is_none() {
            let (reads, writes) = match metadata.mnemonic() {
                "flh" | "flw" | "fld" | "flq" => (true, false),
                "fsh" | "fsw" | "fsd" | "fsq" => (false, true),
                _ => return None,
            };
            return Some(MemoryAccessPlan {
                address,
                width,
                reads,
                writes,
                conditional_write: false,
                data_register: None,
                floating_data_register: if writes {
                    instruction
                        .register_operands()
                        .into_iter()
                        .find(|operand| {
                            operand.usage == RuntimeOperandUsage::Source
                                && operand.register.bank == RegisterBank::FloatingPoint
                        })
                        .map(|operand| operand.register.physical_number)
                } else {
                    None
                },
                vector_memory: false,
                vector_data_register: None,
                vector_data_register_count: None,
            });
        }
        let semantics = metadata.concurrency_semantics()?;
        let (reads, writes, conditional_write) = match semantics.class {
            MemoryConcurrencyClass::PlainLoad
            | MemoryConcurrencyClass::AcquireLoad
            | MemoryConcurrencyClass::LoadReserved
            | MemoryConcurrencyClass::ShadowStackLoad
            | MemoryConcurrencyClass::StackFrameLoad
            | MemoryConcurrencyClass::TableJumpRead => (true, false, false),
            MemoryConcurrencyClass::PlainStore
            | MemoryConcurrencyClass::ReleaseStore
            | MemoryConcurrencyClass::ShadowStackStore
            | MemoryConcurrencyClass::StackFrameStore => (false, true, false),
            MemoryConcurrencyClass::AtomicRmw => (true, true, false),
            MemoryConcurrencyClass::CompareAndSwap | MemoryConcurrencyClass::StoreConditional => {
                (true, true, true)
            }
            _ => return None,
        };
        // An AMO's new memory value is a function of the old memory value
        // and rs2, not the rs2 value itself. Keep the per-byte write site but
        // do not mislabel its operand as the stored data source. A CAS write
        // uses the replacement operand; ordinary stores and SC use their
        // data operand (SC is separately marked conditional below).
        let data_name = match semantics.class {
            MemoryConcurrencyClass::AtomicRmw => None,
            MemoryConcurrencyClass::CompareAndSwap => semantics.replacement_operand.as_deref(),
            MemoryConcurrencyClass::PlainStore
            | MemoryConcurrencyClass::ReleaseStore
            | MemoryConcurrencyClass::ShadowStackStore
            | MemoryConcurrencyClass::StackFrameStore
            | MemoryConcurrencyClass::StoreConditional => semantics.data_operand.as_deref(),
            _ => None,
        };
        let data_operand = data_name.and_then(|name| {
            instruction
                .register_operands()
                .into_iter()
                .find(|operand| operand.name == name)
        });
        let data_register = data_operand
            .as_ref()
            .filter(|operand| operand.register.bank == RegisterBank::Integer)
            .map(|operand| operand.register.physical_number);
        let floating_data_register = data_operand
            .as_ref()
            .filter(|operand| operand.register.bank == RegisterBank::FloatingPoint)
            .map(|operand| operand.register.physical_number);
        Some(MemoryAccessPlan {
            address,
            width,
            reads,
            writes,
            conditional_write,
            data_register,
            floating_data_register,
            vector_memory: false,
            vector_data_register: None,
            vector_data_register_count: None,
        })
    }

    fn read_memory_sources(&self, address: u64, width: u8) -> Vec<MemoryByteVersion> {
        (0..width)
            .map(|byte| {
                let offset = address + u64::from(byte);
                self.5.get(&offset).copied().unwrap_or(MemoryByteVersion {
                    byte_offset: offset,
                    store_site: None,
                    store_version: 0,
                    store_byte_index: 0,
                    data_register: None,
                    data_register_version: None,
                    floating_data_register: None,
                    floating_data_register_version: None,
                    vector_data_register: None,
                    vector_data_register_version: None,
                    vector_data_register_count: None,
                    vector_data_knowledge: None,
                    data_deterministic: false,
                    certain: false,
                })
            })
            .collect()
    }

    fn apply_memory_write(
        &mut self,
        plan: Option<MemoryAccessPlan>,
        site: usize,
        data_register: Option<u8>,
        data_register_version: Option<u64>,
        data_deterministic: bool,
    ) {
        let Some(plan) = plan.filter(|plan| plan.writes) else {
            return;
        };
        let data_deterministic = plan
            .floating_data_register
            .map(|register| {
                self.floating_register_knowledge(register)
                    == RegisterKnowledge::DeterministicUnknown
            })
            .or_else(|| {
                plan.vector_data_register.map(|register| {
                    self.vector_full_register_knowledge(register)
                        == RegisterKnowledge::DeterministicUnknown
                })
            })
            .unwrap_or(data_deterministic);
        let vector_data_register_version = plan
            .vector_data_register
            .map(|register| self.15.versions[register as usize]);
        let vector_data_knowledge = plan
            .vector_data_register
            .map(|register| self.vector_full_register_knowledge(register));
        self.6 = self.6.wrapping_add(1);
        let store_version = self.6;
        for byte in 0..plan.width {
            let byte_offset = plan.address + u64::from(byte);
            self.5.insert(
                byte_offset,
                MemoryByteVersion {
                    byte_offset,
                    store_site: (site != usize::MAX).then_some(site),
                    store_version,
                    store_byte_index: byte,
                    data_register,
                    data_register_version,
                    floating_data_register: plan.floating_data_register,
                    floating_data_register_version: plan
                        .floating_data_register
                        .map(|register| self.14.versions[register as usize]),
                    vector_data_register: plan.vector_data_register,
                    vector_data_register_version,
                    vector_data_register_count: plan.vector_data_register_count,
                    vector_data_knowledge,
                    data_deterministic,
                    certain: !plan.conditional_write && !self.8,
                },
            );
        }
    }
}

fn instruction_has_control_flow(instruction: &RiscvInstruction) -> bool {
    match instruction {
        RiscvInstruction::Pseudo(
            PseudoInstruction::Jump { .. }
            | PseudoInstruction::BranchNotZero { .. }
            | PseudoInstruction::JumpRegister { .. }
            | PseudoInstruction::Return
            | PseudoInstruction::Call { .. }
            | PseudoInstruction::Tail { .. }
            | PseudoInstruction::BranchNotEqual { .. }
            | PseudoInstruction::ConditionalBranch { .. },
        ) => true,
        RiscvInstruction::Pseudo(_) => false,
        _ => instruction
            .instruction_metadata()
            .is_some_and(|metadata| metadata.has_control_flow()),
    }
}

fn mnemonic_starts_with_atomic(instruction: &RiscvInstruction) -> bool {
    instruction
        .to_string()
        .split_whitespace()
        .next()
        .is_some_and(|mnemonic| mnemonic.starts_with("amo") || mnemonic.starts_with("lr."))
}
