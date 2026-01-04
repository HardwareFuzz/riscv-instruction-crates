# riscv-instruction-parser

`riscv-instruction-parser` 是一个用于解析 RISC-V 指令定义的 Rust 库，它从 RISC-V Unified Database 的 YAML 文件中解析指令信息，生成结构化的 JSON 数据，并提供内存访问模式分析和详细的扩展报告。

## 📋 目录


<!-- @import "[TOC]" {cmd="toc" depthFrom=1 depthTo=6 orderedList=false} -->

<!-- code_chunk_output -->

- [riscv-instruction-parser](#riscv-instruction-parser)
  - [📋 目录](#-目录)
  - [概述](#概述)
  - [核心功能](#核心功能)
    - [1. YAML 指令解析 (`parser.rs`)](#1-yaml-指令解析-parserrs)
    - [2. 指令修复 (`instruction_fixer.rs`)](#2-指令修复-instruction_fixerrs)
    - [3. 操作数提取 (`operand_extractor.rs`)](#3-操作数提取-operand_extractorrs)
    - [4. 内存访问分析](#4-内存访问分析)
    - [5. 报告生成 (`report_generator.rs`)](#5-报告生成-report_generatorrs)
  - [模块结构](#模块结构)
  - [工作流程](#工作流程)
    - [完整处理流程](#完整处理流程)
    - [主要处理步骤](#主要处理步骤)
  - [数据结构](#数据结构)
    - [核心类型定义](#核心类型定义)
  - [数据结构](#数据结构-1)
    - [核心数据类型](#核心数据类型)
      - [`Instruction` - 指令定义](#instruction---指令定义)
      - [`Operand` - 操作数定义](#operand---操作数定义)
      - [`OperandType` - 操作数类型](#operandtype---操作数类型)
      - [`OperandRestriction` - 操作数约束](#operandrestriction---操作数约束)
      - [`MemoryAddressInfo` - 内存访问信息](#memoryaddressinfo---内存访问信息)
      - [`AssemblySyntax` - 汇编语法](#assemblysyntax---汇编语法)
    - [ISA 相关类型](#isa-相关类型)
      - [`ISAExtension` - 指令集扩展](#isaextension---指令集扩展)
      - [`ISABase` - 架构基础](#isabase---架构基础)
      - [Operand](#operand)
      - [OperandType](#operandtype)
      - [OperandRestriction](#operandrestriction)
    - [ISA 类型](#isa-类型)
      - [ISAExtension](#isaextension)
      - [ISABase](#isabase)
  - [主要功能](#主要功能)
    - [1. YAML 解析器 (`parser.rs`)](#1-yaml-解析器-parserrs)
      - [主解析函数](#主解析函数)
    - [2. 指令修复器 (`instruction_fixer.rs`)](#2-指令修复器-instruction_fixerrs)
      - [主修复函数](#主修复函数)
    - [3. 操作数提取器 (`operand_extractor.rs`)](#3-操作数提取器-operand_extractorrs)
      - [主提取函数](#主提取函数)
    - [4. 报告生成器 (`report_generator.rs`)](#4-报告生成器-report_generatorrs)
      - [详细扩展报告](#详细扩展报告)
      - [内存寻址分析报告](#内存寻址分析报告)
  - [指令修复器](#指令修复器)
    - [修复流程](#修复流程)
    - [汇编语法修复](#汇编语法修复)
    - [操作数名称协调](#操作数名称协调)
    - [特殊指令处理](#特殊指令处理)
  - [报告生成器](#报告生成器)
    - [详细扩展报告](#详细扩展报告-1)
    - [内存寻址分析](#内存寻址分析)

<!-- /code_chunk_output -->



## 概述

`riscv-instruction-parser` 是一个专门用于处理 RISC-V 指令定义的库，它的主要功能包括：

- **YAML 解析**: 从 `riscv-unified-db` 仓库的 YAML 文件解析指令定义
- **指令修复**: 修复和规范化原始解析数据中的问题
- **操作数提取**: 从汇编语法中智能提取操作数信息
- **内存访问分析**: 识别和分析指令的内存访问模式
- **报告生成**: 生成详细的指令集扩展分析报告
- **数据输出**: 将处理后的数据序列化为 JSON 格式供其他库使用

**生成的JSON数据支持以下新特性**:
- 所有数据结构都实现了 `Serialize` 和 `Deserialize`，支持完整的序列化
- 内存访问信息包含基址寄存器和偏移操作数的详细元数据
- 操作数类型定义支持 `NumericOperandMutation` 的类型识别
- ISA扩展和基础架构信息支持指令计数和配置推导

## 核心功能

### 1. YAML 指令解析 (`parser.rs`)

从 RISC-V Unified Database 的 YAML 文件解析指令定义：

```rust
use riscv_instruction_parser::parser::parse_insts_from_riscv_unified_db;

let instructions = parse_insts_from_riscv_unified_db("assets/riscv-unified-db")?;
println!("解析了 {} 条指令", instructions.len());
```

主要解析内容：
- 指令名称和长名称
- ISA 扩展归属
- 操作数定义和编码信息
- 汇编语法格式
- 支持的架构基础 (RV32/RV64)

### 2. 指令修复 (`instruction_fixer.rs`)

自动修复原始 YAML 数据中的各种问题：

```rust
use riscv_instruction_parser::instruction_fixer::fix_instructions;

fix_instructions(&mut instructions);
```

修复内容包括：
- 操作数名称映射和协调
- 汇编语法格式规范化
- 特殊指令的自定义处理逻辑
- 操作数类型自动推断

### 3. 操作数提取 (`operand_extractor.rs`)

从汇编语法字符串中智能提取操作数：

```rust
use riscv_instruction_parser::operand_extractor::extract_operands_from_asm_without_name;

let operands = extract_operands_from_asm_without_name("{rd}, {rs1}, {imm}");
// 提取结果: ["rd", "rs1", "imm"]
```

支持多种格式：
- 大括号格式: `{rd}, {rs1}, {imm}`
- 内存访问格式: `{imm}({rs1})`
- 特殊指令格式处理

### 4. 内存访问分析

分析和标识指令的内存访问模式：

```rust
// 自动检测内存访问指令并分析其地址构成
// 例如: lw rd, imm(rs1) -> 基址寄存器: rs1, 偏移量: imm
```

### 5. 报告生成 (`report_generator.rs`)

生成详细的指令集分析报告：

```rust
use riscv_instruction_parser::report_generator::generate_detailed_extension_report;

generate_detailed_extension_report(&instructions, "output/report.md")?;
```

## 模块结构

```
riscv-instruction-parser/
├── src/
│   ├── lib.rs                  # 库入口和内存访问分析测试
│   ├── main.rs                 # 可执行程序入口
│   ├── types.rs                # 核心数据结构定义
│   ├── parser.rs               # YAML 解析器
│   ├── instruction_fixer.rs    # 指令修复器
│   ├── operand_extractor.rs    # 操作数提取器
│   └── report_generator.rs     # 报告生成器
└── Cargo.toml
```

## 工作流程

### 完整处理流程

```
RISC-V Unified DB (YAML)
         ↓
    YAML 解析器
         ↓
    原始指令数据
         ↓
    指令修复器
         ↓
    规范化指令数据
         ↓
    JSON 序列化
         ↓
    最终指令定义文件
         ↓
    报告生成器
         ↓
    分析报告
```

### 主要处理步骤

1. **目录扫描**: 扫描 `arch/inst` 目录下的所有扩展文件夹
2. **YAML 解析**: 解析每个扩展中的指令 YAML 文件
3. **数据提取**: 提取指令名称、操作数、汇编格式等信息
4. **类型推断**: 推断操作数类型和约束
5. **数据修复**: 修正已知的数据问题和不一致性
6. **验证检查**: 验证数据完整性和一致性
7. **格式转换**: 序列化为 JSON 格式
8. **报告生成**: 生成人类可读的分析报告

## 数据结构

### 核心类型定义

## 数据结构

### 核心数据类型

#### `Instruction` - 指令定义

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instruction {
    pub name: String,                               // 指令名称，如 "add", "lw"
    pub extension: ISAExtension,                    // 所属扩展，如 I, M, F 等
    pub isa_bases: Vec<ISABase>,                   // 支持的架构：RV32, RV64
    pub operands: Vec<Operand>,                    // 操作数列表
    pub assembly_syntax: AssemblySyntax,          // 汇编语法格式
    pub memory_access: Option<MemoryAddressInfo>, // 内存访问信息（如果是内存指令）
}
```

#### `Operand` - 操作数定义

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Operand {
    pub name: String,                              // 操作数名称，如 "rd", "rs1", "imm"
    pub operand_type: Option<OperandType>,        // 操作数类型
    pub bit_lengths: HashMap<ISABase, u8>,        // 在不同架构下的位长度
    pub restrictions: Option<OperandRestriction>, // 约束条件
}
```

#### `OperandType` - 操作数类型

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum OperandType {
    IntegerRegister,                              // 整数寄存器
    SavedIntegerRegister,                         // 保存的整数寄存器
    FloatingPointRegister,                        // 浮点寄存器
    VectorRegister,                               // 向量寄存器
    SignedInteger,                                // 有符号立即数
    UnsignedInteger,                              // 无符号立即数
    CSRAddress,                                   // CSR 地址
    RoundMode,                                    // 舍入模式
    FenceMode,                                    // 内存屏障模式
    FliConstant,                                  // FLI 常量
    SavedRegListWithStackAdj,                     // 带栈调整的保存寄存器列表
    NotEqualCompressedSavedIntegerRegisterPair,   // 不相等的压缩保存整数寄存器对
}
```

#### `OperandRestriction` - 操作数约束

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct OperandRestriction {
    pub multiple_of: Option<u64>,        // 必须是某个数的倍数
    pub min_max: Option<(i64, i64)>,    // 最小值和最大值范围
    pub forbidden_values: Vec<i64>,      // 禁止的值列表
    pub odd_only: Option<bool>,          // 是否只允许奇数
}
```

#### `MemoryAddressInfo` - 内存访问信息

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct MemoryAddressInfo {
    pub base_register_operand: Option<String>,  // 基址寄存器操作数名称
    pub base_register_fixed: Option<String>,    // 固定基址寄存器（如 "sp"）
    pub offset_operand: Option<String>,         // 偏移量操作数名称
}
```

#### `AssemblySyntax` - 汇编语法

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AssemblySyntax {
    Format(String),    // 标准格式字符串，如 "{rd}, {rs1}, {imm}"
    RustCode(String),  // 自定义 Rust 格式化代码（用于特殊指令）
}
```

### ISA 相关类型

#### `ISAExtension` - 指令集扩展

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ISAExtension {
    I,         // 基础整数指令集
    M,         // 整数乘除法扩展
    F,         // 单精度浮点扩展
    D,         // 双精度浮点扩展
    C,         // 压缩指令扩展
    V,         // 向量扩展
    B,         // 位操作扩展
    // ... 更多扩展，包括各种 Z 系列扩展
}
```

#### `ISABase` - 架构基础

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ISABase {
    RV32,      // 32 位 RISC-V
    RV64,      // 64 位 RISC-V
}
```

#### Operand

表示指令操作数：

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Operand {
    pub name: String,                           // 操作数名称
    pub operand_type: OperandType,              // 操作数类型
    pub bit_lengths: HashMap<ISABase, u8>,      // 不同架构下的位长
    pub restrictions: Option<OperandRestriction>, // 约束条件
}
```

#### OperandType

操作数类型枚举：

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum OperandType {
    IntReg,         // 整数寄存器
    FpReg,          // 浮点寄存器
    VecReg,         // 向量寄存器
    Immediate,      // 立即数
    UImmediate,     // 无符号立即数
    CSR,            // CSR 地址
    RoundingMode,   // 舍入模式
    FenceMode,      // 屏障模式
    // ... 其他类型
}
```

#### OperandRestriction

操作数约束：

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct OperandRestriction {
    pub min_value: Option<i64>,      // 最小值
    pub max_value: Option<i64>,      // 最大值
    pub multiple_of: Option<u64>,    // 倍数约束
    pub forbidden_values: Vec<i64>,  // 禁用值列表
    pub must_be_odd: bool,           // 必须为奇数
    pub must_be_non_zero: bool,      // 必须非零
}
```

### ISA 类型

#### ISAExtension

RISC-V 指令集扩展：

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ISAExtension {
    I,      // 基础整数指令
    M,      // 乘除扩展
    F,      // 单精度浮点
    D,      // 双精度浮点
    C,      // 压缩指令
    V,      // 向量扩展
    H,      // Hypervisor
    S,      // Supervisor
    // Z* 系列扩展
    Zba, Zbb, Zbc, Zbs,
    Zkn, Zknd, Zkne, Zknh,
    // ... 更多扩展
}
```

#### ISABase

架构基础：

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ISABase {
    RV32,   // 32位架构
    RV64,   // 64位架构
}
```

## 主要功能

### 1. YAML 解析器 (`parser.rs`)

#### 主解析函数

```rust
pub fn parse_insts_from_riscv_unified_db<P: AsRef<Path>>(
    riscv_unified_db_repo_path: P,
) -> Result<Vec<Instruction>, Box<dyn std::error::Error>>
```

**功能描述**：
- 扫描 `arch/inst` 目录下的所有扩展文件夹
- 解析每个扩展中的 YAML 指令文件
- 提取指令的基本信息：名称、长名称、描述
- 解析操作数编码信息和约束
- 确定指令支持的 ISA 基础架构

**解析流程**：
1. 遍历扩展目录 (如 `i/`, `m/`, `f/` 等)
2. 读取每个 YAML 文件
3. 解析 `YamlInstruction` 结构
4. 提取操作数变量和编码位置
5. 构建 `Instruction` 对象

### 2. 指令修复器 (`instruction_fixer.rs`)

#### 主修复函数

```rust
pub fn fix_instructions(instructions: &mut [Instruction])
```

**修复内容**：

- **操作数名称协调**: 将 YAML 中的操作数名称与汇编语法中的名称进行映射
- **汇编语法规范化**: 处理特殊指令的汇编格式
- **操作数类型推断**: 根据名称和模式自动推断操作数类型
- **特殊指令处理**: 为特定指令提供自定义修复逻辑

**特殊处理示例**：
```rust
// c.lui 指令使用自定义格式化代码
if name == "c.lui" {
    AssemblySyntax::RustCode(
        "format!(\"c.lui {}, 0x{:x}\", xd, imm.get() as u32 & 0xfffff)".to_string(),
    )
}
```

### 3. 操作数提取器 (`operand_extractor.rs`)

#### 主提取函数

```rust
pub fn extract_operands_from_asm_without_name(format: &str) -> HashSet<String>
```

**提取策略**：

1. **大括号操作数**: 提取 `{rd}`, `{rs1}`, `{imm}` 格式
2. **正则表达式匹配**: 处理非标准格式
3. **内存访问模式**: 识别 `imm(rs1)` 类型的内存寻址
4. **简单单词匹配**: 作为备用方案

**支持格式**：
- 标准格式: `{rd}, {rs1}, {imm}`
- 内存访问: `{imm}({rs1})`
- 索引寄存器: `rs1+1`, `vs2+1`
- 特殊操作数: `stack_adj`, `reg_list`

### 4. 报告生成器 (`report_generator.rs`)

#### 详细扩展报告

```rust
pub fn generate_detailed_extension_report(
    instructions: &[Instruction],
    output_path: &str,
) -> Result<(), Box<dyn std::error::Error>>
```

**报告内容**：
- 按扩展分组的指令统计
- ISA 基础架构兼容性分析
- 操作数使用统计和分布
- 操作数长度和约束分析

#### 内存寻址分析报告

**生成的报告包括**：
- 内存访问指令识别
- 基址寄存器分析
- 偏移量操作数统计
- 寻址模式分类


## 指令修复器

### 修复流程

指令修复器处理原始解析数据中的各种问题：

```rust
pub fn fix_instructions(instructions: &mut [Instruction]) {
    for instruction in instructions {
        fix_instruction(instruction);
    }
}

fn fix_instruction(instruction: &mut Instruction) {
    // 1. 修复汇编语法
    fix_assembly_syntax(instruction);
    
    // 2. 协调操作数名称
    reconcile_operand_names(instruction);
    
    // 3. 处理特殊指令
    handle_special_instructions(instruction);
    
    // 4. 生成内存访问信息
    generate_memory_access_info(instruction);
    
    // 5. 验证数据一致性
    validate_instruction_data(instruction);
}
```

### 汇编语法修复

```rust
fn generate_assembly_syntax(
    yaml_inst: &YamlInstruction,
    operands: &[Operand],
    instruction: &Instruction,
) -> AssemblySyntax {
    // 从 YAML 定义提取汇编格式
    let base_format = yaml_inst.assembly.clone()
        .unwrap_or_else(|| generate_default_assembly_format(instruction));
    
    // 修复常见的格式问题
    let fixed_format = fix_assembly_format_issues(&base_format);
    
    // 验证操作数匹配
    validate_operand_consistency(&fixed_format, operands);
    
    AssemblySyntax::Fixed(fixed_format)
}
```

### 操作数名称协调

```rust
fn reconcile_operand_names(
    instruction_operands: &mut [Operand],
    syntax_operands: &HashSet<String>,
) {
    let name_mapping = create_operand_name_mapping();
    
    for operand in instruction_operands {
        if !syntax_operands.contains(&operand.name) {
            // 查找匹配的名称
            if let Some(mapped_name) = find_matching_operand_name(
                &operand.name, 
                syntax_operands, 
                &name_mapping
            ) {
                operand.name = mapped_name;
            }
        }
    }
}

fn create_operand_name_mapping() -> HashMap<&'static str, Vec<&'static str>> {
    let mut mapping = HashMap::new();
    
    // 常见的操作数名称映射
    mapping.insert("rd", vec!["xd", "fd", "vd"]);
    mapping.insert("rs1", vec!["xs1", "fs1", "vs1"]);
    mapping.insert("rs2", vec!["xs2", "fs2", "vs2"]);
    mapping.insert("imm", vec!["offset", "immediate"]);
    
    mapping
}
```

### 特殊指令处理

```rust
fn handle_special_instruction(
    instruction: &mut Instruction,
    operands: &mut [Operand],
    final_syntax_operands: &mut HashSet<String>,
) {
    match instruction.name.as_str() {
        // C.MOP.N 指令特殊处理
        name if name.starts_with("c.mop.") => {
            fix_c_mop_n_instruction(instruction);
        }
        
        // ADD.UW 指令缺失操作数修复
        "add.uw" => {
            fix_add_uw_missing_operands(instruction);
        }
        
        // 内存访问指令的偏移量处理
        name if is_memory_instruction(name) => {
            fix_memory_instruction_operands(instruction, operands);
        }
        
        _ => {}
    }
}
```

## 报告生成器

### 详细扩展报告

```rust
pub fn generate_detailed_extension_report(
    instructions: &[Instruction],
    output_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut report = String::new();
    
    // 报告头部
    write_report_header(&mut report);
    
    // 按扩展分组统计
    let by_extension = group_instructions_by_extension(instructions);
    
    for (extension, ext_instructions) in by_extension {
        // 扩展概述
        write_extension_overview(&mut report, extension, &ext_instructions);
        
        // 指令表格
        generate_instruction_table(&mut report, &ext_instructions);
        
        // ISA 兼容性报告
        generate_isa_compatibility_report(&mut report, &ext_instructions);
        
        // 操作数使用报告
        generate_operand_usage_report(&mut report, &ext_instructions);
    }
    
    // 全局统计
    generate_global_statistics(&mut report, instructions);
    
    // 写入文件
    fs::write(output_path, report)?;
    Ok(())
}
```

### 内存寻址分析

```rust
pub fn generate_memory_addressing_summary(
    instructions: &[Instruction],
    output_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut report = String::new();
    
    // 过滤内存访问指令
    let memory_instructions: Vec<_> = instructions
        .iter()
        .filter(|inst| inst.memory_access.is_some())
        .collect();
    
    write!(report, "# RISC-V 指令中的基址/偏移占位符汇总\n\n");
    write!(report, "生成自指令定义（{}）\n\n", chrono::Utc::now().format("%Y-%m-%d"));
    
    // 按寻址模式分类
    let by_addressing_mode = classify_by_addressing_mode(&memory_instructions);
    
    for (mode, instructions) in by_addressing_mode {
        write_addressing_mode_section(&mut report, mode, &instructions);
    }
    
    fs::write(output_path, report)?;
    Ok(())
}
```
