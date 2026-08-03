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
    - [CSR 配置](#csr-配置)
    - [边界值测试配置](#边界值测试配置)
    - [错误处理](#错误处理)
  - [指令序列生成](#指令序列生成)
    - [基础序列生成](#基础序列生成)
    - [浮点标志捕获](#浮点标志捕获)
    - [伪指令的用途标记](#伪指令的用途标记)
  - [序列化支持](#序列化支持)
    - [基础序列化](#基础序列化)
    - [配置的序列化](#配置的序列化)
    - [应用场景](#应用场景)
  - [数值操作数变换](#数值操作数变换)
    - [基础变换](#基础变换)
    - [批量变换](#批量变换)
    - [应用场景](#应用场景-1)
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

最好直接按完整指令理解 `RegisterOperandConfig`：

- 在 `add x10, x11, x12` 中，它控制 `x10/x11/x12`
- 在 `lw x10, 16(x8)` 中，它控制目标寄存器 `x10`
- 在 `fadd.s f0, f1, f2` 中，它控制 `f0/f1/f2`

它不控制访存专用的基址寄存器包装类型，因此不负责 `lw x10, 16(x8)` 里的 `x8`。

默认整数角色为：memory base `x5..x6`、record-only `x7`、普通可比较 operand/helper `x8..x31`。
record-only 与普通整数范围或 memory-base 范围重叠会直接配置失败；普通 operand 与 memory base 只有在
压缩 load/store 等编码约束确实要求时才允许显式重叠。

```rust
use riscv_instruction_types::*;

fn register_constraints_example() {
    // 创建寄存器约束配置
    let register_operand_config = RegisterOperandConfig {
        integer_register_number_range: (8, 15),        // 例如限制 `add x10, x11, x12` 里的 `x10/x11/x12`
        record_only_integer_register_number_range: (20, 20), // 只记录、不比较的动态结果
        floating_point_register_number_range: (0, 7),  // 例如限制 `fadd.s f0, f1, f2` 里的 `f0/f1/f2`
        vector_register_number_range: (16, 31),        // 例如限制 `vadd.vv v8, v9, v10` 里的 `v8/v9/v10`
    };

    let config = RandomConfig {
        register_operand_config,
        ..RandomConfig::new()
    };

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

围绕完整访存指令 `lw x10, 16(x8)` 来看：

- `memory_base_address_range` 控制前置 `li x8, <addr>` 里的 `<addr>`
- `memory_offset_immediate_range` 控制 `16`
- `memory_base_register_number_range` 控制 `x8`

目标寄存器 `x10` 仍然由 `register_operand_config` 控制。

```rust
use riscv_instruction_types::*;

fn memory_constraints_example() {
    // 按 `lw x10, 16(x8)` 这条完整指令来理解各个字段
    let memory_access_config = MemoryAccessConfig {
        memory_base_address_range: (0x10000, 0x20000),     // 控制前置 `li x8, <addr>` 里的 `<addr>`
        memory_offset_immediate_range: (-512, 511),        // 控制 `lw x10, 16(x8)` 里的 `16`
        memory_base_register_number_range: (8, 15),        // 控制 `lw x10, 16(x8)` 里的 `x8`
        address_patterns: vec![MemoryAddressPattern::AlignedInterior,
                               MemoryAddressPattern::CacheLineEdge,
                               MemoryAddressPattern::PageEdge],
        cache_block_size_bytes: Some(64),
    };

    let config = RandomConfig {
        memory_access_config,
        ..RandomConfig::new()
    };

    let mut rng = rand::rng();

    // 生成内存访问指令序列时将使用配置的地址范围
    let load_inst_sequence = RV32IInstructions::random_sequence_with_rng(&mut rng, &config);
    println!("Load instruction sequence: {}", load_inst_sequence);
}
```

### CSR 配置

CSR 配置最好直接按完整指令 `csrrw x10, mstatus, x11` 来理解。
它控制的是 `mstatus` 这一位允许出现哪些 CSR 名称，而不是 `x10` 或 `x11`。

```rust
use riscv_instruction::march_util::*;
use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::*;

fn csr_configuration_example() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();

    // 方法1: 从扩展列表自动推导 CSR 配置
    let extensions = vec![RV32Extensions::I, RV32Extensions::M, RV32Extensions::F];
    let csr_selection_config = csr_config_from_rv32_extensions(&extensions);

    // 方法2: 手动配置特权域
    let custom_csr_config = CsrSelectionConfig {
        machine_csr_operands_enabled: true,              // 允许 `mstatus/mtvec/mepc/...`
        supervisor_csr_operands_enabled: false,          // 禁止 `satp/sstatus/stvec/...`
        hypervisor_csr_operands_enabled: false,          // 禁止 `hstatus/hgatp/...`
        virtual_supervisor_csr_operands_enabled: false,
        rnmi_csr_operands_enabled: false,
        floating_csr_operands_enabled: true,             // 允许 `fflags/frm/fcsr`
        vector_csr_operands_enabled: false,              // 禁止 `vtype/vl/...`
        debug_csr_operands_enabled: false,               // 禁止 `dcsr/dpc/...`
    };

    let config = RandomConfig {
        csr_selection_config: custom_csr_config,
        ..RandomConfig::new()
    };

    // 若最终主指令是 `csrrw x10, mstatus, x11`，
    // 这里控制的就是 `mstatus` 那个位置能否取到相应 CSR
    let inst_seq = RV32Instruction::random_sequence_with_rng(&mut rng, &config)?;
    println!("CSR 受限指令序列: {}", inst_seq);

    Ok(())
}
```

**支持的特权域**：
- **Machine CSRs**: 机器模式 CSR (mstatus, mtvec, mepc 等)
- **Supervisor CSRs**: Supervisor 级 CSR (sstatus, stvec, sepc 等)
- **Hypervisor CSRs**: 虚拟化扩展 CSR (hstatus, hgatp 等)
- **Virtual Supervisor CSRs**: VS 影子 CSR (vsstatus, vsatp 等)
- **RNMI CSRs**: 可恢复的不可屏蔽中断 CSR
- **Floating CSRs**: 浮点相关 CSR (fflags, frm, fcsr)
- **Vector CSRs**: 向量扩展 CSR (vstart, vxsat, vcsr 等)
- **Debug CSRs**: 调试扩展 CSR

### 边界值测试配置

边界值测试配置允许控制生成边界值（MIN、MAX、0、±1）的概率，用于让完整指令更容易落在极端输入上。

```rust
use riscv_instruction_types::*;

fn boundary_value_testing() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();

    // 配置边界值生成概率为 50%，更容易抽到
    // `lw x10, 0(x8)`、`addi x10, x11, -2048`、`addi x10, x11, 2047`
    let config = RandomConfig {
        edge_case_probability: 0.5,
        ..RandomConfig::new()
    };

    // 生成的立即数将有 50% 概率为边界值
    println!("生成 20 个立即数，约一半应为边界值:");
    for i in 0..20 {
        let imm = Immediate::<12, true>::random_with_rng(&mut rng, &config)?;
        println!("  [{}] imm = {} (范围: {} 到 {})",
            i, imm.get(),
            Immediate::<12, true>::MIN,
            Immediate::<12, true>::MAX
        );
    }

    // 完全禁用边界值生成
    let no_boundary_config = RandomConfig {
        edge_case_probability: 0.0,
        ..RandomConfig::new()
    };

    // 强制边界值生成
    let all_boundary_config = RandomConfig {
        edge_case_probability: 1.0,
        ..RandomConfig::new()
    };

    Ok(())
}
```

**边界值类型**：
- **MIN**: 类型的最小值
- **MAX**: 类型的最大值
- **ZERO**: 零值
- **MIN + 1**: 最小值加一
- **MAX - 1**: 最大值减一

### 错误处理

从最新版本开始，`Random` trait 返回 `Result<T, RandomGenerationError>` 而非直接返回值，提供更好的错误处理和调试支持。

```rust
use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::*;

fn error_handling_example() {
    let mut rng = rand::rng();
    let config = RandomConfig::new();

    // Random trait 返回 Result
    match RV32Instruction::random_sequence_with_rng(&mut rng, &config) {
        Ok(inst_seq) => {
            println!("成功生成指令序列: {}", inst_seq);
        }
        Err(e) => {
            // RandomGenerationError 提供详细的错误上下文
            eprintln!("生成失败: {:?}", e);

            // 错误包含完整的上下文信息，便于调试
            eprintln!("错误详情: {}", e);
        }
    }

    // 使用 ? 运算符简化错误传播
    fn generate_and_process() -> Result<(), RandomGenerationError> {
        let mut rng = rand::rng();
        let config = RandomConfig::new();

        let inst = RV32Instruction::random_sequence_with_rng(&mut rng, &config)?;
        println!("Generated: {}", inst);
        Ok(())
    }
}
```

**RandomGenerationError 的特点**：
- 提供详细的错误上下文和调用栈信息
- 支持错误链追踪，便于定位问题根源
- 实现了 `std::error::Error` trait，可与其他错误类型互操作
- 包含失败时的配置信息，便于重现问题

## 指令序列生成

指令序列生成可以创建包含前置和后置指令的完整可执行序列。`InstructionSequence` 结构包含三个部分：

```rust
pub struct InstructionSequence<T> {
    pub pre_instructions: Vec<PseudoInstruction>,  // 前置设置指令
    pub instruction: T,                              // 主指令
    pub post_instructions: Vec<PseudoInstruction>,   // 后置指令
}
```

### 基础序列生成

```rust
use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::{RandomConfig, RandomInstructionSequence, MemoryAccessConfig};

fn instruction_sequence_example() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();

    // 配置内存范围
    let config = RandomConfig {
        memory_access_config: MemoryAccessConfig {
            memory_base_address_range: (0x10000, 0x20000),
            memory_offset_immediate_range: (-512, 511),
            ..MemoryAccessConfig::new()
        },
        ..RandomConfig::new()
    };

    // 生成 RV32 指令序列
    let rv32_sequence = RV32Instruction::random_sequence_with_rng(&mut rng, &config)?;
    println!("RV32 指令序列:");
    println!("  前置指令: {:?}", rv32_sequence.pre_instructions);
    println!("  主指令: {}", rv32_sequence.instruction);
    println!("  后置指令: {:?}", rv32_sequence.post_instructions);

    // 生成 RV64 指令序列
    let rv64_sequence = RV64Instruction::random_sequence_with_rng(&mut rng, &config)?;
    println!("\nRV64 指令序列:");
    println!("{}", rv64_sequence);

    Ok(())
}
```

### 浮点标志捕获

为 `FloatingPointExecutionConfig.fflags_initial_values` 提供非空 5-bit 域后，浮点指令序列会建立
save/init/atomic-capture+restore 胶囊。如果主指令是 static-rm `fadd.s`，最终序列会包含：

- `csrrs x28, fflags, x0`
- `csrrwi x0, fflags, <initial>`
- `fadd.s f0, f1, f2, rne`
- `csrrw x29, fflags, x28`

```rust
use riscv_instruction::merged_instructions::*;
use riscv_instruction_types::*;

fn floating_point_flags_capture() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();

    // 建立 fflags 输入状态域；还必须显式启用 FS 和提供完整扩展依赖。
    let config = RandomConfig {
        floating_point_execution_config: FloatingPointExecutionConfig {
            fflags_initial_values: vec![0, 1, 2, 4, 8, 16, 31],
            ..FloatingPointExecutionConfig::default()
        },
        ..RandomConfig::new()
    };

    let inst_seq = RiscvInstruction::random_sequence_with_rng(&mut rng, &config)?;

    // 对于浮点指令，post_instructions 的第一条会原子捕获 target flags 并恢复 ambient CSR。
    if !inst_seq.post_instructions.is_empty() {
        println!("浮点指令序列:");
        println!("  前置指令: {:?}", inst_seq.pre_instructions);
        println!("  浮点指令: {}", inst_seq.instruction);
        println!("  后置指令 (捕获 fflags): {:?}", inst_seq.post_instructions);
    }

    Ok(())
}
```

### 伪指令的用途标记

前置伪指令可能带有用途标记 (`LoadImmediatePurpose`)，指示其生成目的：

```rust
use riscv_instruction_types::*;

fn analyze_pseudo_instructions() {
    // PseudoInstruction::LoadImmediate 包含非可选的 purpose: LoadImmediatePurpose。

    // LoadImmediatePurpose 的可能值:
    // - BaseAddress: 用于设置内存访问的基址寄存器
    // - FloatingPointSourceAddress: 可按 hart 重定位的浮点源 scratch 地址
    // - VectorOperandSourceAddress { hart_stride_bytes }:
    //   暂存一个完整物理 vector register，并显式携带每 hart stride
    // - CsrValue: 用于设置 CSR 写入的值
    // - Generic: 通用立即数加载
}
```

向量序列会按 operand 的 EEW/EMUL，把所选 raw-value pattern 写入调用者提供的私有 scratch memory，
再以 `vl1re8.v` 初始化每个物理 vector register。空 pattern 域、缺失/过小或与普通访存窗口
重叠的 scratch memory，以及无法从普通可比较整数域临时租到两个未被目标占用的 helper register 的配置
都会返回错误，不会自动补全、扩大范围或使用 record-only 寄存器。

**序列生成的特点**：
- **前置指令**: 自动生成设置基址寄存器、CSR 值等必要的伪指令
- **主指令**: 实际要测试或执行的目标指令
- **后置指令**: 可选的浮点标志捕获等清理操作
- **完整性**: 确保目标指令的所有操作数都已正确设置
- **可执行性**: 生成的序列可直接在模拟器或硬件上执行

## 序列化支持

所有指令类型、配置类型和序列类型都实现了 `serde::Serialize` 和 `serde::Deserialize` trait，支持完整的序列化和反序列化。

### 基础序列化

```rust
use riscv_instruction::merged_instructions::*;
use riscv_instruction_types::*;
use serde_json;

fn serialization_example() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();
    let config = RandomConfig::new();

    // 生成随机指令序列
    let inst_seq = RiscvInstruction::random_sequence_with_rng(&mut rng, &config)?;

    // 序列化为 JSON
    let json = serde_json::to_string_pretty(&inst_seq)?;
    println!("序列化结果:\n{}", json);

    // 反序列化恢复
    let restored: InstructionSequence<RiscvInstruction> = serde_json::from_str(&json)?;

    // 验证一致性
    assert_eq!(restored, inst_seq);
    println!("反序列化成功，数据完全一致!");

    Ok(())
}
```

### 配置的序列化

```rust
use riscv_instruction_types::*;
use serde_json;

fn serialize_config() -> Result<(), Box<dyn std::error::Error>> {
    // 创建复杂配置
    let config = RandomConfig {
        edge_case_probability: 0.3,
        floating_point_execution_config: FloatingPointExecutionConfig {
            fflags_initial_values: vec![0, 1, 2, 4, 8, 16, 31],
            ..FloatingPointExecutionConfig::default()
        },
        register_operand_config: RegisterOperandConfig {
            integer_register_number_range: (0, 15),
            ..RegisterOperandConfig::new()
        },
        csr_selection_config: CsrSelectionConfig {
            machine_csr_operands_enabled: true,
            floating_csr_operands_enabled: true,
            ..CsrSelectionConfig::new()
        },
        ..RandomConfig::new()
    };

    // 保存配置
    let config_json = serde_json::to_string_pretty(&config)?;
    std::fs::write("test_config.json", &config_json)?;

    // 加载配置
    let loaded_json = std::fs::read_to_string("test_config.json")?;
    let loaded_config: RandomConfig = serde_json::from_str(&loaded_json)?;

    assert_eq!(config, loaded_config);

    Ok(())
}
```

### 应用场景

**测试用例持久化**：
```rust
// 保存失败的测试用例以便重现
fn save_failing_case(inst_seq: &InstructionSequence<RiscvInstruction>)
    -> Result<(), Box<dyn std::error::Error>>
{
    let json = serde_json::to_string_pretty(inst_seq)?;
    std::fs::write("failing_case.json", json)?;
    Ok(())
}

// 加载并重现失败的测试用例
fn reproduce_failing_case() -> Result<(), Box<dyn std::error::Error>> {
    let json = std::fs::read_to_string("failing_case.json")?;
    let inst_seq: InstructionSequence<RiscvInstruction> = serde_json::from_str(&json)?;
    // 重新运行测试
    Ok(())
}
```

**基准测试数据集**：
```rust
// 生成并保存基准测试数据集
fn create_benchmark_dataset() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();
    let config = RandomConfig::new();
    let mut dataset = Vec::new();

    for _ in 0..1000 {
        let inst_seq = RiscvInstruction::random_sequence_with_rng(&mut rng, &config)?;
        dataset.push(inst_seq);
    }

    let json = serde_json::to_string_pretty(&dataset)?;
    std::fs::write("benchmark_dataset.json", json)?;

    Ok(())
}
```

## 数值操作数变换

`NumericOperandMutation` trait 提供了在保持寄存器不变的情况下变换数值操作数（立即数等）的能力，适用于模糊测试和边界值探索。

### 基础变换

```rust
use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::*;

fn numeric_mutation_example() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();
    let config = RandomConfig::new();

    // 创建一条带立即数的指令
    let xd = IntegerRegister::new(5)?;
    let xs1 = IntegerRegister::new(6)?;
    let imm = Immediate::<12, true>::new(100)?;

    let mut addi = RV32_I_ADDI { imm, xs1, xd };
    println!("原始指令: addi x5, x6, {}", addi.imm);

    // 变换数值操作数（仅改变立即数，寄存器保持不变）
    let mutated = addi.mutate_numeric_operands(&mut rng, &config);

    if mutated {
        println!("变换后指令: addi x5, x6, {} (寄存器 x5, x6 保持不变)", addi.imm);
    } else {
        println!("该指令没有可变换的数值操作数");
    }

    Ok(())
}
```

### 批量变换

```rust
use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::*;

fn batch_mutation() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();
    let config = RandomConfig {
        edge_case_probability: 0.5,
        ..RandomConfig::new()
    };

    // 生成基础指令
    let mut inst = RV32Instruction::random_sequence_with_rng(&mut rng, &config)?;

    println!("原始指令: {}", inst.instruction);

    // 执行 10 次变换，生成不同的变体
    for i in 0..10 {
        if inst.instruction.mutate_numeric_operands(&mut rng, &config) {
            println!("变体 {}: {}", i + 1, inst.instruction);
        }
    }

    Ok(())
}
```

### 应用场景

**模糊测试**：
```rust
// 基于一个种子指令生成大量变体进行模糊测试
fn fuzzing_with_mutation(seed_inst: &mut RV32Instruction) {
    let mut rng = rand::rng();
    let config = RandomConfig::new();

    for iteration in 0..10000 {
        // 保持寄存器分配不变，仅变换立即数
        if seed_inst.mutate_numeric_operands(&mut rng, &config) {
            // 在模拟器中执行变换后的指令
            // execute_in_simulator(seed_inst);
        }
    }
}
```

**边界值探索**：
```rust
// 系统性地测试边界值
fn boundary_exploration(inst: &mut RV32_I_ADDI) -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();

    // 强制生成边界值
    let boundary_config = RandomConfig {
        edge_case_probability: 1.0,
        ..RandomConfig::new()
    };

    for _ in 0..20 {
        inst.mutate_numeric_operands(&mut rng, &boundary_config);
        println!("边界值测试: addi x{}, x{}, {}",
            inst.xd.get(), inst.xs1.get(), inst.imm.get());
        // 测试这个边界值情况
    }

    Ok(())
}
```

**变换的特点**：
- **寄存器保留**: 所有寄存器操作数保持不变，仅变换立即数
- **类型安全**: 变换后的立即数仍然满足类型约束（位宽、符号等）
- **配置驱动**: 尊重 `RandomConfig` 中的边界值概率等配置
- **返回值指示**: 返回 `true` 表示成功变换，`false` 表示无可变换的数值操作数
- **原地修改**: 直接修改指令对象，避免不必要的内存分配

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

- [`merged_basics.rs`](../riscv-instruction/examples/merged_basics.rs) - 合并视图的类型构造、随机序列与 JSON roundtrip
- [`separated_basics.rs`](../riscv-instruction/examples/separated_basics.rs) - 分离视图的类型构造、随机序列与 offset 读取

### 按计划生成示例

- [`merged_plan_generation.rs`](../riscv-instruction/examples/merged_plan_generation.rs) - 合并视图下按扩展、数量、顺序批量生成
- [`separated_plan_generation.rs`](../riscv-instruction/examples/separated_plan_generation.rs) - 分离视图下按扩展、数量、顺序批量生成

### 运行示例

```bash
# 基础使用
cargo run --example merged_basics
cargo run --example separated_basics

# 按计划生成
cargo run --example merged_plan_generation
cargo run --example separated_plan_generation
```
