# riscv-instruction-macros

`riscv-instruction-macros` 是 RISC-V 指令库的过程宏库，负责自动生成指令枚举、实现 trait 和代码生成功能。

## 📋 目录


<!-- @import "[TOC]" {cmd="toc" depthFrom=1 depthTo=6 orderedList=false} -->

<!-- code_chunk_output -->

- [riscv-instruction-macros](#riscv-instruction-macros)
  - [📋 目录](#-目录)
  - [概述](#概述)
  - [核心宏](#核心宏)
    - [1. 指令生成宏](#1-指令生成宏)
      - [`generate_merged_riscv_instructions!`](#generate_merged_riscv_instructions)
      - [`generate_separated_riscv_instructions!`](#generate_separated_riscv_instructions)
    - [2. Derive 宏](#2-derive-宏)
      - [`DeriveInstructionDisplay`](#deriveinstructiondisplay)
      - [`DeriveRandom`](#deriverandom)
      - [`DeriveValidatedValue`](#derivevalidatedvalue)
  - [代码生成架构](#代码生成架构)
    - [显示格式处理](#显示格式处理)

<!-- /code_chunk_output -->




## 概述

`riscv-instruction-macros` 提供了整个指令库的核心自动化功能：

- **指令枚举生成**: 从 JSON 定义自动生成完整的指令类型系统
- **Trait 实现**: 自动为类型实现 `Display`、`Random`、`ValidatedValue` 等 trait
- **代码生成**: 智能分析指令定义并生成优化的 Rust 代码
- **约束处理**: 支持复杂的操作数约束和验证逻辑

## 核心宏

### 1. 指令生成宏

#### `generate_merged_riscv_instructions!`

生成合并模式的指令枚举：

```rust
// 在 lib.rs 中使用
pub mod merged_instructions {
    use crate::generate_assemble_march;
    riscv_instruction_macros::generate_merged_riscv_instructions!(
        "../assets/riscv_instructions.json"
    );
    generate_assemble_march!();
}
```

**功能**：
- 分析指令在 RV32/RV64 间的共享性
- 生成 `SharedInstruction` 和 `SpecificInstruction` 枚举
- 创建所有必要的结构体和实现

#### `generate_separated_riscv_instructions!`

生成分离模式的指令枚举：

```rust
// 在 lib.rs 中使用
pub mod separated_instructions {
    use crate::generate_assemble_march;
    riscv_instruction_macros::generate_separated_riscv_instructions!(
        "../assets/riscv_instructions.json"
    );
    generate_assemble_march!();
}
```

**功能**：
- 为 RV32 和 RV64 生成完全分离的指令集
- 生成 `RV32Instruction` 和 `RV64Instruction` 枚举
- 按扩展组织每个架构的指令

### 2. Derive 宏

#### `DeriveInstructionDisplay`

自动实现 `Display` trait 用于汇编输出：

```rust
use riscv_instruction_macros::DeriveInstructionDisplay;

#[derive(DeriveInstructionDisplay)]
#[asm("add {xd}, {xs1}, {xs2}")]
pub struct ADD {
    pub xd: IntegerRegister,
    pub xs1: IntegerRegister,
    pub xs2: IntegerRegister,
}

// 自动生成的实现：
// impl Display for ADD {
//     fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
//         write!(f, "add {}, {}, {}", self.xd, self.xs1, self.xs2)
//     }
// }
```

**支持的属性**：

1. **`#[asm("format")]`** - 简单格式字符串：
```rust
#[derive(DeriveInstructionDisplay)]
#[asm("lui {xd}, {imm}")]
pub struct LUI {
    pub xd: IntegerRegister,
    pub imm: Immediate<20>,
}
```

2. **`#[asm_code(...)]`** - 复杂代码块：
```rust
#[derive(DeriveInstructionDisplay)]
#[asm_code(
    let offset_part = if self.offset.get() >= 0 {
        format!("{}", self.offset.get())
    } else {
        format!("{}", self.offset.get())
    };
    format!("sw {}, {}({})", self.xs2, offset_part, self.xs1)
)]
pub struct SW {
    pub xs2: IntegerRegister,
    pub xs1: IntegerRegister,
    pub offset: Immediate<12>,
}
```

#### `DeriveRandom`

自动实现 `Random` 和 `RandomInstructionSequence` trait，支持Result风格错误处理：

```rust
use riscv_instruction_macros::DeriveRandom;

#[derive(DeriveRandom)]
pub enum RV32IInstructions {
    ADD(ADD),
    SUB(SUB),
    ADDI(ADDI),
    // ...
}

// 自动生成的实现（最新版本返回 Result）:
// impl Random for RV32IInstructions {
//     type Output = Self;
//     fn random_with_rng<R: rand::Rng>(
//         rng: &mut R,
//         config: &RandomConfig
//     ) -> Result<Self::Output, RandomGenerationError> {
//         match rng.gen_range(0..3) {
//             0 => Ok(RV32IInstructions::ADD(ADD::random_with_rng(rng, config)?)),
//             1 => Ok(RV32IInstructions::SUB(SUB::random_with_rng(rng, config)?)),
//             2 => Ok(RV32IInstructions::ADDI(ADDI::random_with_rng(rng, config)?)),
//             _ => unreachable!(),
//         }
//     }
// }
//
// impl RandomInstructionSequence for RV32IInstructions {
//     type Output = Self;
//     fn random_sequence_with_rng<R: rand::Rng>(
//         rng: &mut R,
//         config: &RandomConfig
//     ) -> Result<InstructionSequence<Self::Output>, RandomGenerationError> {
//         let main_instruction = <Self as Random>::random_with_rng(rng, config)?;
//         // 智能生成前置和后置伪指令
//         // ...
//         Ok(InstructionSequence {
//             pre_instructions: pseudo_instructions,
//             instruction: main_instruction,
//             post_instructions: post_instructions,
//         })
//     }
// }
```

**特性**：
- 支持枚举和结构体
- 返回 `Result<T, RandomGenerationError>` 以支持错误处理
- 自动处理 `RegisterOperandConfig` 约束（智能检测寄存器类型）
- 自动处理 `CsrSelectionConfig` 约束（按特权域过滤CSR）
- 自动处理内存感知立即数的约束
- 支持边界值生成概率控制 (`edge_case_probability`)
- 生成均匀分布的随机选择
- 递归生成嵌套类型
- 同时实现 `RandomInstructionSequence` trait 用于生成内存安全的指令序列
- 自动实现 `NumericOperandMutation` trait 用于数值操作数变换
- 自动实现序列化支持 (需要 `#[derive(Serialize, Deserialize)]`)

**寄存器配置支持**：

`DeriveRandom` 宏能够智能检测寄存器类型并自动应用 `RegisterOperandConfig` 约束：

```rust
// 对于寄存器类型，宏会检测类型名称并应用相应配置
#[derive(DeriveRandom)]
pub struct CustomIntegerRegister(u8);

// 生成的代码会自动检测并应用约束：
// - 类型名包含 "IntegerRegister" → 应用 integer_register_number_range
// - 类型名包含 "FloatingPointRegister" → 应用 floating_point_register_number_range  
// - 类型名包含 "VectorRegister" → 应用 vector_register_number_range
// - 实现了 MemoryAware::is_memory_aware() 返回 true → 应用 memory_offset_immediate_range
```

**内存感知立即数支持**：

```rust
// 对于内存感知的立即数类型，宏会使用 MemoryAccessConfig 中的 memory_offset_immediate_range
impl MemoryAware for MyImmediateType {
    fn is_memory_aware() -> bool { true }
}

// 生成的随机实现会使用配置的立即数范围而不是类型默认范围
```

**RandomInstructionSequence 支持**：

`DeriveRandom` 宏自动为所有类型实现 `RandomInstructionSequence` trait，用于生成内存安全的指令序列：

```rust
// 自动生成的 RandomInstructionSequence 实现
impl RandomInstructionSequence for RV32Instruction {
    type Output = Self;
    
    fn random_sequence_with_rng<R: rand::Rng>(
        rng: &mut R, 
        config: &RandomConfig
    ) -> InstructionSequence<Self::Output> {
        // 1. 生成主指令
        let main_instruction = <Self as Random>::random_with_rng(rng, config);
        
        // 2. 智能分析指令是否需要内存访问设置
        let instruction_str = format!("{}", main_instruction);
        
        // 3. 如果包含内存访问模式（如 "lw x1, 0(x2)"），则生成伪指令
        if memory_access_pattern.is_match(&instruction_str) {
            // 自动生成 LoadImmediate 伪指令来设置基址寄存器
            // 使用 MemoryAccessConfig 中的 memory_base_address_range 配置
        }
        
        // 4. 返回完整的指令序列
        InstructionSequence::with_pseudo_instructions(pseudo_instructions, main_instruction)
    }
}
```

**序列生成特性**：
- **自动内存访问检测**: 通过正则表达式分析指令字符串中的内存访问模式
- **智能伪指令生成**: 为内存访问指令自动生成必要的基址寄存器设置
- **配置感知**: 使用 `MemoryAccessConfig` 中的 `memory_base_address_range` 生成有效的内存地址
- **类型安全**: 返回 `InstructionSequence<T>` 包装类型，确保类型安全
- **前置和后置指令**: 支持 `pre_instructions` 和 `post_instructions`
- **浮点标志线性化**: 根据 `FloatingPointExecutionConfig.fflags_initial_values` 生成
  save/init/atomic-capture+restore 胶囊
- **用途标记**: 为 `LoadImmediate` 伪指令添加 `LoadImmediatePurpose` 标记

**NumericOperandMutation 自动实现**：

`DeriveRandom` 宏自动为所有指令类型实现 `NumericOperandMutation` trait：

```rust
// 自动生成的 NumericOperandMutation 实现
impl NumericOperandMutation for RV32_I_ADDI {
    fn mutate_numeric_operands<R: rand::Rng>(
        &mut self,
        rng: &mut R,
        config: &RandomConfig,
    ) -> bool {
        // 只变换立即数，保持寄存器不变
        if let Ok(new_imm) = Immediate::<12, true>::random_with_rng(rng, config) {
            self.imm = new_imm;
            return true;  // 成功变换
        }
        false  // 变换失败
    }
}

// 对于枚举类型，递归调用成员的方法
impl NumericOperandMutation for RV32IInstructions {
    fn mutate_numeric_operands<R: rand::Rng>(
        &mut self,
        rng: &mut R,
        config: &RandomConfig,
    ) -> bool {
        match self {
            RV32IInstructions::ADD(inst) => inst.mutate_numeric_operands(rng, config),
            RV32IInstructions::ADDI(inst) => inst.mutate_numeric_operands(rng, config),
            // ADD 没有立即数，返回 false
            // ADDI 有立即数，成功变换并返回 true
            _ => false,
        }
    }
}
```

**边界值生成支持**：

```rust
// 生成的随机实现会检查 edge_case_probability
fn random_with_rng<R: rand::Rng>(
    rng: &mut R,
    config: &RandomConfig
) -> Result<Self::Output, RandomGenerationError> {
    let probability = config.edge_case_probability;

    // 根据概率决定是否生成边界值
    if rng.gen::<f64>() < probability {
        // 生成边界值: MIN, MAX, ZERO, MIN+1, MAX-1
        let boundary_values = vec![
            Self::MIN,
            Self::MAX,
            0,
            Self::MIN.saturating_add(1),
            Self::MAX.saturating_sub(1),
        ];
        let value = boundary_values[rng.gen_range(0..boundary_values.len())];
        Self::new(value)
    } else {
        // 生成普通随机值
        let value = rng.gen_range(range_start..=range_end);
        Self::new(value)
    }
}
```

**CSR 配置支持**：

对于 CSR 类型（`WritableCsr` 和 `ReadableCsr`），宏会自动应用 `CsrSelectionConfig` 过滤：

```rust
// 自动生成的 CSR 随机选择实现
impl Random for WritableCsr {
    type Output = Self;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig
    ) -> Result<Self::Output, RandomGenerationError> {
        let csr_selection_config = &config.csr_selection_config;

        // 根据特权域过滤可用的 CSR
        let mut available_csrs = Vec::new();

        if csr_selection_config.machine_csr_operands_enabled {
            available_csrs.extend(&MACHINE_CSRS);  // mstatus, mtvec, etc.
        }
        if csr_selection_config.supervisor_csr_operands_enabled {
            available_csrs.extend(&SUPERVISOR_CSRS);  // sstatus, stvec, etc.
        }
        if csr_selection_config.floating_csr_operands_enabled {
            available_csrs.extend(&FLOATING_CSRS);  // fflags, frm, fcsr
        }
        // ... 其他特权域

        if available_csrs.is_empty() {
            return Err(RandomGenerationError {
                message: "No CSRs available with current configuration".to_string(),
                context: Some(format!("{:?}", csr_selection_config)),
            });
        }

        let index = rng.gen_range(0..available_csrs.len());
        Ok(available_csrs[index].clone())
    }
}
```

**序列化支持**：

当类型同时 derive `Serialize` 和 `Deserialize` 时，所有生成的代码都会包含序列化支持：

```rust
#[derive(Debug, Clone, DeriveRandom, Serialize, Deserialize)]
pub struct RV32_I_ADDI {
    pub imm: Immediate<12, true>,
    pub xs1: IntegerRegister,
    pub xd: IntegerRegister,
}

// 所有字段和类型都支持序列化
// InstructionSequence 也完全可序列化
```

#### `DeriveValidatedValue`

自动实现值验证和约束：

```rust
use riscv_instruction_macros::DeriveValidatedValue;

#[derive(DeriveValidatedValue)]
#[validated(
    min = "0",
    max = "31",
    name = "Integer Register",
    display = "x{}"
)]
pub struct IntegerRegister(u8);

// 自动生成的实现：
// impl ValidatedValue<u8> for IntegerRegister {
//     type Error = String;
//     
//     fn new(value: u8) -> Result<Self, Self::Error> {
//         if value < 0 || value > 31 {
//             return Err(format!("Integer Register value {} out of range 0-31", value));
//         }
//         Ok(IntegerRegister(value))
//     }
//     
//     fn get(&self) -> u8 { self.0 }
//     fn min_value() -> u8 { 0 }
//     fn max_value() -> u8 { 31 }
// }
```

**支持的约束**：

1. **基础范围**：
```rust
#[validated(min = "0", max = "31")]
```

2. **倍数约束**：
```rust
#[validated(min = "0", max = "30", multiple_of = "2")]  // 只允许偶数
```

3. **禁用值**：
```rust
#[validated(min = "0", max = "31", forbidden = "0,1,2")]  // 禁用 0,1,2
```

4. **奇数约束**：
```rust
#[validated(min = "1", max = "31", odd_only = "true")]  // 只允许奇数
```

5. **显示控制**：
```rust
#[validated(skip_display = "true")]  // 跳过 Display 实现
```

6. **自定义显示和名称**：
```rust
#[validated(
    min = "0", 
    max = "31",
    name = "Custom Register",        // 错误消息中使用的名称
    display = "r{}"                  // Display trait 的格式字符串
)]
```

**约束组合示例**：

```rust
// 复杂约束：偶数寄存器，排除 0 和 2，范围 4-30
#[derive(DeriveValidatedValue)]
#[validated(
    min = "4",
    max = "30", 
    multiple_of = "2",
    forbidden = "0,2",
    name = "Even Register",
    display = "r{}"
)]
pub struct EvenRegister(u8);

// 奇数立即数，范围 1-31
#[derive(DeriveValidatedValue)]
#[validated(
    min = "1",
    max = "31",
    odd_only = "true",
    name = "Odd Immediate"
)]
pub struct OddImmediate(i32);
```

## 代码生成架构
pub struct OddImmediate(i32);
```

#### `DeriveValidatedValue`

### 代码生成流程

```
JSON 指令定义
     ↓
解析为 Instruction 结构
     ↓
指令共享性分析
     ↓
生成受限类型定义
     ↓
生成枚举和结构体
     ↓
生成 trait 实现
     ↓
最终 Rust 代码
```

### 关键组件

#### 1. CodeGenerator

核心代码生成器：

```rust
pub struct CodeGenerator {
    instructions: Vec<Instruction>,
}

impl CodeGenerator {
    pub fn new(instructions: Vec<Instruction>) -> Self;
    pub fn generate_instruction_enum(&self) -> TokenStream;
    pub fn generate_separated_instruction_enum(&self) -> TokenStream;
}
```

#### 2. InstructionVariant

指令变体分析：

```rust
#[derive(Debug, Clone)]
pub struct InstructionVariant {
    pub instruction: Instruction,
    pub isa_bases: Vec<ISABase>,
    pub is_shared: bool,
}
```

#### 3. 分析模块 (`analysis.rs`)

- `analyze_instruction_sharing()` - 分析指令共享性
- `generate_all_restricted_type_definitions()` - 生成受限类型
- `process_operand_for_restricted_type_defs()` - 处理操作数约束

#### 4. 枚举生成 (`enums.rs`)

- `generate_instruction_enums()` - 生成指令枚举
- `generate_shared_instructions_enum()` - 生成共享指令枚举
- `generate_main_enum()` - 生成主枚举

#### 5. 结构体生成 (`structs.rs`)

- `generate_instruction_structs()` - 生成指令结构体
- `generate_separated_instruction_structs()` - 生成分离模式结构体

#### 6. 类型处理 (`types.rs`)

- `generate_restricted_register_type_def()` - 生成受限寄存器类型
- `generate_restricted_immediate_type_def()` - 生成受限立即数类型

#### 7. 随机生成 (`random.rs`)

- `impl_random_derive()` - 主入口，同时生成 Random 和 RandomInstructionSequence 实现
- `generate_random_impl()` - 生成智能配置感知的 Random trait 实现  
- `generate_random_sequence_impl()` - 生成 RandomInstructionSequence trait 实现
- **配置检测**: 通过类型名称字符串检测自动应用 RegisterOperandConfig
- **内存访问分析**: 通过正则表达式分析指令格式自动生成伪指令

#### 8. 验证值处理 (`validated_value.rs`)

- `impl_validated_value()` - 生成 ValidatedValue trait 实现
- **约束支持**: `forbidden`, `odd_only`, `skip_display`
- **错误处理**: 支持负数禁用值，更好的错误消息

## 配置系统集成

### RandomConfig 完整支持

`DeriveRandom` 宏完全支持 `RandomConfig` 的所有配置选项：

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RandomConfig {
    pub memory_access_config: MemoryAccessConfig,
    pub register_operand_config: RegisterOperandConfig,
    pub floating_point_execution_config: FloatingPointExecutionConfig,
    pub csr_selection_config: CsrSelectionConfig, // 控制 `csrrw x10, <csr>, x11` 里的 `<csr>`
    pub edge_case_probability: f64,          // 让完整指令更偏向边界操作数的概率
}
```

### RegisterOperandConfig 自动检测

`DeriveRandom` 宏支持智能的 `RegisterOperandConfig` 检测和应用：

```rust
// 宏会分析类型名称并自动应用相应配置
let type_name = stringify!(TypeName);

if type_name.contains("IntegerRegister") {
    // 自动应用 integer_register_number_range 配置
    let (config_min, config_max) = config.register_operand_config.integer_register_number_range;
    let actual_range = (Self::MIN.max(config_min), Self::MAX.min(config_max));
} else if type_name.contains("FloatingPointRegister") {
    // 自动应用 floating_point_register_number_range 配置  
    let (config_min, config_max) = config.register_operand_config.floating_point_register_number_range;
    let actual_range = (Self::MIN.max(config_min), Self::MAX.min(config_max));
} else if type_name.contains("VectorRegister") {
    // 自动应用 vector_register_number_range 配置
    let (config_min, config_max) = config.register_operand_config.vector_register_number_range;
    let actual_range = (Self::MIN.max(config_min), Self::MAX.min(config_max));
}
```

**支持的寄存器类型模式**：
- `*IntegerRegister*` - 任何包含 "IntegerRegister" 的类型名
- `*FloatingPointRegister*` - 任何包含 "FloatingPointRegister" 的类型名  
- `*VectorRegister*` - 任何包含 "VectorRegister" 的类型名

### MemoryAccessConfig 内存感知支持

对于实现了 `MemoryAware` trait 的类型，宏会自动应用内存配置：

```rust
// 检查类型是否为内存感知
if Self::is_memory_aware() {
    let (min_imm, max_imm) = config.memory_access_config.memory_offset_immediate_range;
    let actual_range = (Self::MIN.max(min_imm), Self::MAX.min(max_imm));
}

// MemoryAccessConfig 完整结构
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MemoryAccessConfig {
    pub memory_base_address_range: (u64, u64),          // 前置 `li x8, <addr>` 里 `<addr>` 的范围
    pub memory_offset_immediate_range: (i64, i64),      // `lw x10, 16(x8)` 里 `16` 的范围
    pub memory_base_register_number_range: (u8, u8),    // `lw x10, 16(x8)` 里 `x8` 的编号范围
    pub address_patterns: Vec<MemoryAddressPattern>,
    pub cache_block_size_bytes: Option<u32>,
}
```

### CsrSelectionConfig 特权域过滤

`CsrSelectionConfig` 最好按完整 CSR 指令来理解。
例如在 `csrrw x10, mstatus, x11` 里，它控制的就是 `mstatus` 这个 CSR 槽位。

```rust
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct CsrSelectionConfig {
    pub machine_csr_operands_enabled: bool,               // 允许 `mstatus/mtvec/mepc/...`
    pub supervisor_csr_operands_enabled: bool,            // 允许 `satp/sstatus/stvec/...`
    pub hypervisor_csr_operands_enabled: bool,            // 允许 `hstatus/hgatp/...`
    pub virtual_supervisor_csr_operands_enabled: bool,    // 允许 `vsstatus/vsatp/...`
    pub rnmi_csr_operands_enabled: bool,                  // 允许 `mnstatus/mncause/...`
    pub floating_csr_operands_enabled: bool,              // 允许 `fflags/frm/fcsr`
    pub vector_csr_operands_enabled: bool,                // 允许 `vtype/vl/vstart/...`
    pub debug_csr_operands_enabled: bool,                 // 允许 `dcsr/dpc/dscratch*`
}

// 宏生成的实现会根据配置过滤 CSR
if config.csr_selection_config.machine_csr_operands_enabled {
    available_csrs.extend(MACHINE_CSRS);
}
if config.csr_selection_config.floating_csr_operands_enabled {
    available_csrs.extend(FLOATING_CSRS);
}
// ... 其他域
```

**CSR 分类**:
- **Machine CSRs**: mstatus, mtvec, mepc, mcause, mtval, mip, mie, etc.
- **Supervisor CSRs**: sstatus, stvec, sepc, scause, stval, sip, sie, satp, etc.
- **Hypervisor CSRs**: hstatus, hedeleg, hideleg, hgatp, htval, htinst, etc.
- **Floating CSRs**: fflags, frm, fcsr
- **Vector CSRs**: vstart, vxsat, vxrm, vcsr, vl, vtype, vlenb, etc.
- **Debug CSRs**: dcsr, dpc, dscratch0, dscratch1

### 边界值生成配置

`edge_case_probability` 控制生成边界值的概率：

```rust
// 默认值: 0.2 (20%)
let config = RandomConfig::new();
assert_eq!(config.edge_case_probability, 0.2);

// 生成逻辑
if rng.gen::<f64>() < config.edge_case_probability {
    // 从边界值集合中选择: [MIN, MAX, 0, MIN+1, MAX-1]
    generate_boundary_value()
} else {
    // 生成普通随机值
    rng.gen_range(range)
}
```

**边界值应用范围**:
- 所有立即数类型 (`Immediate`, `UImmediate`)
- 所有寄存器类型的编号
- CSRAddress 值
- 其他数值类型

### 浮点标志捕获配置

`FloatingPointExecutionConfig.fflags_initial_values` 为每条浮点 target 提供明确的 5-bit sticky 初值域：

```rust
// 启用浮点标志捕获
let config = RandomConfig {
    floating_point_execution_config: FloatingPointExecutionConfig {
        fflags_initial_values: vec![0, 1, 2, 4, 8, 16, 31],
        ..FloatingPointExecutionConfig::default()
    },
    ..RandomConfig::new()
};

// static-rm scalar 的胶囊：
// csrrs  x28, fflags, x0       // save ambient
// csrrwi x0,  fflags, initial  // select baseline
// target
// csrrw  x29, fflags, x28      // capture target result and restore ambient
```

空域、`>31`、重复初值或无法从普通可比较整数域临时租到两个未被目标占用的 helper register 会返回错误。
`rm=dyn` scalar 和 vector-FP 还要同时保存 `frm`，因此要求三个互不冲突的临时 helper register。
生成器不会使用 record-only 域，也不会扩大调用者配置的普通寄存器范围。

### 约束优先级

配置约束的应用遵循以下优先级（从高到低）：

1. **类型固有约束** (`ValidatedValue` 的 `min`/`max`)
2. **配置约束** (`RegisterOperandConfig` 或 `MemoryAccessConfig`)  
3. **特殊约束** (`multiple_of`, `odd_only`, `forbidden`)

最终有效范围 = `max(type_min, config_min)` 到 `min(type_max, config_max)`

## 实现细节

### 指令分析算法

```rust
impl CodeGenerator {
    pub fn analyze_instruction_sharing(
        &self,
        instructions: &[Instruction],
    ) -> HashMap<ISAExtension, Vec<InstructionVariant>> {
        let mut analysis = HashMap::new();
        
        for instruction in instructions {
            // 分析指令支持的 ISA 基础
            let mut isa_bases = instruction.isa_bases.clone();
            
            // 判断是否为共享指令
            let is_shared = isa_bases.len() > 1 && 
                isa_bases.contains(&ISABase::RV32) && 
                isa_bases.contains(&ISABase::RV64);
            
            // 处理操作数差异
            if self.has_isa_specific_operands(instruction) {
                // 拆分为架构特定版本
                self.split_instruction_by_isa(instruction, &mut analysis);
            } else {
                // 添加为单一变体
                let variant = InstructionVariant {
                    instruction: instruction.clone(),
                    isa_bases,
                    is_shared,
                };
                
                analysis.entry(instruction.extension)
                    .or_insert_with(Vec::new)
                    .push(variant);
            }
        }
        
        analysis
    }
}
```

### 受限类型生成

```rust
pub fn generate_restricted_register_type_def(
    &self,
    register_semantics: RegisterSemantics,
    operand_name: &str,
    restriction: &OperandRestriction,
    use_memory_register_range: bool,
) -> TokenStream {
    let base_type = register_semantics.plain_runtime_type_name();
    let type_name = self.generate_restricted_register_type_name(
        base_type,
        operand_name,
        restriction,
        use_memory_register_range,
    );
    let display_format = register_semantics.runtime_display_format();
    let type_name_str = register_semantics.runtime_type_label();
    
    let min_val = restriction.min_value.unwrap_or(0);
    let max_val = restriction.max_value.unwrap_or(31);
    
    quote! {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, DeriveValidatedValue, DeriveRandom)]
        #[validated(
            min = #min_val,
            max = #max_val,
            name = #type_name_str,
            display = #display_format
        )]
        pub struct #type_name(u8);
        
        impl MemoryAware for #type_name {
            fn is_memory_aware() -> bool {
                false
            }
        }
    }
}
```

### 随机生成实现

#### 智能配置感知的随机生成

`DeriveRandom` 宏支持智能的配置感知随机生成：

```rust
fn generate_random_impl(&self, data: &DataEnum, name: &Ident) -> TokenStream {
    // 对于 ValidatedValue newtype，生成智能配置检测
    quote! {
        fn random_with_rng<R: rand::Rng>(rng: &mut R, config: &RandomConfig) -> Self::Output {
            // 智能检测类型并应用相应配置
            let (range_start, range_end) = {
                let type_name = stringify!(#name);
                
                // 寄存器类型检测和配置应用
                if type_name.contains("IntegerRegister") {
                    let (config_min, config_max) = config.register_operand_config.integer_register_number_range;
                    let actual_min = Self::MIN.max(config_min as _);
                    let actual_max = Self::MAX.min(config_max as _);
                    (actual_min, actual_max)
                }
                // 内存感知立即数检测
                else if Self::is_memory_aware() {
                    let (min_imm, max_imm) = config.memory_access_config.memory_offset_immediate_range;
                    let actual_min = Self::MIN.max(min_imm as _);
                    let actual_max = Self::MAX.min(max_imm as _);
                    (actual_min, actual_max)
                } else {
                    (Self::MIN, Self::MAX)
                }
            };
            
            // 约束处理：multiple_of, odd_only, forbidden_values
            for _ in 0..MAX_ATTEMPTS {
                let random_value = if let Some(multiple) = Self::MULTIPLE_OF {
                    // 生成倍数值
                    generate_multiple_value(rng, range_start, range_end, multiple)
                } else {
                    rng.gen_range(range_start..=range_end)
                };
                
                // 检查约束
                if Self::ODD_ONLY && random_value % 2 == 0 { continue; }
                if Self::FORBIDDEN.contains(&random_value) { continue; }
                
                if let Ok(validated) = Self::new(random_value) {
                    return validated;
                }
            }
            
            panic!("Failed to generate valid random value after {} attempts", MAX_ATTEMPTS);
        }
    }
}
```

#### RandomInstructionSequence 实现

```rust
fn generate_random_sequence_impl(&self, name: &Ident) -> TokenStream {
    quote! {
        impl RandomInstructionSequence for #name {
            type Output = Self;
            
            fn random_sequence_with_rng<R: rand::Rng>(
                rng: &mut R, 
                config: &RandomConfig
            ) -> InstructionSequence<Self::Output> {
                let main_instruction = <Self as Random>::random_with_rng(rng, config);
                
                // 智能内存访问分析
                let instruction_str = format!("{}", main_instruction);
                let memory_access_pattern = Regex::new(r"\([^)]*\b(sp|x\d+)\b[^)]*\)").unwrap();
                let mut pseudo_instructions = Vec::new();
                
                if memory_access_pattern.is_match(&instruction_str) {
                    // 提取内存访问寄存器并生成设置指令
                    for cap in memory_access_pattern.captures_iter(&instruction_str) {
                        if let Some(reg_match) = cap.get(1) {
                            let reg_name = reg_match.as_str();
                            let (min_val, max_val) = config.memory_access_config.memory_base_address_range;
                            let random_value = rng.gen_range(min_val as i64..=max_val as i64);
                            
                            // 解析寄存器并生成 LoadImmediate 伪指令
                            let reg_num = if reg_name == "sp" { 2 } else { 
                                reg_name[1..].parse::<u8>().unwrap_or(0) 
                            };
                            
                            if let Ok(target_reg) = IntegerRegister::new(reg_num) {
                                pseudo_instructions.push(PseudoInstruction::LoadImmediate {
                                    register: target_reg,
                                    value: random_value,
                                });
                            }
                        }
                    }
                }
                
                InstructionSequence::with_pseudo_instructions(pseudo_instructions, main_instruction)
            }
        }
    }
}
```

### 内存安全指令序列生成

`RandomInstructionSequence` trait 的实现包含智能的内存访问分析：

#### 内存访问模式检测

```rust
// 使用正则表达式检测内存访问模式
let memory_access_pattern = Regex::new(r"\([^)]*\b(sp|x\d+)\b[^)]*\)").unwrap();

// 匹配示例：
// "lw x1, 0(x2)" -> 匹配 "(x2)"
// "c.fsd f9, 16(sp)" -> 匹配 "(sp)"  
// "add x1, x2, x3" -> 不匹配（无内存访问）
```

#### 伪指令生成策略

```rust
if memory_access_pattern.is_match(&instruction_str) {
    for cap in memory_access_pattern.captures_iter(&instruction_str) {
        let reg_name = cap.get(1).unwrap().as_str();
        
        // 从 MemoryAccessConfig 获取有效地址范围
        let (min_val, max_val) = config.memory_access_config.memory_base_address_range;
        let random_value = rng.gen_range(min_val as i64..=max_val as i64);
        
        // 生成 LoadImmediate 伪指令
        pseudo_instructions.push(PseudoInstruction::LoadImmediate {
            register: parse_register(reg_name),
            value: random_value,
        });
    }
}
```

#### 指令序列结构

```rust
pub enum InstructionSequence<T> {
    Single(T),                                    // 单个指令（无内存访问）
    WithPseudoInstructions {                     // 带伪指令的序列
        pseudo_instructions: Vec<PseudoInstruction>,
        main_instruction: T,
    },
}

pub enum PseudoInstruction {
    LoadImmediate { register: IntegerRegister, value: i64 },
    // 可扩展支持其他伪指令类型
}
```

**序列生成优势**：
- **内存安全**: 确保所有内存访问都有有效的基址
- **配置感知**: 使用用户配置的地址范围
- **类型安全**: 保持原始指令类型信息
- **性能友好**: 只对需要的指令生成伪指令
```

### 显示格式处理

```rust
fn process_asm_format(format_str: &str, fields: &[Ident]) -> TokenStream {
    let mut result = format_str.to_string();
    let mut field_refs = Vec::new();
    
    // 查找格式占位符 {field_name}
    for field in fields {
        let field_name = field.to_string();
        let placeholder = format!("{{{}}}", field_name);
        
        if result.contains(&placeholder) {
            result = result.replace(&placeholder, "{}");
            field_refs.push(quote! { self.#field });
        }
    }
    
    quote! {
        write!(f, #result, #(#field_refs),*)
    }
}
```
