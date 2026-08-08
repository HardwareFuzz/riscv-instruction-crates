//! Typed construction boundary for generated instructions.
//!
//! Callers select a catalog-backed instruction spec and provide operands as
//! typed values.  Canonical assembly is an internal bridge to the generated
//! enum decoder; it is never returned as the authoritative representation.

use riscv_instruction_types::{
    AsmDecodeWithContext, AsmEncode, FenceMode, IntegerRegister, IsaDecodeContext,
};
use serde::{Deserialize, Serialize};

use crate::{RiscvInstruction, march_util::lookup_instruction_metadata};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionSpecId {
    mnemonic: String,
}

impl InstructionSpecId {
    pub fn new(mnemonic: impl Into<String>) -> Result<Self, TypedInstructionBuildError> {
        let mnemonic = mnemonic.into().to_ascii_lowercase();
        if lookup_instruction_metadata(&mnemonic).is_none() {
            return Err(TypedInstructionBuildError::UnknownInstruction { mnemonic });
        }
        Ok(Self { mnemonic })
    }

    pub fn mnemonic(&self) -> &str {
        &self.mnemonic
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TypedOperandValue {
    IntegerRegister(IntegerRegister),
    SignedImmediate(i64),
    UnsignedImmediate(u64),
    Memory { offset: i64, base: IntegerRegister },
    IndirectMemory { base: IntegerRegister },
    FenceMode(FenceMode),
}

impl TypedOperandValue {
    fn encode(&self) -> String {
        match self {
            Self::IntegerRegister(register) => register.encode_asm(),
            Self::SignedImmediate(value) => value.to_string(),
            Self::UnsignedImmediate(value) => value.to_string(),
            Self::Memory { offset, base } => format!("{offset}({})", base.encode_asm()),
            Self::IndirectMemory { base } => format!("({})", base.encode_asm()),
            Self::FenceMode(mode) => mode.encode_asm(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypedOperandMap {
    operands: Vec<TypedOperandValue>,
}

impl TypedOperandMap {
    pub fn positional(operands: impl IntoIterator<Item = TypedOperandValue>) -> Self {
        Self {
            operands: operands.into_iter().collect(),
        }
    }

    pub fn operands(&self) -> &[TypedOperandValue] {
        &self.operands
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedInstructionBuildError {
    UnknownInstruction { mnemonic: String },
    OperandValidation { mnemonic: String, detail: String },
}

impl std::fmt::Display for TypedInstructionBuildError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownInstruction { mnemonic } => {
                write!(formatter, "unknown catalog instruction `{mnemonic}`")
            }
            Self::OperandValidation { mnemonic, detail } => {
                write!(
                    formatter,
                    "invalid typed operands for `{mnemonic}`: {detail}"
                )
            }
        }
    }
}

impl std::error::Error for TypedInstructionBuildError {}

pub fn build_instruction(
    spec: &InstructionSpecId,
    operands: &TypedOperandMap,
    context: IsaDecodeContext,
) -> Result<RiscvInstruction, TypedInstructionBuildError> {
    let mut assembly = spec.mnemonic().to_string();
    if !operands.operands.is_empty() {
        assembly.push(' ');
        assembly.push_str(
            &operands
                .operands
                .iter()
                .map(TypedOperandValue::encode)
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    RiscvInstruction::decode_asm_with_context(&assembly, context).map_err(|error| {
        TypedInstructionBuildError::OperandValidation {
            mnemonic: spec.mnemonic().to_string(),
            detail: error.to_string(),
        }
    })
}
