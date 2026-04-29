use serde::{Deserialize, Serialize};

use crate::*;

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
    /// Label definition - label:
    Label { name: String },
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
    /// Move register - mv rd, rs (expands to addi rd, rs, 0)
    Move {
        rd: IntegerRegister,
        rs: IntegerRegister,
    },
    /// No-op - nop (expands to addi x0, x0, 0)
    Nop,
    /// Jump - j label (expands to jal x0, label)
    Jump { label: String },
    /// Jump register - jr rs (expands to jalr x0, 0(rs))
    JumpRegister { rs: IntegerRegister },
    /// Return - ret (expands to jalr x0, 0(ra))
    Return,
    /// Call - call symbol
    Call { symbol: String },
    /// Tail call - tail symbol
    Tail { symbol: String },
    /// Read fflags CSR into a general-purpose register
    ReadFflags { rd: IntegerRegister },
}

impl Random for PseudoInstruction {
    type Output = Self;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        let variant = rng.random_range(0..6);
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
            2 => Ok(PseudoInstruction::LoadLabelAddress {
                rd: IntegerRegister::random_with_rng(rng, config)?,
                label: String::random_with_rng(rng, config)?,
            }),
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
            PseudoInstruction::LoadAddress { rd, address } => {
                format!("la {}, 0x{:x}", rd.encode_asm(), address)
            }
            PseudoInstruction::LoadImmediate { rd, immediate, .. } => {
                format!("li {}, {}", rd.encode_asm(), immediate)
            }
            PseudoInstruction::LoadLabelAddress { rd, label } => {
                format!("lla {}, {}", rd.encode_asm(), label)
            }
            PseudoInstruction::Move { rd, rs } => {
                format!("mv {}, {}", rd.encode_asm(), rs.encode_asm())
            }
            PseudoInstruction::Nop => "nop".to_string(),
            PseudoInstruction::Jump { label } => format!("j {}", label),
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
            Self::Label { .. }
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
            (Self::Move { rs, .. }, "rs") | (Self::JumpRegister { rs }, "rs") => {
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
                *address = rng.random::<u64>() & 0xFFFFFFFF;
                true
            }
            Self::LoadImmediate { immediate, .. } => {
                *immediate = rng.random::<i32>() as i64;
                true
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

fn parse_known_pseudo_instruction(
    trimmed: &str,
) -> Result<Option<PseudoInstruction>, AsmParseError> {
    let is_label = trimmed.ends_with(':')
        && !trimmed[..trimmed.len() - 1]
            .chars()
            .any(|ch| ch.is_ascii_whitespace());
    if is_label {
        return Ok(Some(PseudoInstruction::Label {
            name: trimmed[..trimmed.len() - 1].to_string(),
        }));
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "la {rd}, {address}", trimmed)
    {
        let rd =
            IntegerRegister::decode_asm(&captures.remove("rd").expect("capture exists"))?;
        let address = parse_asm_u64_literal(&captures.remove("address").expect("capture exists"))?;
        return Ok(Some(PseudoInstruction::LoadAddress { rd, address }));
    }

    if let Ok(mut captures) =
        parse_asm_pattern("PseudoInstruction", "li {rd}, {immediate}", trimmed)
    {
        let rd =
            IntegerRegister::decode_asm(&captures.remove("rd").expect("capture exists"))?;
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
            IntegerRegister::decode_asm(&captures.remove("rd").expect("capture exists"))?;
        let label = captures.remove("label").expect("capture exists");
        return Ok(Some(PseudoInstruction::LoadLabelAddress { rd, label }));
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "mv {rd}, {rs}", trimmed) {
        let rd =
            IntegerRegister::decode_asm(&captures.remove("rd").expect("capture exists"))?;
        let rs =
            IntegerRegister::decode_asm(&captures.remove("rs").expect("capture exists"))?;
        return Ok(Some(PseudoInstruction::Move { rd, rs }));
    }

    if trimmed == "nop" {
        return Ok(Some(PseudoInstruction::Nop));
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "j {label}", trimmed) {
        let label = captures.remove("label").expect("capture exists");
        return Ok(Some(PseudoInstruction::Jump { label }));
    }

    if let Ok(mut captures) = parse_asm_pattern("PseudoInstruction", "jr {rs}", trimmed) {
        let rs =
            IntegerRegister::decode_asm(&captures.remove("rs").expect("capture exists"))?;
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
        let rd =
            IntegerRegister::decode_asm(&captures.remove("rd").expect("capture exists"))?;
        return Ok(Some(PseudoInstruction::ReadFflags { rd }));
    }

    if let Ok(mut captures) =
        parse_asm_pattern("PseudoInstruction", "csrrs {rd}, fflags, x0", trimmed)
    {
        let rd =
            IntegerRegister::decode_asm(&captures.remove("rd").expect("capture exists"))?;
        return Ok(Some(PseudoInstruction::ReadFflags { rd }));
    }

    Ok(None)
}

impl AsmDecode for PseudoInstruction {
    fn decode_asm(input: &str) -> Result<Self, AsmParseError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(AsmParseError::empty_input("PseudoInstruction"));
        }

        if let Some(pseudo) = parse_known_pseudo_instruction(trimmed)? {
            return Ok(pseudo);
        }

        Err(AsmParseError::invalid_instruction(
            "PseudoInstruction",
            format!("unsupported pseudo instruction `{trimmed}`"),
        ))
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
