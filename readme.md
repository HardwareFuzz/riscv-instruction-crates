# RISC-V 指令库 (RISC-V Instruction Crates)

一个强类型、类型安全的 RISC-V 指令汇编与操作库。本项目致力于提供一个全面的解决方案，用于生成、解析和操作 RISC-V 指令。通过过程宏自动从 `riscv-unified-db` YAML 定义生成指令集代码，确保了指令的准确性和完整性。支持 RV32 和 RV64 架构，覆盖了广泛的已批准和部分草案阶段的指令集扩展。

## 📋 目录


<!-- @import "[TOC]" {cmd="toc" depthFrom=1 depthTo=6 orderedList=false} -->

<!-- code_chunk_output -->

- [RISC-V 指令库 (RISC-V Instruction Crates)](#risc-v-指令库-risc-v-instruction-crates)
  - [📋 目录](#-目录)
  - [✨ 功能特性](#-功能特性)
    - [🔒 类型安全](#-类型安全)
    - [🎯 广泛的指令集支持](#-广泛的指令集支持)
    - [🎲 强大的随机生成与测试](#-强大的随机生成与测试)
    - [📝 便捷的汇编生成](#-便捷的汇编生成)
  - [🎯 支持的指令集](#-支持的指令集)
    - [架构支持](#架构支持)
  - [🚀 快速开始](#-快速开始)
    - [安装](#安装)
    - [基础使用](#基础使用)
    - [随机指令生成](#随机指令生成)
  - [📁 项目结构](#-项目结构)
    - [📦 子包说明](#-子包说明)
      - [`riscv-instruction`](#riscv-instruction)
      - [`riscv-instruction-types`](#riscv-instruction-types)
      - [`riscv-instruction-macros`](#riscv-instruction-macros)
      - [`riscv-instruction-parser`](#riscv-instruction-parser)
  - [🛠️ 管理生成的资源文件](#️-管理生成的资源文件)
    - [生成步骤](#生成步骤)
  - [📚 示例程序](#-示例程序)
    - [基础使用示例](#基础使用示例)
    - [高级功能示例](#高级功能示例)
  - [🧪 测试](#-测试)
    - [测试要求](#测试要求)
    - [汇编器兼容性测试](#汇编器兼容性测试)
  - [📖 详细文档](#-详细文档)
    - [📚 分模块文档](#-分模块文档)

<!-- /code_chunk_output -->



## ✨ 功能特性

### 🔒 类型安全
- **强类型检查**: 所有寄存器（整数、浮点、向量等）和立即数都拥有严格的类型定义和验证，在编译期捕捉错误。
- **参数约束**: 自动校验寄存器编号、立即数范围、操作数限制（如非零、倍数、奇偶性、禁用值）等。

### 🎯 广泛的指令集支持
- **多架构**: 全面支持 RV32 和 RV64 架构。
- **标准与压缩指令**: 包括所有基础整数指令 (I)、标准扩展 (M, F, D, Q, C, B, V, H, S) 以及众多 Z* 和 S* 系列扩展。
- **灵活的指令模块**:
    - `merged_instructions`: 提供统一的指令视图。共享指令（跨 RV32/RV64 相同）通过 `SharedInstruction` 枚举表示，特定于架构的指令通过 `SpecificInstruction`（内含 `RV32SpecificInstruction` 和 `RV64SpecificInstruction`）表示。顶层枚举为 `RiscvInstruction { Shared(SharedInstruction), Specific(SpecificInstruction) }`。
    - `separated_instructions`: 为 RV32 和 RV64 提供完全分离的指令集视图。顶层枚举为 `RiscvInstruction { RV32(RV32Instruction), RV64(RV64Instruction) }`，其中 `RV32Instruction` 和 `RV64Instruction` 分别包含对应架构的所有扩展指令。
- **核心代码由JSON驱动生成**:
    - 指令的原始定义来源于 RISC-V International 的 `riscv-unified-db` 项目中的官方 YAML 文件。
    - 这些 YAML 文件经过 `riscv-instruction-parser` 工具（本项目的一部分）处理后，生成 [`assets/riscv_instructions.json`](assets/riscv_instructions.json) 文件。
    - 扩展依赖、条件依赖、XLEN 约束和编码冲突保存在 [`assets/riscv_extensions.json`](assets/riscv_extensions.json)；当前 Unified DB 分支与 commit 也记录在该文件和 [`docs/unified-db-source.md`](docs/unified-db-source.md) 中。
    - **最重要的一点是：`riscv-instruction` 主库中所有指令的枚举、结构体及其核心实现，均由 `riscv-instruction-macros` 子包中的过程宏在编译时根据 [`assets/riscv_instructions.json`](assets/riscv_instructions.json) 的内容自动生成。这意味着 [`assets/riscv_instructions.json`](assets/riscv_instructions.json) 文件直接决定了库提供的指令集和功能。**


### 🎲 强大的随机生成与测试
- **约束感知随机生成**: 内建对所有指令和操作数类型的随机生成功能，严格遵守其类型、范围和约束。
- **错误处理机制**: `Random` trait 返回 `Result<T, RandomGenerationError>`，提供详细的错误信息和调试支持。
- **寄存器配置约束**: 通过 `RegisterOperandConfig` 可以限制主指令操作数字段里的寄存器编号，比如限制 `add x10, x11, x12` 里的 `x10/x11/x12`。
- **内存地址配置**: 通过 `MemoryAccessConfig` 可以直接控制 `lw x10, 16(x8)` 这一类访存指令里的 `x8`、`16`，以及前置 `li x8, <addr>` 里的 `<addr>`。
- **CSR 配置系统**: 通过 `CsrSelectionConfig` 可以按特权域（Machine/Supervisor/Hypervisor 等）启用或禁用 CSR 选择，也就是控制 `csrrw x10, mstatus, x11` 里 `mstatus` 这个位置可能出现哪些 CSR 名称。
- **边界值测试**: 支持配置边界值生成概率（`edge_case_probability`），让 `lw x10, 0(x8)`、`addi x10, x11, -2048`、`addi x10, x11, 2047` 这类边缘操作数更容易被抽到。
- **指令序列生成**: 支持生成包含前置和后置伪指令的完整指令序列，自动设置基址寄存器、CSR 值，并可选捕获浮点标志。
- **数值操作数变换**: 通过 `NumericOperandMutation` trait 支持在保持寄存器不变的情况下变换立即数等数值操作数。
- **可重现性**: 支持使用种子控制随机数生成过程，便于调试和复现问题。
- **汇编器兼容性测试**: 通过生成大量随机指令并使用 GNU RISC-V 工具链 (riscv64-unknown-elf-as)进行汇编验证，确保生成的汇编代码的正确性和兼容性。绝大多数已实现的扩展都经过了此测试。

### 📝 便捷的汇编生成
- **标准汇编输出**: 所有指令类型均实现了 `Display` trait，可输出符合标准的 RISC-V 汇编语法。
- **可配置格式**: 部分指令支持自定义汇编输出格式。
- **兼容性**: 生成的汇编与主流 RISC-V 汇编器兼容。

### 💾 数据序列化与持久化
- **Serde 支持**: 所有指令类型、配置类型和序列类型均实现 `Serialize` 和 `Deserialize` trait。
- **配置序列化**: `RandomConfig`、`RegisterOperandConfig`、`MemoryAccessConfig`、`CsrSelectionConfig` 均支持 JSON/YAML 序列化。
- **指令序列化**: 完整的 `InstructionSequence<T>` 可序列化为 JSON，便于存储、传输和复现测试场景。
- **跨语言互操作**: 通过标准 JSON 格式可与其他语言工具链互操作。

## 🎯 支持的指令集

本库支持广泛的 RISC-V 指令集扩展。下表列出了主要支持的扩展及其通过 RISC-V GNU 工具链的测试情况。

-   **支持状态**: ✅ 表示该扩展已在本库中实现。
-   **GNU 工具链测试**:
    -   ✅: 该扩展的指令已通过 `riscv64-unknown-elf-as` 汇编器兼容性测试。
    -   ⚠️: 由于当前 `riscv64-unknown-elf-as` 工具链对这些指令的支持不完整或存在已知问题，这些扩展的部分或全部指令未进行汇编测试，但已在库中实现。
    -   RV32/RV64: 表示测试主要针对特定架构。

| 扩展               | 描述                                     | 支持状态 | GNU 工具链测试 | 备注 (来自测试配置)                              |
| :----------------- | :--------------------------------------- | :------- | :------------- | :----------------------------------------------- |
| **基本与标准扩展** |                                          |          |                |                                                  |
| I                  | 基本整数指令集                           | ✅        | ✅              | `rv32i`, `rv64i`                                 |
| M                  | 乘法和除法扩展                           | ✅        | ✅              | 选择时还须显式声明 `Zmmul`                        |
| F                  | 单精度浮点扩展                           | ✅        | ✅              | 选择时还须显式声明 `Zicsr`                        |
| D                  | 双精度浮点扩展                           | ✅        | ✅              | 显式依赖 `F`，并继续满足 `F -> Zicsr`             |
| Q                  | 四精度浮点扩展                           | ✅        | ✅              | 显式依赖 `D -> F -> Zicsr`                        |
| C                  | 压缩指令扩展                             | ✅        | ✅              | 按 XLEN 与 F/D 选择显式声明 `Zca/Zcf/Zcd`         |
| B                  | 位操作扩展 (`Zba + Zbb + Zbs`，不含 Zbc) | ✅        | ✅              | 依赖必须显式声明；`Zbc` 单独选择                  |
| V                  | 向量扩展                                 | ✅        | ✅              | 显式展开 `Zve64d + Zvl128b` 及其依赖链            |
| H                  | Hypervisor 扩展                          | ✅        | ✅              | 显式依赖 `S`                                     |
| S                  | 特权架构扩展                             | ✅        | ✅              | 显式依赖 `Sm + U`                                |
| **Z* 系列扩展**    |                                          |          |                |                                                  |
| Zfh                | 半精度浮点扩展                           | ✅        | ✅              | 显式依赖 `Zfhmin -> F -> Zicsr`                  |
| Zicsr              | CSR 操作扩展                             | ✅        | ✅              | `rv32i_zicsr`, `rv64i_zicsr`                     |
| Zifencei           | 指令流同步扩展                           | ✅        | ✅              | `rv32i_zifencei`, `rv64i_zifencei`               |
| Zba                | 地址生成位操作扩展                       | ✅        | ✅              | `rv32i_zba`, `rv64i_zba`                         |
| Zbb                | 基本位操作扩展                           | ✅        | ✅              | `rv32i_zbb`, `rv64i_zbb`                         |
| Zbc                | 进位位操作扩展                           | ✅        | ✅              | `rv32i_zbc`, `rv64i_zbc`                         |
| Zbs                | 单位位操作扩展                           | ✅        | ✅              | `rv32i_zbs`, `rv64i_zbs`                         |
| Zbkb               | 位操作加密扩展 (基本)                    | ✅        | ✅              | `rv32i_zbkb`, `rv64i_zbkb`                       |
| Zbkx               | 位操作加密扩展 (交叉)                    | ✅        | ✅              | `rv32i_zbkx`, `rv64i_zbkx`                       |
| Zkn                | 加密NIST算法扩展                         | ✅        | ✅ (RV64 Only)  | `rv64i_zkn`                                      |
| Zknd               | NIST AES解密扩展                         | ✅        | ✅              | `rv32i_zknd`, `rv64i_zknd`                       |
| Zkne               | NIST AES加密扩展                         | ✅        | ✅              | `rv32i_zkne`, `rv64i_zkne`                       |
| Zknh               | NIST SHA哈希扩展                         | ✅        | ✅              | `rv32i_zknh`, `rv64i_zknh`                       |
| Zks                | 加密ShangMi算法扩展                      | ✅        | ✅              | `rv32i_zks`, `rv64i_zks`                         |
| Zcb                | 压缩基本扩展 (位操作相关)                | ✅        | ✅              | `rv32ic_zcb_zbb_m`, `rv64ic_zcb_zbb_zba_m`       |
| Zcd                | 压缩双精度浮点扩展                       | ✅        | ✅              | `rv32ifd_zcd`, `rv64ifd_zcd`                     |
| Zcf                | 压缩单精度浮点扩展                       | ✅        | ✅ (RV32 Only)  | `rv32if_zcf`                                     |
| Zcmp               | 压缩指针操作扩展                         | ✅        | ✅              | `rv32ic_zcmp`, `rv64ic_zcmp`                     |
| Zcmop              | 压缩条件移动/原子操作扩展                | ✅        | ✅              | `rv32ic_zcmop_zacas`, `rv64ic_zcmop`             |
| Zfbfmin            | 标量BF16转换扩展                         | ✅        | ✅              | `rv32if_zfbfmin`, `rv64if_zfbfmin`               |
| Zicbom             | 缓存块管理扩展                           | ✅        | ✅              | `rv32i_zicbom`, `rv64i_zicbom`                   |
| Zicboz             | 缓存块清零扩展                           | ✅        | ✅              | `rv32i_zicboz`, `rv64i_zicboz`                   |
| Zicfilp            | 控制流完整性扩展                         | ✅        | ✅              | `rv32i_zicfilp`, `rv64i_zicfilp`                 |
| Zicfiss            | 影子栈扩展                               | ✅        | ✅              | `rv32i_zicfiss`, `rv64i_zicfiss`                 |
| Zicond             | 条件操作扩展                             | ✅        | ✅              | `rv32i_zicond`, `rv64i_zicond`                   |
| Zilsd              | 负载存储成对扩展                         | ✅        | ⚠️              | 工具链尚不支持 `zilsd`                           |
| Zimop              | 可能操作扩展                             | ✅        | ✅              | `rv32i_zimop`, `rv64i_zimop`                     |
| Zaamo              | 原子内存操作扩展                         | ✅        | ✅              | `rv32ia_zaamo`, `rv64ia_zaamo`                   |
| Zabha              | 字节和半字原子操作扩展                   | ✅        | ✅              | `rv32ia_zabha_zacas`, `rv64ia_zabha_zacas`       |
| Zacas              | 比较交换原子操作扩展                     | ✅        | ✅              | `rv32ia_zacas`, `rv64ia_zacas`                   |
| Zalasr             | 加载保留/存储条件扩展                    | ✅        | ⚠️              | 工具链尚不支持 `zalasr`                          |
| Zalrsc             | LR/SC原子操作扩展                        | ✅        | ✅              | `rv32ia`, `rv64ia`                               |
| Zawrs              | 等待保留集扩展                           | ✅        | ✅              | `rv32i_zawrs`, `rv64i_zawrs`                     |
| Zvbb               | 向量基本位操作扩展                       | ✅        | ✅              | `rv32iv_zvbb`, `rv64iv_zvbb`                     |
| Zvbc               | 向量进位位操作扩展                       | ✅        | ✅              | `rv32iv_zvbc`, `rv64iv_zvbc`                     |
| Zvfbfmin           | 向量BF16转换扩展                         | ✅        | ✅              | `rv32ifv_zvfbfmin`, `rv64ifv_zvfbfmin`           |
| Zvfbfwma           | 向量BF16乘加扩展                         | ✅        | ✅              | `rv32ifv_zvfbfwma`, `rv64ifv_zvfbfwma`           |
| Zvkg               | 向量GCM/GMAC扩展                         | ✅        | ✅              | `rv32iv_zvkg`, `rv64iv_zvkg`                     |
| Zvkned             | 向量NIST AES扩展                         | ✅        | ✅              | `rv32iv_zvkned`, `rv64iv_zvkned`                 |
| Zvknha             | 向量NIST SHA-2扩展                       | ✅        | ✅              | `rv32iv_zvknha`, `rv64iv_zvknha`                 |
| Zvks               | 向量ShangMi扩展                          | ✅        | ✅              | `rv32iv_zvks`, `rv64iv_zvks`                     |
| **S* 系列扩展**    |                                          |          |                |                                                  |
| Sdext              | 调试扩展                                 | ✅        | ✅              | `rv32i_sdext`, `rv64i_sdext`                     |
| Smdbltrp           | M模式双陷阱扩展                          | ✅        | ✅              | `rv32i_smdbltrp_smctr`, `rv64i_smdbltrp_smctr`   |
| Smrnmi             | M模式可恢复非屏蔽中断扩展                | ✅        | ⚠️              | 工具链尚不支持 `smrnmi`                          |
| Svinval            | 细粒度地址转换缓存无效化扩展             | ✅        | ✅              | `rv32i_svinval`, `rv64i_svinval`                 |

*注意: 上述列表可能并非详尽无遗，完整的支持细节和指令列表请参阅 [`assets/riscv_detailed_extension_report.md`](assets/riscv_detailed_extension_report.md) 或生成的代码。部分非常见或特定领域的扩展可能未在此处一一列出。*

### 架构支持

-   **RV32**: 完整支持 32 位 RISC-V 架构的指令。
-   **RV64**: 完整支持 64 位 RISC-V 架构的指令。
-   **共享指令**: 许多指令在 RV32 和 RV64 之间是共享的，本库通过 `merged_instructions` 模块提供了统一处理方式。
-   **特定指令**: 针对 RV32 或 RV64 特有的指令（如 `ADDW` 仅用于 RV64），本库也进行了区分和支持。

## 🚀 快速开始

### 安装

将以下内容添加到您的 `Cargo.toml` 中：

```toml
[dependencies]
riscv-instruction = { git = "https://github.com/canxin121/riscv-instruction-crates" }
```

#### 读取内存指令偏移

所有包含 `memory_access` 描述的指令结构体，以及由它们组成的上层枚举（如 `SharedInstruction`、`SpecificInstruction`、`RiscvInstruction` 等）都会自动实现 `MemoryAccessInstruction` trait，可直接在运行时读取 `offset_operand` 数值（统一返回 `i64`）：

```rust
use riscv_instruction::merged_instructions::*;
use riscv_instruction_types::{Immediate, MemoryAccessInstruction};

fn show_offset() -> Result<(), Box<dyn std::error::Error>> {
    let xd = IntegerRegister::new(1)?;
    let base = riscv_instruction_types::BaseAddressRegister::new(8)?;
    let imm = Immediate::<12, true>::new(16)?;
    let lw = I_Shared_LW { imm, xs1: base, xd };

    println!("lw offset (struct) = {:?}", lw.offset_operand_value());

    let lw_enum = RiscvInstruction::Shared(SharedInstruction::I(
        ISharedInstructions::LW(lw.clone()),
    ));
    println!("lw offset (enum) = {:?}", lw_enum.offset_operand_value());
    Ok(())
}
```

如果指令未声明 `offset_operand`，该方法将返回 `None`，方便在统一代码路径中处理不同的访存指令。

### 基础使用

本库提供两种主要的指令访问方式：`merged_instructions` 和 `separated_instructions`。

**1. 使用 `merged_instructions` (合并指令视图):**

此模块将跨 RV32/RV64 共享的指令聚合，并为特定于架构的指令提供单独的枚举。

```rust
use riscv_instruction::merged_instructions::*;
use riscv_instruction_types::{RandomConfig, RandomInstructionSequence};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();
    let config = RandomConfig::new();

    // 生成随机指令序列
    let random_inst_sequence = RiscvInstruction::random_sequence_with_rng(&mut rng, &config);
    println!("Random Merged Instruction Sequence: {}", random_inst_sequence);
}
```

**2. 使用 `separated_instructions` (分离指令视图):**

此模块为 RV32 和 RV64 提供各自独立的完整指令集枚举。

```rust
// filepath: riscv-instruction/examples/separated_basics.rs
use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::{RandomConfig, RandomInstructionSequence};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();
    let config = RandomConfig::new();

    // 生成随机指令序列
    let random_inst_sequence = RiscvInstruction::random_sequence_with_rng(&mut rng, &config);
    println!("Random Separated Instruction Sequence: {}", random_inst_sequence);

    // 创建寄存器
    let xd = IntegerRegister::new(5)?;
    let xs1 = IntegerRegister::new(6)?;
    let xs2 = IntegerRegister::new(7)?;

    // 创建立即数 (假设为12位立即数类型)
    let imm12 = riscv_instruction_types::Immediate::<12>::new(200)?;

    // 创建一条 RV32I 指令 (例如：ADDI)
    let addi_rv32_inst =
        RiscvInstruction::RV32(RV32Instruction::I(RV32IInstructions::ADDI(RV32_I_ADDI {
            imm: imm12,
            xs1,
            xd,
        })));
    println!("Separated ADDI (RV32): {}", addi_rv32_inst); // 输出: addi x5, x6, 200

    // 创建一条 RV64M 指令 (例如：MULW)
    let mulw_rv64_inst =
        RiscvInstruction::RV64(RV64Instruction::M(RV64MInstructions::MULW(RV64_M_MULW {
            xs2,
            xs1,
            xd,
        })));
    println!("Separated MULW (RV64): {}", mulw_rv64_inst); // 输出: mulw x5, x6, x7

    Ok(())
}
```

**3. 寄存器配置约束:**

```rust
use riscv_instruction_types::*;

fn main() {
    // 创建自定义寄存器配置
    let custom_register_config = RegisterOperandConfig {
        integer_register_number_range: (0, 15),        // 例如限制 `add x10, x11, x12` 里的 `x10/x11/x12`
        record_only_integer_register_number_range: (20, 20), // 只记录、不比较，也不允许反馈
        floating_point_register_number_range: (0, 7),  // 例如限制 `fadd.s f0, f1, f2` 里的 `f0/f1/f2`
        vector_register_number_range: (16, 31),        // 例如限制 `vadd.vv v8, v9, v10` 里的 `v8/v9/v10`
    };

    let custom_config = RandomConfig {
        register_operand_config: custom_register_config,
        ..RandomConfig::new()
    };

    let mut rng = rand::rng();
    
    // 生成的寄存器将遵循配置的约束
    let int_reg = IntegerRegister::random_with_rng(&mut rng, &custom_config);
    let fp_reg = FloatingPointRegister::random_with_rng(&mut rng, &custom_config);
    let vec_reg = VectorRegister::random_with_rng(&mut rng, &custom_config);
    
    println!("受限寄存器: {} {} {}", int_reg, fp_reg, vec_reg);
}
```

**4. 内存地址配置:**

```rust
use riscv_instruction_types::{MemoryAccessConfig, MemoryAddressPattern, RandomConfig};

fn main() {
    // 按 `lw x10, 16(x8)` 这条完整指令来理解各个字段
    let memory_access_config = MemoryAccessConfig {
        memory_base_address_range: (0x10000, 0x20000),        // 控制前置 `li x8, <addr>` 里的 `<addr>`
        memory_offset_immediate_range: (-512, 511),           // 控制 `lw x10, 16(x8)` 里的 `16`
        memory_base_register_number_range: (8, 15),           // 控制 `lw x10, 16(x8)` 里的 `x8`
        address_patterns: vec![MemoryAddressPattern::AlignedInterior,
                               MemoryAddressPattern::CacheLineEdge,
                               MemoryAddressPattern::PageEdge],
        cache_block_size_bytes: Some(64),
    };

    let config = RandomConfig {
        memory_access_config,
        ..RandomConfig::new()
    };
    
    // 生成包含内存访问的指令序列将使用配置的地址范围
    let mut rng = rand::rng();
    let load_inst_sequence = RV32IInstructions::random_sequence_with_rng(&mut rng, &config);
    println!("内存访问指令序列: {}", load_inst_sequence);
}
```

**5. 指令序列生成:**

```rust
// filepath: riscv-instruction/examples/separated_plan_generation.rs
use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::{MemoryAccessConfig, MemoryAddressPattern, RandomConfig, RandomInstructionSequence};

fn main() {
    let mut rng = rand::rng();
    let config = RandomConfig {
        memory_access_config: MemoryAccessConfig {
            memory_base_address_range: (0x10000, 0x20000),
            memory_offset_immediate_range: (-512, 511),
            memory_base_register_number_range: (8, 15),
            address_patterns: vec![MemoryAddressPattern::AlignedInterior],
            cache_block_size_bytes: None,
        },
        ..RandomConfig::new()
    };

    // 生成包含前置设置指令的完整序列
    let random_rv32_sequence = RV32Instruction::random_sequence_with_rng(&mut rng, &config);
    println!("RV32指令序列:\n{}", random_rv32_sequence);
    
    let random_rv64_sequence = RV64Instruction::random_sequence_with_rng(&mut rng, &config);
    println!("RV64指令序列:\n{}", random_rv64_sequence);
    
    // 如果主指令最终形如 `lw x10, 16(x8)`，序列通常会接近：
    // 1. `li x8, <addr>`
    // 2. `lw x10, 16(x8)`
    // 如果主指令是浮点指令，还可能再追加 `csrrs xN, fflags, x0`
}
```

### 随机指令生成

批量生成使用严格的扩展集合校验。依赖扩展必须由调用方显式声明；库不会自动补全。
例如 `M` 需要显式提供能力扩展 `Zmmul`：

```rust
use riscv_instruction::{
    GenerationPlan, RV64Extensions, generate_sequences,
};
use riscv_instruction_types::RandomConfig;

let plan = GenerationPlan::new([(RV64Extensions::M, 10)])
    .with_enabled_extensions([RV64Extensions::Zmmul]);
let sequences = generate_sequences(&plan, &RandomConfig::default())?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

如果省略 `Zmmul`，`generate_sequences` / `generate_instructions` 会在采样任何指令前
返回 `RandomGenerationError`。条件依赖和冲突也采用相同行为，例如 RV32 的 `C + F`
必须显式包含 `Zcf`，而 `Zcmp + Zcd`、`Zcmt + Zcd`、`Zclsd + Zcf` 会被拒绝。

具体指令的附加 `required_extensions` 同样在 target variant 采样前检查。生成器只从当前
显式扩展集合允许的候选域采样，并保持每个扩展的请求数量；它不会自动补依赖，也不会生成后
删除不合法 target。需要叠加实现级 mnemonic 能力时，可使用
`generate_sequences_with_rng_filtered`；候选域为空会返回错误。

**1. 使用 `merged_instructions` 进行随机生成:**

```rust
// filepath: riscv-instruction/examples/merged_basics.rs
use riscv_instruction::merged_instructions::*;
use riscv_instruction_types::{RandomConfig, RandomInstructionSequence};

fn main() {
    let mut rng = rand::rng();
    let config = RandomConfig::new();

    // 生成一个随机指令序列 (可能是共享的或特定于架构的)
    let random_merged_inst_sequence = RiscvInstruction::random_sequence_with_rng(&mut rng, &config);
    println!("Random Merged Instruction Sequence: {}", random_merged_inst_sequence);

    // 生成一个随机的共享指令序列
    let random_shared_inst_sequence = SharedInstruction::random_sequence_with_rng(&mut rng, &config);
    println!("Random Shared Instruction Sequence: {}", random_shared_inst_sequence);

    // 生成一个随机的 RV32 特有指令序列
    let random_rv32_specific_inst_sequence = RV32SpecificInstruction::random_sequence_with_rng(&mut rng, &config);
    println!(
        "Random RV32 Specific Instruction Sequence: {}",
        random_rv32_specific_inst_sequence
    );
}
```

**2. 使用 `separated_instructions` 进行随机生成:**

```rust
// filepath: riscv-instruction/examples/separated_basics.rs
use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::{RandomConfig, RandomInstructionSequence};

fn main() {
    let mut rng = rand::rng();
    let config = RandomConfig::new();

    // 生成一个随机的 RV32 指令序列 (来自其任何扩展)
    let random_rv32_inst_sequence: RV32Instruction = RV32Instruction::random_sequence_with_rng(&mut rng, &config);
    println!("Random RV32 Instruction Sequence: {}", random_rv32_inst_sequence);

    // 生成一个随机的 RV64 指令序列 (来自其任何扩展)
    let random_rv64_inst_sequence = RV64Instruction::random_sequence_with_rng(&mut rng, &config);
    println!("Random RV64 Instruction Sequence: {}", random_rv64_inst_sequence);

    // 从特定的 RV64 扩展中生成随机指令序列 (例如：RV64M)
    let random_rv64m_inst_sequence = RV64MInstructions::random_sequence_with_rng(&mut rng, &config);
    println!("Random RV64M Instruction Sequence: {}", random_rv64m_inst_sequence);
}
```

### 高级配置与新特性

**1. CSR 配置 - 按特权域控制 CSR 选择:**

```rust
use riscv_instruction::march_util::*;
use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();

    // 方法1: 从扩展列表自动推导 CSR 配置
    let extensions = vec![RV32Extensions::I, RV32Extensions::M, RV32Extensions::F];
    let csr_selection_config = csr_config_from_rv32_extensions(&extensions);

    // 方法2: 手动配置特权域
    let custom_csr_config = CsrSelectionConfig {
        machine_csr_operands_enabled: true,
        supervisor_csr_operands_enabled: false,
        hypervisor_csr_operands_enabled: false,
        virtual_supervisor_csr_operands_enabled: false,
        rnmi_csr_operands_enabled: false,
        floating_csr_operands_enabled: true,
        vector_csr_operands_enabled: false,
        debug_csr_operands_enabled: false,
    };

    let config = RandomConfig {
        csr_selection_config: custom_csr_config,
        ..RandomConfig::new()
    };

    // 例如若最终主指令是 `csrrw x10, mstatus, x11`，
    // 这里控制的就是 `mstatus` 这个位置能否选到 Machine / Floating 等 CSR
    let inst_seq = RV32Instruction::random_sequence_with_rng(&mut rng, &config)?;
    println!("CSR 受限指令序列: {}", inst_seq);

    Ok(())
}
```

**2. 边界值测试 - 自动生成边缘情况:**

```rust
use riscv_instruction_types::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();

    // 把边界值偏好提升到 50%，更容易抽到
    // `lw x10, 0(x8)`、`addi x10, x11, -2048`、`addi x10, x11, 2047` 这类情况
    let config = RandomConfig {
        edge_case_probability: 0.5,
        ..RandomConfig::new()
    };

    // 生成的立即数将有 50% 概率为边界值 (MIN, MAX, 0, ±1)
    for _ in 0..10 {
        let imm = Immediate::<12, true>::random_with_rng(&mut rng, &config)?;
        println!("随机立即数: {} (可能是边界值)", imm);
    }

    Ok(())
}
```

**3. 错误处理 - Result 风格的随机生成:**

```rust
use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::*;

fn main() {
    let mut rng = rand::rng();
    let config = RandomConfig::new();

    // Random trait 返回 Result<T, RandomGenerationError>
    match RV32Instruction::random_sequence_with_rng(&mut rng, &config) {
        Ok(inst_seq) => {
            println!("成功生成指令序列: {}", inst_seq);
        }
        Err(e) => {
            eprintln!("生成失败: {:?}", e);
            // RandomGenerationError 提供详细的错误上下文
        }
    }
}
```

**4. 序列化与反序列化 - 指令持久化:**

```rust
use riscv_instruction::merged_instructions::*;
use riscv_instruction_types::*;
use serde_json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();
    let config = RandomConfig::new();

    // 生成随机指令序列
    let inst_seq = RiscvInstruction::random_sequence_with_rng(&mut rng, &config)?;

    // 序列化为 JSON
    let json = serde_json::to_string_pretty(&inst_seq)?;
    println!("序列化结果:\n{}", json);

    // 反序列化恢复
    let restored: InstructionSequence<RiscvInstruction> = serde_json::from_str(&json)?;
    assert_eq!(restored, inst_seq);
    println!("反序列化成功，数据完全一致!");

    Ok(())
}
```

**5. 数值操作数变换 - 保持寄存器不变:**

```rust
use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();
    let config = RandomConfig::new();

    // 创建一条带立即数的指令
    let xd = IntegerRegister::new(5)?;
    let xs1 = IntegerRegister::new(6)?;
    let imm = Immediate::<12, true>::new(100)?;

    let mut addi = RV32_I_ADDI { imm, xs1, xd };
    println!("原始指令: addi x5, x6, {}", addi.imm);

    // 使用 NumericOperandMutation 仅变换立即数
    let mutated = addi.mutate_numeric_operands(&mut rng, &config);
    if mutated {
        println!("变换后指令: addi x5, x6, {} (寄存器保持不变)", addi.imm);
    }

    Ok(())
}
```

**6. 指令序列的前置和后置指令:**

```rust
use riscv_instruction::merged_instructions::*;
use riscv_instruction_types::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();

    // 启用浮点标志捕获
    let config = RandomConfig {
        append_fflags_readback: true,
        ..RandomConfig::new()
    };

    let inst_seq = RiscvInstruction::random_sequence_with_rng(&mut rng, &config)?;

    // InstructionSequence 包含三部分:
    println!("前置指令 (设置基址寄存器/CSR): {:?}", inst_seq.pre_instructions);
    println!("主指令: {}", inst_seq.instruction);
    println!("后置指令 (捕获浮点标志): {:?}", inst_seq.post_instructions);

    Ok(())
}
```

## 📁 项目结构

本项目采用 Cargo 工作空间结构，包含以下主要子包：

```
riscv-instruction-crates/
├── riscv-instruction/          # 主库，提供用户接口，导出生成的指令枚举
├── riscv-instruction-types/    # 基础类型定义（寄存器、立即数、约束等）
├── riscv-instruction-macros/   # 过程宏（如 DeriveInstructionDisplay, DeriveRandom, DeriveValidatedValue）和代码生成逻辑
├── riscv-instruction-parser/   # 从 YAML 解析指令定义并进行修复和转换的工具
└── assets/
    ├── riscv-unified-db/       # 需要时手动获取 RISC-V 官方指令定义的 YAML 文件
    ├── riscv_instructions.json # 从 YAML 解析、修复并补充 memory_access 后供宏使用的 JSON 指令定义文件
    ├── riscv_detailed_extension_report.md # 自动生成的指令集情况报告
    └── memory_addressing_summary.md # 内存寻址指令汇总分析报告
```

### 📦 子包说明

#### `riscv-instruction`
-   用户直接交互的主库。
-   通过 `merged_instructions` 和 `separated_instructions` 两个模块导出所有自动生成的 RISC-V 指令枚举和相关类型。
-   包含汇编器兼容性测试。

#### `riscv-instruction-types`
-   定义了所有基础数据类型，例如：
    -   各种寄存器类型 (`IntegerRegister`, `FloatingPointRegister`, `VectorRegister` 等)。
    -   参数化的立即数类型 (`Immediate<N>`, `SignedImmediate<N>`, `UImmediate<N>`)。
    -   用于强类型检查的约束类型和特质 (`ValidatedValue`, `Random` 等)。
    -   CSR 地址、舍入模式、Fence 模式等特殊类型。
    -   **配置类型**: `RegisterOperandConfig`（寄存器范围约束）、`MemoryAccessConfig`（内存地址配置）、`RandomConfig`（随机生成配置）。
    -   **随机序列生成**: `RandomInstructionSequence` trait，支持生成包含前置设置指令的完整指令序列。

#### `riscv-instruction-macros`
-   实现了核心的过程宏：
    -   `generate_merged_riscv_instructions!`: 从 [`assets/riscv_instructions.json`](assets/riscv_instructions.json) 生成合并视图的指令枚举。
    -   `generate_separated_riscv_instructions!`: 从 [`assets/riscv_instructions.json`](assets/riscv_instructions.json) 生成分离视图的指令枚举。
    -   `DeriveInstructionDisplay`: 为指令枚举自动实现 `std::fmt::Display` 以输出汇编代码。
    -   `DeriveRandom`: 为指令枚举和操作数类型自动实现随机生成逻辑，支持配置约束。
    -   `DeriveValidatedValue`: 为操作数新类型自动实现值验证和约束逻辑。
-   包含从解析后的 `Instruction` 结构列表生成 Rust 代码的逻辑，支持内存访问分析和配置约束。

#### `riscv-instruction-parser`
-   负责解析 `riscv-unified-db` 中的 YAML 指令定义文件。
-   对解析的原始指令数据进行必要的修正和规范化（例如，统一操作数名称，处理汇编语法变体）。
-   将处理后的指令数据连同 `memory_access` 元数据一起序列化为 [`assets/riscv_instructions.json`](assets/riscv_instructions.json) 文件，供宏使用。
-   生成详细的指令集支持报告 [`assets/riscv_detailed_extension_report.md`](assets/riscv_detailed_extension_report.md)。
-   生成内存寻址指令分析报告 [`assets/memory_addressing_summary.md`](assets/memory_addressing_summary.md)。


## 🛠️ 管理生成的资源文件

本项目的核心指令定义 ([`assets/riscv_instructions.json`](assets/riscv_instructions.json)) 和详细的扩展支持报告 ([`assets/riscv_detailed_extension_report.md`](assets/riscv_detailed_extension_report.md)) 是通过 `riscv-instruction-parser` 子包中的工具自动生成的。项目还包含内存寻址指令的详细分析报告 ([`assets/memory_addressing_summary.md`](assets/memory_addressing_summary.md))。如果您需要基于当前的 `riscv-unified-db`（RISC-V 官方指令定义 YAML 文件）或对解析/修复逻辑进行了修改，可以按以下步骤重新生成这些文件。

### 生成步骤

1.  **获取 `riscv-unified-db` **:
    ```bash
    # 在项目根目录下
    git clone --depth 1 https://github.com/riscv-software-src/riscv-unified-db assets/riscv-unified-db
    ```

2.  **运行解析和生成脚本**:
    `riscv-instruction-parser` 包内包含一个可执行目标，用于执行解析、修复、序列化为 JSON 以及生成 Markdown 报告的完整流程。
    ```bash
    # 在项目根目录下运行
    cargo run --package riscv-instruction-parser
    ```
    执行此命令后，[`assets/riscv_instructions.json`](assets/riscv_instructions.json)、[`assets/riscv_detailed_extension_report.md`](assets/riscv_detailed_extension_report.md) 和 [`assets/memory_addressing_summary.md`](assets/memory_addressing_summary.md) 将会被生成。


## 📚 示例程序

项目包含多个完整的示例程序，展示各种功能和用法：

### 基础使用示例
- [`merged_basics.rs`](riscv-instruction/examples/merged_basics.rs) - 合并视图的类型构造、随机序列与 JSON roundtrip
- [`separated_basics.rs`](riscv-instruction/examples/separated_basics.rs) - 分离视图的类型构造、随机序列与 offset 读取

### 按计划生成示例
- [`merged_plan_generation.rs`](riscv-instruction/examples/merged_plan_generation.rs) - 合并视图下按扩展、数量、顺序批量生成
- [`separated_plan_generation.rs`](riscv-instruction/examples/separated_plan_generation.rs) - 分离视图下按扩展、数量、顺序批量生成

运行示例：

```bash

现在 `RV32Extensions` 与 `RV64Extensions` 都提供了 `instruction_count()` 常量方法，可直接查询任意扩展在对应 ISA 基础上包含的指令数量（自动覆盖共享与特定指令）。

# 基础使用
cargo run --example merged_basics
cargo run --example separated_basics

# 按计划生成
cargo run --example merged_plan_generation
cargo run --example separated_plan_generation
```


## 🧪 测试

### 测试要求

为了运行完整的汇编器兼容性测试，您需要在您的系统上安装 RISC-V GNU 工具链，特别是 `riscv64-unknown-elf-as` 汇编器。

```bash
# Ubuntu/Debian 示例
sudo apt-get install gcc-riscv64-unknown-elf

# 其他系统或从源码安装，请参考官方文档：
# https://github.com/riscv-collab/riscv-gnu-toolchain
```

### 汇编器兼容性测试

本库包含一个全面的自动化测试套件，用于验证生成的指令汇编输出与 GNU RISC-V 汇编器的兼容性。

```bash
# 在 riscv-instruction 子包目录下运行测试
cd riscv-instruction
cargo test --release -- --show-output
```

测试流程大致如下：
1.  对于每个支持的指令集扩展（及其 RV32/RV64 变体）：
    a.  随机生成大量（例如 10,000 条）该扩展的指令。
    b.  将这些指令输出为汇编代码，并创建一个完整的汇编文件 (`.S`)。
    c.  使用 `riscv64-unknown-elf-as` 并配合适当的 `-march` 参数尝试汇编该文件。
    d.  验证汇编过程是否成功，无错误输出。
2.  如果任何测试用例失败，会生成详细的错误日志和对应的汇编文件，存放在 `riscv-instruction/error_logs` 目录中，便于分析。

目前，绝大多数已实现的指令扩展都已通过此兼容性测试。少数几个扩展（如 `Zalasr`, `Zilsd`, `Smrnmi`）由于当前版本的 `riscv64-unknown-elf-as` 工具链尚不支持或支持不完善，暂时无法进行汇编测试，但这部分指令的类型定义和随机生成逻辑依然在库中提供。

## 📖 详细文档

本项目在 `docs/` 目录中为每个子 crate 提供了详细的技术文档，涵盖了架构设计、API 参考、使用指南和最佳实践：

### 📚 分模块文档

- **[扩展关系模型](docs/extension-model.md)** - 条件依赖、冲突、XLEN 约束与严格校验语义
- **[Unified DB 数据源](docs/unified-db-source.md)** - 当前分支、commit 和可复现刷新流程

- **[riscv-instruction](docs/riscv-instruction.md)** - 核心指令库
  - 指令枚举和组织架构
  - 寄存器配置系统 (RegisterOperandConfig)
  - 内存配置系统 (MemoryAccessConfig)
  - 随机指令序列生成 (RandomInstructionSequence)
  - 高级使用模式和最佳实践

- **[riscv-instruction-types](docs/riscv-instruction-types.md)** - 类型定义系统
  - 基础类型定义 (ISAExtension, ISABase, OperandKind / InstructionSemantics)
  - 寄存器类型层次结构
  - 立即数约束和验证
  - 内存寻址信息

- **[riscv-instruction-macros](docs/riscv-instruction-macros.md)** - 宏系统架构
  - 自动代码生成机制
  - 过程宏实现细节
  - 随机生成算法
  - 自定义扩展开发

- **[riscv-instruction-parser](docs/riscv-instruction-parser.md)** - 解析器工具链
  - YAML 到 JSON 的转换流程
  - 指令数据修复和规范化
  - 报告生成系统
  - 扩展开发指南
