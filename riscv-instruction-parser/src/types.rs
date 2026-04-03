use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fmt::Display};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ISAExtension(String);

impl ISAExtension {
    pub fn new<S: Into<String>>(value: S) -> Self {
        Self(value.into())
    }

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
pub enum ISABase {
    RV32,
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
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ISAModule {
    pub base: ISABase,
    pub extension: ISAExtension,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum OperandType {
    // 寄存器类型
    IntegerRegister,
    SavedIntegerRegister,
    FloatingPointRegister,
    VectorRegister,
    // 数值类型
    SignedInteger,
    UnsignedInteger,
    ShiftAmount,
    CompressedSignedImmediate,
    CompressedUnsignedImmediate,
    LinearBranchImmediate,
    LinearCompressedBranchImmediate,
    LinearJalrImmediate,
    VectorSignedImmediate,
    VectorUnsignedImmediate,
    FloatImmediate16,
    FloatImmediate32,
    FloatImmediate64,
    FloatImmediate128,
    // 特殊格式化的类型
    CSRAddress,
    RoundMode,
    FenceMode,
    FliConstant,
    SavedRegListWithStackAdj,
    NotEqualCompressedSavedIntegerRegisterPair,
}

impl Display for OperandType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OperandType::IntegerRegister => write!(f, "Integer Register"),
            OperandType::SavedIntegerRegister => write!(f, "Saved Integer Register"),
            OperandType::FloatingPointRegister => write!(f, "Floating Point Register"),
            OperandType::VectorRegister => write!(f, "Vector Register"),
            OperandType::SignedInteger => write!(f, "Signed Integer"),
            OperandType::UnsignedInteger => write!(f, "Unsigned Integer"),
            OperandType::ShiftAmount => write!(f, "Shift Amount"),
            OperandType::CompressedSignedImmediate => write!(f, "Compressed Signed Immediate"),
            OperandType::CompressedUnsignedImmediate => write!(f, "Compressed Unsigned Immediate"),
            OperandType::LinearBranchImmediate => write!(f, "Linear Branch Immediate"),
            OperandType::LinearCompressedBranchImmediate => {
                write!(f, "Linear Compressed Branch Immediate")
            }
            OperandType::LinearJalrImmediate => write!(f, "Linear JALR Immediate"),
            OperandType::VectorSignedImmediate => write!(f, "Vector Signed Immediate"),
            OperandType::VectorUnsignedImmediate => write!(f, "Vector Unsigned Immediate"),
            OperandType::FloatImmediate16 => write!(f, "Float16 Immediate"),
            OperandType::FloatImmediate32 => write!(f, "Float32 Immediate"),
            OperandType::FloatImmediate64 => write!(f, "Float64 Immediate"),
            OperandType::FloatImmediate128 => write!(f, "Float128 Immediate"),
            OperandType::CSRAddress => write!(f, "CSR Address"),
            OperandType::RoundMode => write!(f, "Round Mode"),
            OperandType::FenceMode => write!(f, "Fence Mode"),
            OperandType::FliConstant => write!(f, "FLI Constant"),
            OperandType::SavedRegListWithStackAdj => write!(f, "Saved Reg List With Stack Adj"),
            OperandType::NotEqualCompressedSavedIntegerRegisterPair => {
                write!(f, "Not Equal Compressed Saved Integer Register Pair")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Operand {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operand_type: Option<OperandType>,
    pub bit_lengths: HashMap<ISABase, u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restrictions: Option<OperandRestriction>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct OperandRestriction {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multiple_of: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_max: Option<(i64, i64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forbidden_values: Vec<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub odd_only: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instruction {
    pub name: String,
    pub extension: ISAExtension,
    pub isa_bases: Vec<ISABase>,
    pub operands: Vec<Operand>,
    pub assembly_syntax: AssemblySyntax,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_access: Option<MemoryAddressInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AssemblySyntax {
    Format(String),
    RustCode(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct MemoryAddressInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_register_operand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_register_fixed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_operand: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Description {
    String(String),
    Structured(Vec<DescriptionItem>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DescriptionItem {
    pub id: Option<String>,
    pub normative: Option<bool>,
    pub text: String,
}

// YAML parsing structures for RISC-V instruction definitions
#[derive(Debug, Clone, Serialize, Deserialize)]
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
    pub access: Option<Access>,
    #[serde(rename = "data_independent_timing")]
    pub data_independent_timing: Option<bool>,
    #[serde(rename = "operation()")]
    pub operation: Option<String>,
    #[serde(rename = "sail()")]
    pub sail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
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
            // 检查是否有"match"字段 - 这表示Simple格式
            if map.contains_key(&Value::String("match".to_string())) {
                // 这是Simple格式
                let match_pattern = map
                    .get(&Value::String("match".to_string()))
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| D::Error::custom("Missing or invalid 'match' field"))?
                    .to_string();

                let variables = map
                    .get(&Value::String("variables".to_string()))
                    .map(|v| serde_yaml::from_value(v.clone()))
                    .transpose()
                    .map_err(|e| D::Error::custom(format!("Invalid variables: {}", e)))?;

                return Ok(Encoding::Simple {
                    match_pattern,
                    variables,
                });
            }

            // 检查是否有RV32或RV64字段 - 这表示PerISA格式
            if map.contains_key(&Value::String("RV32".to_string()))
                || map.contains_key(&Value::String("RV64".to_string()))
            {
                // 这是PerISA格式
                let rv32 = map
                    .get(&Value::String("RV32".to_string()))
                    .map(|v| serde_yaml::from_value(v.clone()))
                    .transpose()
                    .map_err(|e| D::Error::custom(format!("Invalid RV32: {}", e)))?;

                let rv64 = map
                    .get(&Value::String("RV64".to_string()))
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
pub struct SimpleEncoding {
    #[serde(rename = "match")]
    pub match_pattern: String,
    #[serde(default)]
    pub variables: Option<Vec<Variable>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
pub struct Access {
    pub s: Option<String>,  // supervisor
    pub u: Option<String>,  // user
    pub vs: Option<String>, // virtual supervisor
    pub vu: Option<String>, // virtual user
}

// 移除 impl Vec<Instruction> 块

// 添加独立的保存函数
pub fn save_instructions_to_json<P: AsRef<std::path::Path>>(
    instructions: &[Instruction],
    output_path: P,
) -> Result<(), Box<dyn std::error::Error>> {
    let json = serde_json::to_string_pretty(instructions)?;
    std::fs::write(output_path, json)?;
    Ok(())
}

pub fn save_instructions_to_yaml<P: AsRef<std::path::Path>>(
    instructions: &[Instruction],
    output_path: P,
) -> Result<(), Box<dyn std::error::Error>> {
    let yaml = serde_yaml::to_string(instructions)?;
    std::fs::write(output_path, yaml)?;
    Ok(())
}
