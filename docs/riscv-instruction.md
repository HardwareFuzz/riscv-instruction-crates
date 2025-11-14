# riscv-instruction

`riscv-instruction` 是 RISC-V 指令库的主要用户接口，提供了完整的 RISC-V 指令枚举和相关功能。

## 📋 目录


<!-- @import "[TOC]" {cmd="toc" depthFrom=1 depthTo=6 orderedList=false} -->

<!-- code_chunk_output -->

- [riscv-instruction](#riscv-instruction)
  - [📋 目录](#-目录)
  - [概述](#概述)
  - [安装](#安装)
  - [核心概念](#核心概念)
    - [指令类型层次](#指令类型层次)
    - [操作数类型](#操作数类型)
  - [指令组织模式](#指令组织模式)
    - [1. 合并模式 (`merged_instructions`)](#1-合并模式-merged_instructions)
    - [2. 分离模式 (`separated_instructions`)](#2-分离模式-separated_instructions)
  - [基础使用](#基础使用)
    - [创建指令](#创建指令)
      - [1. 使用合并模式](#1-使用合并模式)
      - [2. 使用分离模式](#2-使用分离模式)
    - [指令信息提取](#指令信息提取)
  - [随机指令生成](#随机指令生成)
    - [基础随机生成](#基础随机生成)
    - [种子控制的随机生成](#种子控制的随机生成)
  - [配置系统](#配置系统)
    - [寄存器配置](#寄存器配置)
    - [内存配置](#内存配置)
  - [指令序列生成](#指令序列生成)
  - [汇编器兼容性测试](#汇编器兼容性测试)
    - [运行测试](#运行测试)
    - [测试原理](#测试原理)
    - [测试配置](#测试配置)
    - [错误分析](#错误分析)
  - [示例程序](#示例程序)
    - [基础示例](#基础示例)
    - [随机生成示例](#随机生成示例)
    - [配置功能示例](#配置功能示例)
    - [运行示例](#运行示例)

<!-- /code_chunk_output -->



## 概述

`riscv-instruction` 是整个项目的核心库，它通过过程宏自动从指令定义文件生成所有的 RISC-V 指令类型和实现。该库的特点是：

- **类型安全**: 所有指令和操作数都有严格的类型检查
- **自动生成**: 通过宏从 JSON 定义文件自动生成代码
- **双重组织**: 提供合并和分离两种指令组织方式
- **随机生成**: 内置强大的随机指令生成功能
- **汇编输出**: 支持标准 RISC-V 汇编语法输出

## 安装

在您的 `Cargo.toml` 中添加：

```toml
[dependencies]
riscv-instruction = { git = "https://github.com/canxin121/riscv-instruction-crates" }
```

## 核心概念

### 指令类型层次

本库中的指令类型按照以下层次组织：

```
RiscvInstruction (顶层枚举)
├── Shared (共享指令) / RV32 (RV32指令) / RV64 (RV64指令)
│   ├── Extension (扩展类型，如 I, M, F, D, C 等)
│   │   ├── InstructionVariant (具体指令变体，如 ADD, SUB 等)
│   │   │   └── OperandStruct (操作数结构，包含寄存器和立即数)
```

### 操作数类型

- **寄存器类型**: `IntegerRegister`, `FloatingPointRegister`, `VectorRegister` 等
- **立即数类型**: `Immediate<N>`, `SignedImmediate<N>`, `UImmediate<N>` 等
- **特殊类型**: CSR 地址、舍入模式、Fence 模式等

## 指令组织模式

### 1. 合并模式 (`merged_instructions`)

合并模式将指令按照在 RV32/RV64 间的共享性组织：

```rust
use riscv_instruction::merged_instructions::*;

// 顶层枚举
enum RiscvInstruction {
    Shared(SharedInstruction),      // 跨架构共享的指令
    Specific(SpecificInstruction),  // 特定架构的指令
}

// 共享指令按扩展组织
enum SharedInstruction {
    I(ISharedInstructions),         // 基础整数指令
    M(MSharedInstructions),         // 乘除指令
    F(FSharedInstructions),         // 单精度浮点指令
    // ... 其他扩展
}

// 特定指令按架构组织
enum SpecificInstruction {
    RV32(RV32SpecificInstruction),
    RV64(RV64SpecificInstruction),
}
```

**适用场景**：
- 需要统一处理不同架构的指令
- 关注指令的架构兼容性
- 编写跨架构的代码生成工具

### 2. 分离模式 (`separated_instructions`)

分离模式将指令完全按架构分离：

```rust
use riscv_instruction::separated_instructions::*;

// 顶层枚举
enum RiscvInstruction {
    RV32(RV32Instruction),
    RV64(RV64Instruction),
}

// 每个架构包含完整的扩展集合
enum RV32Instruction {
    I(RV32IInstructions),
    M(RV32MInstructions),
    F(RV32FInstructions),
    // ... 所有适用于 RV32 的扩展
}

enum RV64Instruction {
    I(RV64IInstructions),
    M(RV64MInstructions),
    F(RV64FInstructions),
    // ... 所有适用于 RV64 的扩展
}
```

**适用场景**：
- 专注于特定架构的代码生成
- 需要架构特定的优化
- 模拟器和汇编器实现

## 基础使用

### 创建指令

#### 1. 使用合并模式

```rust
use riscv_instruction::merged_instructions::*;

fn create_instructions() -> Result<(), Box<dyn std::error::Error>> {
    // 创建寄存器
    let xd = IntegerRegister::new(1)?;
    let xs1 = IntegerRegister::new(2)?;
    let xs2 = IntegerRegister::new(3)?;

    // 创建共享指令 (ADD)
    let add_inst = RiscvInstruction::Shared(
        SharedInstruction::I(ISharedInstructions::ADD(
            I_Shared_ADD { xs2, xs1, xd }
        ))
    );
    println!("{}", add_inst); // 输出: add x1, x2, x3

    // 创建 RV64 特有指令 (ADDW)
    let addw_inst = RiscvInstruction::Specific(
        SpecificInstruction::RV64(RV64SpecificInstruction::I(
            RV64ISpecificInstructions::ADDW(RV64_I_ADDW { xs2, xs1, xd })
        ))
    );
    println!("{}", addw_inst); // 输出: addw x1, x2, x3

    Ok(())
}
```

#### 2. 使用分离模式

```rust
use riscv_instruction::separated_instructions::*;

fn create_rv32_instructions() -> Result<(), Box<dyn std::error::Error>> {
    let xd = IntegerRegister::new(5)?;
    let xs1 = IntegerRegister::new(6)?;
    let imm12 = riscv_instruction_types::Immediate::<12>::new(200)?;

    // 创建 RV32I ADDI 指令
    let addi_inst = RiscvInstruction::RV32(
        RV32Instruction::I(RV32IInstructions::ADDI(
            RV32_I_ADDI { imm: imm12, xs1, xd }
        ))
    );
    println!("{}", addi_inst); // 输出: addi x5, x6, 200

    Ok(())
}
```

### 指令信息提取

```rust
use riscv_instruction::merged_instructions::*;

fn analyze_instruction(inst: &RiscvInstruction) {
    match inst {
        RiscvInstruction::Shared(shared) => {
            println!("这是一个共享指令");
            match shared {
                SharedInstruction::I(_) => println!("属于基础整数扩展"),
                SharedInstruction::M(_) => println!("属于乘除扩展"),
                SharedInstruction::F(_) => println!("属于单精度浮点扩展"),
                // ... 其他匹配
                _ => {}
            }
        }
        RiscvInstruction::Specific(specific) => {
            match specific {
                SpecificInstruction::RV32(_) => println!("RV32 特有指令"),
                SpecificInstruction::RV64(_) => println!("RV64 特有指令"),
            }
        }
    }
}
```

### 扩展指令数量

无论使用合并模式还是分离模式，都可以通过 `RV32Extensions` / `RV64Extensions` 上的 `instruction_count()` 方法，快速获知某个扩展在对应 ISA 基础上包含多少条指令（自动统计共享指令和架构特定指令）。

```rust
use riscv_instruction::merged_instructions::*;

fn print_extension_stats() {
    println!(
        "RV32I 提供 {} 条指令",
        RV32Extensions::I.instruction_count()
    );
    println!(
        "RV64V 提供 {} 条指令",
        RV64Extensions::V.instruction_count()
    );
}
```

该方法为 `const fn`，可在编译期常量环境中使用，便于构建统计面板、测试断言或生成报告。

### 内存访问指令偏移

对带有 `memory_access` 元信息的指令结构体，以及围绕它们构建的枚举（`SharedInstruction`、`SpecificInstruction`、`RiscvInstruction` 等），宏都会自动实现 `MemoryAccessInstruction` trait。可以在运行时获取对应偏移操作数的实际值，无需关心字段名字。

```rust
use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::{Immediate, MemoryAccessInstruction};

fn dump_lw_offset() -> Result<(), Box<dyn std::error::Error>> {
    let xd = IntegerRegister::new(1)?;
    let base = riscv_instruction_types::BaseAddressRegister::new(8)?;
    let offset = Immediate::<12, true>::new(32)?;
    let lw = RV32_I_LW { imm: offset, xs1: base, xd };

    if let Some(value) = lw.offset_operand_value() {
        println!("lw offset (struct) = {}", value);
    }

    let lw_enum = RiscvInstruction::RV32(RV32Instruction::I(RV32IInstructions::LW(lw.clone())));
    if let Some(value) = lw_enum.offset_operand_value() {
        println!("lw offset (enum) = {}", value);
    }

    Ok(())
}
```

- 如果指令未声明 `offset_operand`，该方法会返回 `None`。
- 偏移值统一转换为 `i64`，便于后续计算或显示。

## 随机指令生成

### 基础随机生成

```rust
use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::{RandomConfig, RandomInstructionSequence};

fn generate_random_instructions() {
    let mut rng = rand::rng();
    let config = RandomConfig::new();

    // 生成随机 RV32 指令序列
    let rv32_inst_sequence = RV32Instruction::random_sequence_with_rng(&mut rng, &config);
    println!("Random RV32 Sequence: {}", rv32_inst_sequence);

    // 生成随机 RV64 指令序列
    let rv64_inst_sequence = RV64Instruction::random_sequence_with_rng(&mut rng, &config);
    println!("Random RV64 Sequence: {}", rv64_inst_sequence);

    // 生成特定扩展的随机指令序列
    let m_inst_sequence = RV64MInstructions::random_sequence_with_rng(&mut rng, &config);
    println!("Random RV64M Sequence: {}", m_inst_sequence);
}
```

### 种子控制的随机生成

```rust
use rand::{SeedableRng, rngs::StdRng};
use riscv_instruction_types::RandomInstructionSequence;

fn reproducible_random_generation() {
    let seed = 42u64;
    let mut rng = StdRng::seed_from_u64(seed);
    let config = RandomConfig::new();

    // 每次运行都会生成相同的指令序列
    for i in 0..5 {
        let inst_sequence = RV32Instruction::random_sequence_with_rng(&mut rng, &config);
        println!("Instruction Sequence {}: {}", i, inst_sequence);
    }
}
```

## 配置系统

### 寄存器配置

```rust
use riscv_instruction_types::*;

fn register_constraints_example() {
    // 创建寄存器约束配置
    let register_config = RegisterConfig::new()
        .with_integer_register_range(8, 15)        // 限制整数寄存器 x8-x15
        .with_floating_point_register_range(0, 7)  // 限制浮点寄存器 f0-f7
        .with_vector_register_range(16, 31);       // 限制向量寄存器 v16-v31

    let config = RandomConfig::new().with_register_config(register_config);

    let mut rng = rand::rng();

    // 生成的寄存器将遵循配置约束
    for _ in 0..5 {
        let int_reg = IntegerRegister::random_with_rng(&mut rng, &config);
        let fp_reg = FloatingPointRegister::random_with_rng(&mut rng, &config);
        println!("Generated: {} {}", int_reg, fp_reg);
        // 输出的寄存器编号将在指定范围内
    }
}
```

### 内存配置

```rust
use riscv_instruction_types::*;

fn memory_constraints_example() {
    // 配置内存访问参数
    let mem_config = MemConfig::new()
        .with_register_ranges(0x10000, 0x20000)   // 基址寄存器值范围
        .with_immediate_ranges(-512, 511);        // 偏移量范围

    let config = RandomConfig::new().with_mem_config(mem_config);

    let mut rng = rand::rng();

    // 生成内存访问指令序列时将使用配置的地址范围
    let load_inst_sequence = RV32IInstructions::random_sequence_with_rng(&mut rng, &config);
    println!("Load instruction sequence: {}", load_inst_sequence);
}
```

## 指令序列生成

指令序列生成可以创建包含前置设置指令的完整可执行序列：

```rust
use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::{RandomConfig, RandomInstructionSequence, MemConfig};

fn instruction_sequence_example() {
    let mut rng = rand::rng();
    
    // 配置内存范围
    let config = RandomConfig::new().with_mem_config(
        MemConfig::new()
            .with_register_ranges(0x10000, 0x20000)
            .with_immediate_ranges(-512, 511)
    );

    // 生成 RV32 指令序列
    let rv32_sequence = RV32Instruction::random_sequence_with_rng(&mut rng, &config);
    println!("RV32 Instruction Sequence:");
    println!("{}", rv32_sequence);

    // 生成 RV64 指令序列  
    let rv64_sequence = RV64Instruction::random_sequence_with_rng(&mut rng, &config);
    println!("RV64 Instruction Sequence:");
    println!("{}", rv64_sequence);
}
```

**序列生成的特点**：
- 自动生成设置基址寄存器的指令
- 自动生成设置立即数的指令
- 确保目标指令的操作数有效
- 生成可直接执行的指令序列

## 汇编器兼容性测试

本库包含全面的汇编器兼容性测试，验证生成的指令与 GNU RISC-V 工具链的兼容性。

### 运行测试

```bash
cd riscv-instruction
cargo test --release -- --show-output
```

### 测试原理

1. **大量随机生成**: 对每个扩展生成 10,000+ 随机指令
2. **汇编文件创建**: 将指令输出为标准汇编文件
3. **工具链验证**: 使用 `riscv64-unknown-elf-as` 汇编验证
4. **错误日志**: 失败的测试会生成详细的错误日志

### 测试配置

测试使用精确的 `-march` 参数：

```rust
// 示例：RV32I + Zba 扩展测试
let march = "rv32i_zba";
let assembly_file = "test_rv32i_zba.S";

// 汇编命令
riscv64-unknown-elf-as -march=rv32i_zba test_rv32i_zba.S -o test.o
```

### 错误分析

失败的测试会在 `error_logs/` 目录生成：
- 错误的汇编文件 (`.S`)
- 详细的错误信息 (`.txt`)
- 失败的指令列表

## 示例程序

### 基础示例

- [`merged_usage.rs`](../riscv-instruction/examples/merged_usage.rs) - 合并模式基本使用
- [`separated_usage.rs`](../riscv-instruction/examples/separated_usage.rs) - 分离模式基本使用

### 随机生成示例

- [`random_merged_example.rs`](../riscv-instruction/examples/random_merged_example.rs) - 合并模式随机生成
- [`random_separated_example.rs`](../riscv-instruction/examples/random_separated_example.rs) - 分离模式随机生成
- [`random_sequence_example.rs`](../riscv-instruction/examples/random_sequence_example.rs) - 指令序列生成

### 配置功能示例

- [`test_register_config.rs`](../riscv-instruction/examples/test_register_config.rs) - 寄存器配置约束
- [`test_restricted_registers.rs`](../riscv-instruction/examples/test_restricted_registers.rs) - 自定义受限寄存器
- [`test_special_registers.rs`](../riscv-instruction/examples/test_special_registers.rs) - 特殊寄存器类型

### 运行示例

```bash
# 基础使用
cargo run --example merged_usage
cargo run --example separated_usage

# 随机生成
cargo run --example random_merged_example
cargo run --example random_sequence_example

# 配置功能
cargo run --example test_register_config
cargo run --example test_restricted_registers
```