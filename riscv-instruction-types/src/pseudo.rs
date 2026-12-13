//! Typed helper instructions used around generated targets.
//!
//! Pseudo-instructions carry explicit XLEN, address, value-purpose and setup
//! semantics. They are validated against [`IsaProfile`] and are serialized as
//! part of [`InstructionSequence`] rather than hidden in string templates.

use rand::seq::IndexedRandom as _;
use serde::{Deserialize, Serialize};

use crate::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum XLenImmediate {
    X32(i32),
    X64(i64),
}

impl XLenImmediate {
    pub const fn xlen(self) -> XLen {
        match self {
            Self::X32(_) => XLen::X32,
            Self::X64(_) => XLen::X64,
        }
    }

    pub const fn as_i64(self) -> i64 {
        match self {
            Self::X32(value) => value as i64,
            Self::X64(value) => value,
        }
    }

    pub fn from_i64_for(profile: IsaProfile, value: i64) -> Result<Self, RandomGenerationError> {
        match profile.xlen {
            XLen::X32 => i32::try_from(value).map(Self::X32).map_err(|_| {
                RandomGenerationError::new(
                    "XLenImmediate",
                    format!("value {value} exceeds RV32 signed range"),
                )
            }),
            XLen::X64 => Ok(Self::X64(value)),
        }
    }

    pub fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig,
    ) -> Result<Self, RandomGenerationError> {
        config.validate()?;
        match config.isa_profile.xlen {
            XLen::X32 => Ok(Self::X32(sample_signed_value(
                rng,
                i64::from(i32::MIN),
                i64::from(i32::MAX),
                32,
                config,
            ) as i32)),
            XLen::X64 => Ok(Self::X64(sample_signed_value(
                rng,
                i64::MIN,
                i64::MAX,
                64,
                config,
            ))),
        }
    }

    pub const fn from_unsigned_bits_for(profile: IsaProfile, value: u64) -> Self {
        match profile.xlen {
            XLen::X32 => Self::X32(value as u32 as i32),
            XLen::X64 => Self::X64(value as i64),
        }
    }

    pub const fn from_address(address: XLenAddress) -> Self {
        match address {
            XLenAddress::X32(value) => Self::X32(value as i32),
            XLenAddress::X64(value) => Self::X64(value as i64),
        }
    }

    pub fn decode_with_context(input: &str, ctx: IsaDecodeContext) -> Result<Self, AsmParseError> {
        let value = parse_asm_i64_literal(input)?;
        match ctx {
            IsaDecodeContext::RV32 => i32::try_from(value).map(Self::X32).map_err(|_| {
                AsmParseError::invalid_operand(
                    "XLenImmediate",
                    format!("literal `{input}` exceeds RV32 signed range"),
                )
            }),
            IsaDecodeContext::RV64 => Ok(Self::X64(value)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum XLenAddress {
    X32(u32),
    X64(u64),
}

impl XLenAddress {
    pub const fn xlen(self) -> XLen {
        match self {
            Self::X32(_) => XLen::X32,
            Self::X64(_) => XLen::X64,
        }
    }

    pub const fn as_u64(self) -> u64 {
        match self {
            Self::X32(value) => value as u64,
            Self::X64(value) => value,
        }
    }

    pub fn from_u64_for(profile: IsaProfile, value: u64) -> Result<Self, RandomGenerationError> {
        match profile.xlen {
            XLen::X32 => u32::try_from(value).map(Self::X32).map_err(|_| {
                RandomGenerationError::new(
                    "XLenAddress",
                    format!("address {value:#x} exceeds RV32 address range"),
                )
            }),
            XLen::X64 => Ok(Self::X64(value)),
        }
    }

    pub fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig,
    ) -> Result<Self, RandomGenerationError> {
        config.validate()?;
        let (min, max) = config.memory_access_config.memory_base_address_range;
        if min > max {
            return Err(RandomGenerationError::new(
                "XLenAddress",
                format!("invalid configured address range {min:#x}..={max:#x}"),
            ));
        }
        let value = if min == max {
            min
        } else if should_prefer_edge_case(rng, config, true) {
            sample_boundary_focused_address(rng, min, max)
        } else {
            rng.random_range(min..=max)
        };
        Self::from_u64_for(config.isa_profile, value)
    }

    pub fn decode_with_context(input: &str, ctx: IsaDecodeContext) -> Result<Self, AsmParseError> {
        let value = parse_asm_u64_literal(input)?;
        match ctx {
            IsaDecodeContext::RV32 => u32::try_from(value).map(Self::X32).map_err(|_| {
                AsmParseError::invalid_operand(
                    "XLenAddress",
                    format!("literal `{input}` exceeds RV32 address range"),
                )
            }),
            IsaDecodeContext::RV64 => Ok(Self::X64(value)),
        }
    }
}

fn sample_boundary_focused_address<R: rand::Rng>(rng: &mut R, min: u64, max: u64) -> u64 {
    const BOUNDARY_SIZES: [u64; 7] = [2, 4, 8, 16, 64, 4096, 2 * 1024 * 1024];
    const RADIUS: u64 = 1;

    let mut candidates = vec![
        min,
        max,
        min.saturating_add(1).min(max),
        max.saturating_sub(1),
    ];
    for boundary in BOUNDARY_SIZES {
        let first = min.div_ceil(boundary).saturating_mul(boundary);
        let last = (max / boundary).saturating_mul(boundary);
        if first > max || last < min || first > last {
            continue;
        }

        let slot_count = (last - first) / boundary;
        let random_aligned =
            first.saturating_add(rng.random_range(0..=slot_count).saturating_mul(boundary));
        for aligned in [first, last, random_aligned] {
            for delta in 0..=RADIUS {
                if let Some(value) = aligned.checked_sub(delta)
                    && value >= min
                {
                    candidates.push(value);
                }
                if let Some(value) = aligned.checked_add(delta)
                    && value <= max
                {
                    candidates.push(value);
                }
            }
        }
    }

    candidates.sort_unstable();
    candidates.dedup();
    *candidates
        .choose(rng)
        .expect("address range always contributes min and max")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PseudoRequirements {
    pub min_flen: Option<FLen>,
}

/// Purpose metadata for `li` pseudo instructions injected ahead of real instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadImmediatePurpose {
    /// Prepare a base address register used by a subsequent memory access.
    BaseAddress,
    /// Prepare the private scratch address used to construct a fixed-format floating-point
    /// source. Harnesses may relocate this purpose per hart independently of target-memory
    /// sharing decisions.
    FloatingPointSourceAddress,
    /// Prepare the private scratch address used to stage one whole physical
    /// vector register. The stride is carried with the pseudo so a harness can
    /// relocate each hart without inferring VLEN from an extension name.
    VectorOperandSourceAddress { hart_stride_bytes: u32 },
    /// Seed the source register value consumed by a CSR write instruction.
    CsrValue,
    /// Seed a generic CSR operand with a typed directed value class. This is
    /// distinct from helper CSR values used by privileged-return capsules.
    CsrOperandValue { pattern: CsrValuePattern },
    /// Seed a CSR immediately before a pure read.  This is separate from a
    /// target write operand: the target itself remains a pure read.
    CsrPureReadSeed { pattern: CsrValuePattern },
    /// Typed boundary between shared architectural-state initialization and
    /// the provider-neutral memory/fence rendezvous that precedes final
    /// per-hart GPR initialization. Harnesses use the metadata to provision
    /// shared rendezvous storage; the no-op `li x0, 0` remains a stable trace
    /// identity and is never replaced by hidden executable instructions.
    MultihartInitializationBoundary { hart_id: u32, hart_count: u32 },
    /// Generic/unspecified `li` usage.
    Generic,
    /// Initialize the private countdown for one finite constrained LR/SC
    /// success capsule. The duplicated budget is checked against the
    /// immediate and lets progress/effect materializers reject hand-written
    /// legacy retry loops that have no numeric witness.
    LrScRetryCounter { retry_budget: u32 },
}

/// RISC-V pseudo instructions for common operations
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PseudoInstruction {
    /// Label definition - label:
    Label {
        name: String,
    },
    /// Save the current GNU assembler option state.
    OptionPush,
    /// Restore the most recently saved GNU assembler option state.
    OptionPop,
    /// Enable compressed-instruction assembly for the following source.
    OptionRvc,
    /// Disable compressed-instruction assembly for the following source.
    OptionNoRvc,
    /// GNU assembler byte-alignment directive used by embedded control-flow tables.
    Align {
        bytes: u32,
    },
    /// GNU assembler zero-fill directive used to position a selected table entry.
    ZeroFill {
        bytes: u32,
    },
    /// XLEN-wide symbolic address stored as table data.
    SymbolAddress {
        symbol: String,
        xlen: XLen,
    },
    /// Load address - la rd, symbol (expands to auipc + addi)
    LoadAddress {
        rd: IntegerRegister,
        address: XLenAddress,
    },
    /// Load immediate - li rd, imm (expands to lui + addi or just addi)
    LoadImmediate {
        rd: IntegerRegister,
        immediate: XLenImmediate,
        purpose: LoadImmediatePurpose,
    },
    /// Load address of label - lla rd, label (expands to auipc + addi)
    LoadLabelAddress {
        rd: IntegerRegister,
        label: String,
    },
    /// Move register - mv rd, rs (expands to addi rd, rs, 0)
    Move {
        rd: IntegerRegister,
        rs: IntegerRegister,
    },
    /// No-op - nop (expands to addi x0, x0, 0)
    Nop,
    /// Jump - j label (expands to jal x0, label)
    Jump {
        label: String,
    },
    /// Branch to a local label while a register is nonzero. Used by bounded execution capsules
    /// whose symbolic helper target is separate from the original typed instruction immediate.
    BranchNotZero {
        rs: IntegerRegister,
        label: String,
    },
    /// Jump register - jr rs (expands to jalr x0, 0(rs))
    JumpRegister {
        rs: IntegerRegister,
    },
    /// Return - ret (expands to jalr x0, 0(ra))
    Return,
    /// Call - call symbol
    Call {
        symbol: String,
    },
    /// Tail call - tail symbol
    Tail {
        symbol: String,
    },
    /// Read fflags CSR into a general-purpose register
    ReadFflags {
        rd: IntegerRegister,
    },
    /// Temporarily switch to the dedicated writable multi-hart synchronization
    /// data section.
    ///
    /// Multi-hart rendezvous objects are shared mutable state, not executable
    /// bytes. Keeping this as a typed directive prevents generators from
    /// embedding those objects in `.text`, where a core may already have
    /// fetched the containing cache line as instructions. New variants stay at
    /// the end of this serde enum so existing bincode discriminants remain
    /// stable for plugin protocol peers built from an older revision.
    #[serde(alias = "PushDataSection")]
    PushSyncDataSection,
    /// Restore the assembler section that was active before
    /// [`PushSyncDataSection`](Self::PushSyncDataSection).
    PopSection,
    /// Strict ABI-neutral progress contract consumed from rendered assembly by
    /// execution-provider adapters.  It is a comment and therefore does not
    /// retire or change comparison ordinals.
    MultihartExecutionProgressBound {
        directive: MultihartExecutionProgressDirective,
    },
    /// Temporarily switch to the writable, executable section used by a
    /// Zcmt jump-vector table.  A table-jump entry is an implicit instruction
    /// fetch, so placing it in the ordinary writable synchronization data
    /// section would make every `cm.jt`/`cm.jalt` target instruction-access
    /// fault on a provider that enforces execute permissions.
    ///
    /// This remains a distinct directive instead of changing
    /// [`PushSyncDataSection`](Self::PushSyncDataSection): the other
    /// multi-hart rendezvous objects are mutable data and must not become
    /// executable merely because a table-jump protocol is enabled.  The
    /// variant is appended to preserve serialized enum discriminants used by
    /// older plugin peers.
    PushJvtSection,
    /// Explicit initialized object bytes; no instruction or relocation.
    /// Appended so existing pseudo enum wire discriminants remain stable.
    LiteralBytes {
        bytes: Vec<u8>,
    },
    /// Symbolic two-source branch for exact one-shot waits.
    BranchNotEqual {
        rs1: IntegerRegister,
        rs2: IntegerRegister,
        label: String,
    },
    OptionNoRelax,
    /// Non-executed assembler reference words for code-version verification.
    /// Canonical typed assembly is checked by the sealed generator; the
    /// existing assembler supplies the binary encoding.
    FragmentCodeArtifact {
        symbol: String,
        instructions: Vec<String>,
    },
    /// One- or two-source conditional branch to a generator-owned local label.
    ///
    /// The paired-fragment validator only admits this for its bounded
    /// `dependent-branch` and forward-only `forward-diamond` shapes, where it
    /// verifies the target ordinal. Appended to preserve serialized enum
    /// discriminants used by older plugin peers.
    ConditionalBranch {
        mnemonic: String,
        rs1: IntegerRegister,
        rs2: Option<IntegerRegister>,
        label: String,
    },
}

impl Random for PseudoInstruction {
    type Output = Self;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        config.validate()?;
        let variant = rng.random_range(0..6);
        match variant {
            0 => Ok(PseudoInstruction::LoadAddress {
                rd: IntegerRegister::random_with_rng(rng, config)?,
                address: XLenAddress::random_with_rng(rng, config)?,
            }),
            1 => Ok(PseudoInstruction::LoadImmediate {
                rd: IntegerRegister::random_with_rng(rng, config)?,
                immediate: XLenImmediate::random_with_rng(rng, config)?,
                purpose: LoadImmediatePurpose::Generic,
            }),
            2 => {
                let record_only = &config
                    .register_operand_config
                    .record_only_integer_register_number_ranges;
                let candidates = record_only.numbers().collect::<Vec<_>>();
                let count = candidates.len();
                let number = candidates[crate::choose_generation_candidate_index(
                    rng,
                    config,
                    count,
                    "pseudo-label-address-register",
                )];
                let rd = IntegerRegister::new(number).map_err(|error| {
                    RandomGenerationError::new(
                        "pseudo label address",
                        format!("invalid record-only destination x{number}: {error}"),
                    )
                })?;
                Ok(PseudoInstruction::LoadLabelAddress {
                    rd,
                    label: String::random_with_rng(rng, config)?,
                })
            }
            3 => Ok(PseudoInstruction::Move {
                rd: IntegerRegister::random_with_rng(rng, config)?,
                rs: IntegerRegister::random_with_rng(rng, config)?,
            }),
            4 => Ok(PseudoInstruction::Jump {
                label: String::random_with_rng(rng, config)?,
            }),
            _ => Ok(PseudoInstruction::Call {
                symbol: String::random_with_rng(rng, config)?,
            }),
        }
    }
}

impl AsmEncode for PseudoInstruction {
    fn encode_asm(&self) -> String {
        match self {
            PseudoInstruction::Label { name } => format!("{}:", name),
            PseudoInstruction::OptionPush => ".option push".to_string(),
            PseudoInstruction::OptionPop => ".option pop".to_string(),
            PseudoInstruction::OptionRvc => ".option rvc".to_string(),
            PseudoInstruction::OptionNoRvc => ".option norvc".to_string(),
            PseudoInstruction::OptionNoRelax => ".option norelax".to_string(),
            PseudoInstruction::BranchNotEqual { rs1, rs2, label } => {
                format!("bne {}, {}, {}", rs1.encode_asm(), rs2.encode_asm(), label)
            }
            PseudoInstruction::ConditionalBranch {
                mnemonic,
                rs1,
                rs2,
                label,
            } => match rs2 {
                Some(rs2) => format!(
                    "{mnemonic} {}, {}, {label}",
                    rs1.encode_asm(),
                    rs2.encode_asm()
                ),
                None => format!("{mnemonic} {}, {label}", rs1.encode_asm()),
            },
            PseudoInstruction::PushSyncDataSection => {
                ".pushsection .data.riscv_fuzz_sync,\"aw\",@progbits".to_string()
            }
            PseudoInstruction::PushJvtSection => {
                ".pushsection .text.riscv_fuzz_jvt,\"axw\",@progbits".to_string()
            }
            PseudoInstruction::FragmentCodeArtifact {
                symbol,
                instructions,
            } => format!(
                ".pushsection .text.riscv_fragment_versions,\"ax\",@progbits\n.option push\n.option norvc\n.option norelax\n.balign 4\n.global {symbol}\n{symbol}:\n{}\n.option pop\n.popsection",
                instructions.join("\n")
            ),
            PseudoInstruction::PopSection => ".popsection".to_string(),
            PseudoInstruction::LiteralBytes { bytes } => format!(
                ".byte {}",
                bytes
                    .iter()
                    .map(|byte| byte.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            PseudoInstruction::MultihartExecutionProgressBound { directive } => {
                directive.encode_comment()
            }
            PseudoInstruction::Align { bytes } => format!(".balign {bytes}"),
            PseudoInstruction::ZeroFill { bytes } => format!(".zero {bytes}"),
            PseudoInstruction::SymbolAddress { symbol, xlen } => match xlen {
                XLen::X32 => format!(".word {symbol}"),
                XLen::X64 => format!(".dword {symbol}"),
            },
            PseudoInstruction::LoadAddress { rd, address } => {
                format!("la {}, 0x{:x}", rd.encode_asm(), address.as_u64())
            }
            PseudoInstruction::LoadImmediate { rd, immediate, .. } => {
                format!("li {}, {}", rd.encode_asm(), immediate.as_i64())
            }
            PseudoInstruction::LoadLabelAddress { rd, label } => {
                format!("lla {}, {}", rd.encode_asm(), label)
            }
            PseudoInstruction::Move { rd, rs } => {
                format!("mv {}, {}", rd.encode_asm(), rs.encode_asm())
            }
            PseudoInstruction::Nop => "nop".to_string(),
            PseudoInstruction::Jump { label } => format!("j {}", label),
            PseudoInstruction::BranchNotZero { rs, label } => {
                format!("bnez {}, {}", rs.encode_asm(), label)
            }
            PseudoInstruction::JumpRegister { rs } => format!("jr {}", rs.encode_asm()),
            PseudoInstruction::Return => "ret".to_string(),
            PseudoInstruction::Call { symbol } => format!("call {}", symbol),
            PseudoInstruction::Tail { symbol } => format!("tail {}", symbol),
            PseudoInstruction::ReadFflags { rd } => format!("frflags {}", rd.encode_asm()),
        }
    }
}

impl RuntimeOperandAccess for PseudoInstruction {
    fn register_operands(&self) -> Vec<RuntimeRegisterOperand> {
        match self {
            Self::LoadAddress { rd, .. }
            | Self::LoadImmediate { rd, .. }
            | Self::LoadLabelAddress { rd, .. }
            | Self::ReadFflags { rd } => vec![RuntimeRegisterOperand {
                name: "rd",
                usage: RuntimeOperandUsage::Destination,
                role: RuntimeRegisterRole::Plain,
                register: runtime_register(*rd),
            }],
            Self::Move { rd, rs } => vec![
                RuntimeRegisterOperand {
                    name: "rd",
                    usage: RuntimeOperandUsage::Destination,
                    role: RuntimeRegisterRole::Plain,
                    register: runtime_register(*rd),
                },
                RuntimeRegisterOperand {
                    name: "rs",
                    usage: RuntimeOperandUsage::Source,
                    role: RuntimeRegisterRole::Plain,
                    register: runtime_register(*rs),
                },
            ],
            Self::JumpRegister { rs } => vec![RuntimeRegisterOperand {
                name: "rs",
                usage: RuntimeOperandUsage::Source,
                role: RuntimeRegisterRole::Plain,
                register: runtime_register(*rs),
            }],
            Self::BranchNotZero { rs, .. } => vec![RuntimeRegisterOperand {
                name: "rs",
                usage: RuntimeOperandUsage::Source,
                role: RuntimeRegisterRole::Plain,
                register: runtime_register(*rs),
            }],
            Self::BranchNotEqual { rs1, rs2, .. } => vec![
                RuntimeRegisterOperand {
                    name: "rs1",
                    usage: RuntimeOperandUsage::Source,
                    role: RuntimeRegisterRole::Plain,
                    register: runtime_register(*rs1),
                },
                RuntimeRegisterOperand {
                    name: "rs2",
                    usage: RuntimeOperandUsage::Source,
                    role: RuntimeRegisterRole::Plain,
                    register: runtime_register(*rs2),
                },
            ],
            Self::ConditionalBranch { rs1, rs2, .. } => {
                let mut operands = vec![RuntimeRegisterOperand {
                    name: "rs1",
                    usage: RuntimeOperandUsage::Source,
                    role: RuntimeRegisterRole::Plain,
                    register: runtime_register(*rs1),
                }];
                if let Some(rs2) = rs2 {
                    operands.push(RuntimeRegisterOperand {
                        name: "rs2",
                        usage: RuntimeOperandUsage::Source,
                        role: RuntimeRegisterRole::Plain,
                        register: runtime_register(*rs2),
                    });
                }
                operands
            }
            Self::Label { .. }
            | Self::OptionNoRelax
            | Self::OptionPush
            | Self::OptionPop
            | Self::OptionRvc
            | Self::OptionNoRvc
            | Self::PushSyncDataSection
            | Self::PushJvtSection
            | Self::PopSection
            | Self::MultihartExecutionProgressBound { .. }
            | Self::Align { .. }
            | Self::ZeroFill { .. }
            | Self::SymbolAddress { .. }
            | Self::LiteralBytes { .. }
            | Self::FragmentCodeArtifact { .. }
            | Self::Nop
            | Self::Jump { .. }
            | Self::Return
            | Self::Call { .. }
            | Self::Tail { .. } => Vec::new(),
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
            (Self::Move { rd, .. }, "rd") => {
                set_register_from_runtime_assignment(rd, operand_name, register)
            }
            (Self::BranchNotEqual { rs1, .. }, "rs1") => {
                set_register_from_runtime_assignment(rs1, operand_name, register)
            }
            (Self::BranchNotEqual { rs2, .. }, "rs2") => {
                set_register_from_runtime_assignment(rs2, operand_name, register)
            }
            (Self::ConditionalBranch { rs1, .. }, "rs1") => {
                set_register_from_runtime_assignment(rs1, operand_name, register)
            }
            (Self::ConditionalBranch { rs2: Some(rs2), .. }, "rs2") => {
                set_register_from_runtime_assignment(rs2, operand_name, register)
            }
            (Self::Move { rs, .. }, "rs")
            | (Self::JumpRegister { rs }, "rs")
            | (Self::BranchNotZero { rs, .. }, "rs") => {
                set_register_from_runtime_assignment(rs, operand_name, register)
            }
            _ => Err(OperandAccessError::missing_register_operand(operand_name)),
        }
    }
}

impl MemoryAccessInstruction for PseudoInstruction {
    fn offset_operand_value(&self) -> Option<i64> {
        None
    }
}

impl NumericOperandMutation for PseudoInstruction {
    fn mutate_numeric_operands<R: rand::Rng>(
        &mut self,
        rng: &mut R,
        _config: &RandomConfig,
    ) -> bool {
        match self {
            Self::LoadAddress { address, .. } => {
                if let Ok(next) = XLenAddress::random_with_rng(rng, _config) {
                    *address = next;
                    true
                } else {
                    false
                }
            }
            Self::LoadImmediate { immediate, .. } => {
                if let Ok(next) = XLenImmediate::random_with_rng(rng, _config) {
                    *immediate = next;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
}

impl InstructionSequenceHints for PseudoInstruction {}

impl InstructionSequenceItem for PseudoInstruction {
    fn as_pseudo_instruction(&self) -> Option<&PseudoInstruction> {
        Some(self)
    }

    fn as_pseudo_instruction_mut(&mut self) -> Option<&mut PseudoInstruction> {
        Some(self)
    }
}

impl PseudoInstruction {
    pub fn requirements(&self) -> PseudoRequirements {
        match self {
            Self::ReadFflags { .. } => PseudoRequirements {
                min_flen: Some(FLen::F32),
            },
            _ => PseudoRequirements::default(),
        }
    }

    pub fn validate_for_profile(&self, profile: IsaProfile) -> Result<(), RandomGenerationError> {
        match self {
            Self::LoadAddress { address, .. } => {
                if address.xlen() != profile.xlen {
                    return Err(RandomGenerationError::new(
                        "PseudoInstruction",
                        format!(
                            "address payload requires {:?} but profile is {:?}",
                            address.xlen(),
                            profile.xlen
                        ),
                    ));
                }
            }
            Self::LoadImmediate { immediate, .. } => {
                if immediate.xlen() != profile.xlen {
                    return Err(RandomGenerationError::new(
                        "PseudoInstruction",
                        format!(
                            "immediate payload requires {:?} but profile is {:?}",
                            immediate.xlen(),
                            profile.xlen
                        ),
                    ));
                }
            }
            Self::SymbolAddress { xlen, .. } => {
                if *xlen != profile.xlen {
                    return Err(RandomGenerationError::new(
                        "PseudoInstruction",
                        format!(
                            "symbol address requires {:?} but profile is {:?}",
                            xlen, profile.xlen
                        ),
                    ));
                }
            }
            Self::MultihartExecutionProgressBound { directive } => {
                if directive.xlen != profile.xlen {
                    return Err(RandomGenerationError::new(
                        "PseudoInstruction",
                        format!(
                            "execution progress directive requires {:?} but profile is {:?}",
                            directive.xlen, profile.xlen
                        ),
                    ));
                }
                directive
                    .validate()
                    .map_err(|error| RandomGenerationError::new("PseudoInstruction", error))?;
            }
            _ => {}
        }

        if let Some(min_flen) = self.requirements().min_flen {
            if !profile.supports_flen(min_flen) {
                return Err(RandomGenerationError::new(
                    "PseudoInstruction",
                    format!("pseudo instruction requires FLEN >= {}", min_flen.bits()),
                ));
            }
        }

        Ok(())
    }
}

fn parse_known_pseudo_instruction(
    trimmed: &str,
    ctx: IsaDecodeContext,
) -> Result<Option<PseudoInstruction>, AsmParseError> {
    if trimmed.starts_with("# RISCV_FUZZ_EXECUTION_PROGRESS_BOUND") {
        let directive = trimmed
            .parse::<MultihartExecutionProgressDirective>()
            .map_err(|error| AsmParseError::invalid_operand("PseudoInstruction", error))?;
        return Ok(Some(PseudoInstruction::MultihartExecutionProgressBound {
            directive,
        }));
    }
    let is_label = trimmed.ends_with(':')
        && !trimmed[..trimmed.len() - 1]
            .chars()
            .any(|ch| ch.is_ascii_whitespace());
    if is_label {
        return Ok(Some(PseudoInstruction::Label {
            name: trimmed[..trimmed.len() - 1].to_string(),
        }));
    }

    if trimmed.starts_with(".pushsection .text.riscv_fragment_versions,") {
        let lines: Vec<_> = trimmed.lines().collect();
        if lines.len() >= 11
            && lines[0] == ".pushsection .text.riscv_fragment_versions,\"ax\",@progbits"
            && lines[1..5]
                == [
                    ".option push",
                    ".option norvc",
                    ".option norelax",
                    ".balign 4",
                ]
            && lines[lines.len() - 2..] == [".option pop", ".popsection"]
        {
            if let Some(symbol) = lines[5].strip_prefix(".global ") {
                if !symbol.is_empty()
                    && symbol
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && lines[6] == format!("{symbol}:")
                {
                    return Ok(Some(PseudoInstruction::FragmentCodeArtifact {
                        symbol: symbol.into(),
                        instructions: lines[7..lines.len() - 2]
                            .iter()
                            .map(|s| (*s).into())
                            .collect(),
                    }));
                }
            }
        }
        return Err(AsmParseError::invalid_operand(
            "PseudoInstruction",
            "invalid fragment code artifact",
        ));
    }
    let assembler_option = match trimmed {
        ".option push" => Some(PseudoInstruction::OptionPush),
        ".option pop" => Some(PseudoInstruction::OptionPop),
        ".option rvc" => Some(PseudoInstruction::OptionRvc),
        ".option norvc" => Some(PseudoInstruction::OptionNoRvc),
        ".option norelax" => Some(PseudoInstruction::OptionNoRelax),
        ".pushsection .data.riscv_fuzz_sync,\"aw\",@progbits" => {
            Some(PseudoInstruction::PushSyncDataSection)
        }
        ".pushsection .text.riscv_fuzz_jvt,\"axw\",@progbits" => {
            Some(PseudoInstruction::PushJvtSection)
        }
        ".popsection" => Some(PseudoInstruction::PopSection),
        _ => None,
    };
    if assembler_option.is_some() {
        return Ok(assembler_option);
    }

    if let Some(values) = trimmed.strip_prefix(".byte ") {
        let bytes = values
            .split(',')
            .map(|value| {
                let value = value.trim();
                let parsed = if let Some(hex) = value.strip_prefix("0x") {
                    u8::from_str_radix(hex, 16)
                } else {
                    value.parse::<u8>()
                };
                parsed.map_err(|_| {
                    AsmParseError::invalid_operand(
                        "PseudoInstruction",
                        format!("invalid literal byte `{value}`"),
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if bytes.is_empty() || bytes.len() > 4096 {
            return Err(AsmParseError::invalid_operand(
                "PseudoInstruction",
                "literal byte directive must contain 1..=4096 bytes",
            ));
        }
        return Ok(Some(PseudoInstruction::LiteralBytes { bytes }));
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", ".balign {bytes}", trimmed) {
        let text = captures.remove("bytes").expect("capture exists");
        let bytes = text.parse::<u32>().map_err(|_| {
            AsmParseError::invalid_operand(
                "PseudoInstruction",
                format!("invalid alignment `{text}`"),
            )
        })?;
        if bytes == 0 || !bytes.is_power_of_two() {
            return Err(AsmParseError::invalid_operand(
                "PseudoInstruction",
                format!("alignment `{bytes}` must be a nonzero power of two"),
            ));
        }
        return Ok(Some(PseudoInstruction::Align { bytes }));
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", ".zero {bytes}", trimmed) {
        let text = captures.remove("bytes").expect("capture exists");
        let bytes = text.parse::<u32>().map_err(|_| {
            AsmParseError::invalid_operand(
                "PseudoInstruction",
                format!("invalid zero-fill size `{text}`"),
            )
        })?;
        return Ok(Some(PseudoInstruction::ZeroFill { bytes }));
    }

    for (directive, xlen) in [(".word", XLen::X32), (".dword", XLen::X64)] {
        if let Some(symbol) = trimmed.strip_prefix(directive).map(str::trim)
            && !symbol.is_empty()
            && !symbol.chars().any(char::is_whitespace)
        {
            return Ok(Some(PseudoInstruction::SymbolAddress {
                symbol: symbol.to_string(),
                xlen,
            }));
        }
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "la {rd}, {address}", trimmed)
    {
        let rd = IntegerRegister::decode_asm(&captures.remove("rd").expect("capture exists"))?;
        let address = XLenAddress::decode_with_context(
            &captures.remove("address").expect("capture exists"),
            ctx,
        )?;
        return Ok(Some(PseudoInstruction::LoadAddress { rd, address }));
    }

    if let Ok(mut captures) =
        parse_asm_pattern("PseudoInstruction", "li {rd}, {immediate}", trimmed)
    {
        let rd = IntegerRegister::decode_asm(&captures.remove("rd").expect("capture exists"))?;
        let immediate = XLenImmediate::decode_with_context(
            &captures.remove("immediate").expect("capture exists"),
            ctx,
        )?;
        return Ok(Some(PseudoInstruction::LoadImmediate {
            rd,
            immediate,
            purpose: LoadImmediatePurpose::Generic,
        }));
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "lla {rd}, {label}", trimmed) {
        let rd = IntegerRegister::decode_asm(&captures.remove("rd").expect("capture exists"))?;
        let label = captures.remove("label").expect("capture exists");
        return Ok(Some(PseudoInstruction::LoadLabelAddress { rd, label }));
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "mv {rd}, {rs}", trimmed) {
        let rd = IntegerRegister::decode_asm(&captures.remove("rd").expect("capture exists"))?;
        let rs = IntegerRegister::decode_asm(&captures.remove("rs").expect("capture exists"))?;
        return Ok(Some(PseudoInstruction::Move { rd, rs }));
    }

    if trimmed == "nop" {
        return Ok(Some(PseudoInstruction::Nop));
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "j {label}", trimmed) {
        let label = captures.remove("label").expect("capture exists");
        return Ok(Some(PseudoInstruction::Jump { label }));
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "bnez {rs}, {label}", trimmed)
    {
        let rs = IntegerRegister::decode_asm(&captures.remove("rs").expect("capture exists"))?;
        let label = captures.remove("label").expect("capture exists");
        return Ok(Some(PseudoInstruction::BranchNotZero { rs, label }));
    }

    // Conditional-branch mnemonics are admitted against the checked-in
    // instruction catalog by the sealed fragment validator. This parser only
    // recognizes the two safe local-label operand shapes so compressed and
    // future catalogued conditions need no hand-maintained mnemonic list.
    let fields = trimmed.split(',').map(str::trim).collect::<Vec<_>>();
    if matches!(fields.len(), 2 | 3) {
        let mut head = fields[0].split_whitespace();
        let mnemonic = head.next().unwrap_or_default();
        let first_register = head.next();
        let label = fields.last().copied().unwrap_or_default();
        if (mnemonic.starts_with("b") || mnemonic.starts_with("c.b"))
            && first_register.is_some()
            && head.next().is_none()
            && label.starts_with(".L")
            && label.chars().all(|character| {
                character == '.' || character == '_' || character.is_ascii_alphanumeric()
            })
        {
            let rs1 = IntegerRegister::decode_asm(first_register.unwrap())?;
            let rs2 = if fields.len() == 3 {
                Some(IntegerRegister::decode_asm(fields[1])?)
            } else {
                None
            };
            return Ok(Some(PseudoInstruction::ConditionalBranch {
                mnemonic: mnemonic.to_string(),
                rs1,
                rs2,
                label: label.to_string(),
            }));
        }
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "jr {rs}", trimmed) {
        let rs = IntegerRegister::decode_asm(&captures.remove("rs").expect("capture exists"))?;
        return Ok(Some(PseudoInstruction::JumpRegister { rs }));
    }

    if trimmed == "ret" {
        return Ok(Some(PseudoInstruction::Return));
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "call {symbol}", trimmed) {
        let symbol = captures.remove("symbol").expect("capture exists");
        return Ok(Some(PseudoInstruction::Call { symbol }));
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "tail {symbol}", trimmed) {
        let symbol = captures.remove("symbol").expect("capture exists");
        return Ok(Some(PseudoInstruction::Tail { symbol }));
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "frflags {rd}", trimmed) {
        let rd = IntegerRegister::decode_asm(&captures.remove("rd").expect("capture exists"))?;
        return Ok(Some(PseudoInstruction::ReadFflags { rd }));
    }

    if let Ok(mut captures) =
        parse_asm_pattern("PseudoInstruction", "csrrs {rd}, fflags, x0", trimmed)
    {
        let rd = IntegerRegister::decode_asm(&captures.remove("rd").expect("capture exists"))?;
        return Ok(Some(PseudoInstruction::ReadFflags { rd }));
    }

    Ok(None)
}

impl AsmDecode for PseudoInstruction {
    fn decode_asm(_input: &str) -> Result<Self, AsmParseError> {
        Err(AsmParseError::invalid_instruction(
            "PseudoInstruction",
            "XLEN-sensitive pseudo instructions require decode_asm_with_context(...) instead of decode_asm()",
        ))
    }
}

impl AsmDecodeWithContext for PseudoInstruction {
    fn decode_asm_with_context(input: &str, ctx: IsaDecodeContext) -> Result<Self, AsmParseError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(AsmParseError::empty_input("PseudoInstruction"));
        }

        if let Some(pseudo) = parse_known_pseudo_instruction(trimmed, ctx)? {
            return Ok(pseudo);
        }

        Err(AsmParseError::invalid_instruction(
            "PseudoInstruction",
            format!("unsupported pseudo instruction `{trimmed}`"),
        ))
    }
}

impl PseudoInstruction {
    pub fn validate_asm_decode_context(
        &self,
        ctx: IsaDecodeContext,
    ) -> Result<(), RandomGenerationError> {
        let expected_xlen = match ctx {
            IsaDecodeContext::RV32 => XLen::X32,
            IsaDecodeContext::RV64 => XLen::X64,
        };

        match self {
            Self::LoadAddress { address, .. } if address.xlen() != expected_xlen => {
                Err(RandomGenerationError::new(
                    "PseudoInstruction",
                    format!(
                        "address payload requires {:?} but decode context is {:?}",
                        address.xlen(),
                        expected_xlen
                    ),
                ))
            }
            Self::LoadImmediate { immediate, .. } if immediate.xlen() != expected_xlen => {
                Err(RandomGenerationError::new(
                    "PseudoInstruction",
                    format!(
                        "immediate payload requires {:?} but decode context is {:?}",
                        immediate.xlen(),
                        expected_xlen
                    ),
                ))
            }
            Self::SymbolAddress { xlen, .. } if *xlen != expected_xlen => {
                Err(RandomGenerationError::new(
                    "PseudoInstruction",
                    format!(
                        "symbol address requires {:?} but decode context is {:?}",
                        xlen, expected_xlen
                    ),
                ))
            }
            Self::MultihartExecutionProgressBound { directive }
                if directive.xlen != expected_xlen =>
            {
                Err(RandomGenerationError::new(
                    "PseudoInstruction",
                    format!(
                        "execution progress directive requires {:?} but decode context is {:?}",
                        directive.xlen, expected_xlen
                    ),
                ))
            }
            _ => Ok(()),
        }
    }
}

impl std::fmt::Display for PseudoInstruction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.encode_asm())
    }
}

impl std::str::FromStr for PseudoInstruction {
    type Err = AsmParseError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::decode_asm(s)
    }
}

