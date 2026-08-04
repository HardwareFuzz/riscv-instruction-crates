# riscv-instruction-types

`riscv-instruction-types` 提供了 RISC-V 指令库的所有基础类型定义，包括寄存器类型、立即数类型、配置类型和各种 trait。

## 📋 目录


<!-- @import "[TOC]" {cmd="toc" depthFrom=1 depthTo=6 orderedList=false} -->

<!-- code_chunk_output -->

- [riscv-instruction-types](#riscv-instruction-types)
  - [📋 目录](#-目录)
  - [概述](#概述)
  - [核心类型](#核心类型)
    - [类型层次结构](#类型层次结构)
  - [寄存器类型](#寄存器类型)
    - [基础寄存器类型](#基础寄存器类型)
      - [IntegerRegister](#integerregister)
      - [FloatingPointRegister](#floatingpointregister)
      - [VectorRegister](#vectorregister)
    - [特殊寄存器类型](#特殊寄存器类型)
      - [SavedIntegerRegister](#savedintegerregister)
      - [CompressedIntegerRegister](#compressedintegerregister)
      - [CompressedSavedIntegerRegister](#compressedsavedintegerregister)
      - [CompressedFloatingPointRegister](#compressedfloatingpointregister)
      - [NotEqualCompressedSavedIntegerRegisterPair](#notequalcompressedsavedintegerregisterpair)
  - [立即数类型](#立即数类型)
    - [参数化立即数](#参数化立即数)
      - [Immediate<BITS, MEM_AWARE>](#immediatebits-mem_aware)
      - [UImmediate<BITS, MEM_AWARE>](#uimmediatebits-mem_aware)
    - [立即数的内存感知性](#立即数的内存感知性)
  - [配置系统](#配置系统)
    - [RandomConfig](#randomconfig)
    - [RegisterOperandConfig](#registerconfig)
    - [MemoryAccessConfig](#memconfig)
    - [CsrSelectionConfig](#csrconfig)
    - [边界值概率配置](#边界值概率配置)
    - [浮点标志捕获配置](#浮点标志捕获配置)
  - [特殊类型](#特殊类型)
    - [CSRAddress](#csraddress)
    - [RoundingMode](#roundingmode)
    - [FenceMode](#fencemode)
    - [FliConstant](#fliconstant)
    - [SavedRegListWithStackAdj<XLEN>](#savedreglistwithstackadjxlen)
  - [Trait 系统](#trait-系统)
    - [Random Trait](#random-trait)
    - [RandomGenerationError](#randomgenerationerror)
    - [ValidatedValue Trait](#validatedvalue-trait)
    - [MemoryAware Trait](#memoryaware-trait)
    - [RandomInstructionSequence Trait](#randominstructionsequence-trait)
    - [NumericOperandMutation Trait](#numericoperandmutation-trait)
    - [MemoryAccessInstruction Trait](#memoryaccessinstruction-trait)
  - [序列化支持](#序列化支持)
    - [可序列化的类型](#可序列化的类型)
    - [序列化格式](#序列化格式)
    - [应用场景](#应用场景)
  - [伪指令系统](#伪指令系统)
    - [PseudoInstruction 枚举](#pseudoinstruction-枚举)
    - [LoadImmediatePurpose 枚举](#loadimmediatepurpose-枚举)
  - [指令序列](#指令序列)
    - [InstructionSequence<T>](#instructionsequencet)
    - [序列序列化](#序列序列化)
    - [序列操作](#序列操作)

<!-- /code_chunk_output -->



## 概述

`riscv-instruction-types` 是整个指令库的基础类型库，它定义了：

- **类型安全的寄存器**: 整数、浮点、向量等寄存器类型
- **参数化立即数**: 支持不同位宽的立即数类型，支持内存感知
- **配置系统**: 随机生成和约束配置
- **验证机制**: 编译期和运行期的值验证
- **随机生成**: 约束感知的随机值生成
- **伪指令支持**: 完整的 RISC-V 伪指令系统
- **指令序列**: 支持多指令序列生成

## 核心类型

### 类型层次结构

```
基础类型
├── 寄存器类型
│   ├── IntegerRegister (x0-x31)
│   ├── FloatingPointRegister (f0-f31)
│   ├── VectorRegister (v0-v31)
│   ├── SavedIntegerRegister (s0-s11)
│   ├── CompressedIntegerRegister (x8-x15)
│   ├── CompressedFloatingPointRegister (f8-f15)
│   ├── CompressedSavedIntegerRegister (s0-s7)
│   └── NotEqualCompressedSavedIntegerRegisterPair
├── 立即数类型
│   ├── Immediate<BITS, MEM_AWARE> (有符号)
│   └── UImmediate<BITS, MEM_AWARE> (无符号)
├── 配置类型
│   ├── RandomConfig (全局配置)
│   ├── RegisterOperandConfig (寄存器约束)
│   └── MemoryAccessConfig (内存配置)
├── 特殊类型
│   ├── CSRAddress (CSR 地址)
│   ├── RoundingMode (舍入模式)
│   ├── FenceMode (屏障模式)
│   ├── FliConstant (浮点立即数常量)
│   └── SavedRegListWithStackAdj<XLEN> (栈操作寄存器列表)
└── 伪指令和序列
    ├── PseudoInstruction (伪指令)
    └── InstructionSequence<T> (指令序列)
```

## 寄存器类型

### 基础寄存器类型

#### IntegerRegister

表示 RISC-V 整数寄存器 (x0-x31)：

```rust
use riscv_instruction_types::IntegerRegister;

// 创建整数寄存器
let x1 = IntegerRegister::new(1)?;        // x1 寄存器
let x0 = IntegerRegister::new(0)?;        // x0 (零寄存器)
let x31 = IntegerRegister::new(31)?;      // x31 寄存器

// 越界会返回错误
let invalid = IntegerRegister::new(32);   // 错误: 超出范围

// 获取寄存器编号
assert_eq!(x1.get(), 1);

// 显示格式
println!("{}", x1);                       // 输出: x1
```

#### FloatingPointRegister

表示 RISC-V 浮点寄存器 (f0-f31)：

```rust
use riscv_instruction_types::FloatingPointRegister;

let f0 = FloatingPointRegister::new(0)?;
let f31 = FloatingPointRegister::new(31)?;

println!("{}", f0);                       // 输出: f0
```

#### VectorRegister

表示 RISC-V 向量寄存器 (v0-v31)：

```rust
use riscv_instruction_types::VectorRegister;

let v0 = VectorRegister::new(0)?;
let v31 = VectorRegister::new(31)?;

println!("{}", v0);                       // 输出: v0
```

### 特殊寄存器类型

#### SavedIntegerRegister

表示 RISC-V 调用约定中的保存寄存器 (s0-s11)：

```rust
use riscv_instruction_types::SavedIntegerRegister;

// s0-s11 的索引范围是 0-11
let s0 = SavedIntegerRegister::new(0)?;   // s0
let s1 = SavedIntegerRegister::new(1)?;   // s1
let s11 = SavedIntegerRegister::new(11)?; // s11

println!("{}", s0);                       // 输出: s0
```

#### CompressedIntegerRegister

表示压缩指令中使用的整数寄存器 (x8-x15)：

```rust
use riscv_instruction_types::CompressedIntegerRegister;

let cx8 = CompressedIntegerRegister::new(8)?;
let cx15 = CompressedIntegerRegister::new(15)?;

// x0-x7, x16-x31 不能用于压缩指令
let invalid = CompressedIntegerRegister::new(0);  // 错误

println!("{}", cx8);                      // 输出: x8
```

#### CompressedSavedIntegerRegister

表示压缩指令中的保存寄存器 (s0-s7)：

```rust
use riscv_instruction_types::CompressedSavedIntegerRegister;

// s0-s7 的索引范围是 0-7
let cs0 = CompressedSavedIntegerRegister::new(0)?;  // s0
let cs7 = CompressedSavedIntegerRegister::new(7)?;  // s7

println!("{}", cs0);                      // 输出: s0
```

#### CompressedFloatingPointRegister

表示压缩指令中的浮点寄存器 (f8-f15)：

```rust
use riscv_instruction_types::CompressedFloatingPointRegister;

let cf8 = CompressedFloatingPointRegister::new(8)?;
let cf15 = CompressedFloatingPointRegister::new(15)?;

println!("{}", cf8);                      // 输出: f8
```

#### NotEqualCompressedSavedIntegerRegisterPair

表示两个不相等的压缩保存寄存器对：

```rust
use riscv_instruction_types::NotEqualCompressedSavedIntegerRegisterPair;

// 随机生成两个不相等的寄存器
let mut rng = rand::rng();
let config = RandomConfig::new();
let pair = NotEqualCompressedSavedIntegerRegisterPair::random_with_rng(&mut rng, &config);

println!("{}", pair);                     // 输出: s1, s3 (例子)
```

## 立即数类型

### 参数化立即数

立即数类型使用 const generic 参数来指定位宽和内存感知性：

#### Immediate<BITS, MEM_AWARE>

有符号立即数，支持正负值，可选内存感知：

```rust
use riscv_instruction_types::Immediate;

// 12位有符号立即数 (-2048 到 2047)
let imm12_pos = Immediate::<12>::new(100)?;
let imm12_neg = Immediate::<12>::new(-100)?;
let imm12_max = Immediate::<12>::new(2047)?;
let imm12_min = Immediate::<12>::new(-2048)?;

// 超出范围会返回错误
let invalid = Immediate::<12>::new(2048);   // 错误

// 内存感知的立即数 (用于地址偏移等)
let mem_offset = Immediate::<12, true>::new(512)?;

// 常用的立即数位宽
let imm5 = Immediate::<5>::new(15)?;        // 5位: -16 到 15
let imm7 = Immediate::<7>::new(63)?;        // 7位: -64 到 63
let imm20 = Immediate::<20>::new(1000)?;    // 20位: -524288 到 524287

// 获取值
assert_eq!(imm12_pos.get(), 100);
println!("{}", imm12_pos);                  // 输出: 100
```

#### UImmediate<BITS, MEM_AWARE>

无符号立即数，仅支持非负值，可选内存感知：

```rust
use riscv_instruction_types::UImmediate;

// 5位无符号立即数 (0 到 31)
let uimm5 = UImmediate::<5>::new(31)?;
let uimm5_zero = UImmediate::<5>::new(0)?;

// 负值会返回错误
let invalid = UImmediate::<5>::new(-1);     // 错误

// 内存感知的无符号立即数
let mem_uimm = UImmediate::<6, true>::new(32)?;

// 常用的无符号立即数
let uimm6 = UImmediate::<6>::new(63)?;      // 6位: 0 到 63
let uimm12 = UImmediate::<12>::new(4095)?;  // 12位: 0 到 4095

// 获取值和显示
assert_eq!(uimm5.get(), 31);
println!("{}", uimm5);                      // 输出: 31
```

### 立即数的内存感知性

内存感知的立即数在随机生成时会考虑内存配置的约束：

```rust
use riscv_instruction_types::{Immediate, MemoryAccessConfig, RandomConfig, MemoryAware};

// 检查是否内存感知
assert_eq!(Immediate::<12>::is_memory_aware(), false);
assert_eq!(Immediate::<12, true>::is_memory_aware(), true);

// 配置内存感知的随机生成
let memory_access_config = MemoryAccessConfig {
    memory_offset_immediate_range: (-512, 511),
    ..MemoryAccessConfig::new()
};

let config = RandomConfig {
    memory_access_config,
    ..RandomConfig::new()
};

let mut rng = rand::rng();
let mem_aware_imm = Immediate::<12, true>::random_with_rng(&mut rng, &config);
```

## 配置系统

配置系统提供了灵活的约束和参数设置机制，用于控制随机生成行为。

### RandomConfig

全局随机生成配置：

建议直接按完整 asm 指令理解 `RandomConfig` 的各个子配置：

- `add x10, x11, x12`: `register_operand_config` 控制 `x10/x11/x12`
- `lw x10, 16(x8)`: `register_operand_config` 控制目标寄存器 `x10`；`memory_access_config` 控制基址寄存器 `x8`、偏移 `16`，以及前置 `li x8, <addr>` 里的 `<addr>`
- `csrrw x10, mstatus, x11`: `csr_selection_config` 控制 `mstatus` 这个 CSR 操作数字段可能出现哪些 CSR 名称
- `fadd.s f0, f1, f2`: `floating_point_execution_config.fflags_initial_values` 控制目标前的
  sticky baseline，以及目标后的原子 capture+restore

```rust
use riscv_instruction_types::{RandomConfig, RegisterOperandConfig, MemoryAccessConfig};

// 创建默认配置
let default_config = RandomConfig::new();

// 创建自定义配置
let custom_config = RandomConfig {
    register_operand_config: RegisterOperandConfig {
        integer_register_number_range: (8, 15),
        ..RegisterOperandConfig::new()
    },
    memory_access_config: MemoryAccessConfig {
        memory_base_address_range: (0x10000, 0x20000),
        ..MemoryAccessConfig::new()
    },
    ..RandomConfig::new()
};
```

### RegisterOperandConfig

把它理解成“主指令寄存器操作数字段”的编号过滤器。
例如：

- 在 `add x10, x11, x12` 中，它控制 `x10/x11/x12`
- 在 `lw x10, 16(x8)` 中，它控制目标寄存器 `x10`
- 在 `fadd.s f0, f1, f2` 中，它控制 `f0/f1/f2`

它不控制专门的访存基址寄存器包装类型，因此不负责 `lw x10, 16(x8)` 里的 `x8`。

默认整数角色互不混淆：`x5..x6` 是 memory-base 区，`x7` 是只记录、不比较的结果区，`x8..x31` 是普通
可比较 operand/helper 区。record-only 与另外两类区间的任何重叠都会被 `RandomConfig::validate()` 拒绝。
普通 operand 与 memory base 仅在压缩指令等编码约束确有需要时允许显式重叠。

```rust
use riscv_instruction_types::RegisterOperandConfig;

let register_operand_config = RegisterOperandConfig {
    integer_register_number_range: (8, 15),        // 例如限制 `add x10, x11, x12` 里的 `x10/x11/x12`
    record_only_integer_register_number_range: (7, 7), // 动态结果只记录，不比较或反馈
    floating_point_register_number_range: (0, 7),  // 例如限制 `fadd.s f0, f1, f2` 里的 `f0/f1/f2`
    vector_register_number_range: (16, 31),        // 例如限制 `vadd.vv v8, v9, v10` 里的 `v8/v9/v10`
};

// 获取配置值
let (start, end) = register_operand_config.integer_register_number_range;
let record_only = register_operand_config.record_only_integer_register_number_range;
assert_eq!(start, 8);
assert_eq!(end, 15);
```

### MemoryAccessConfig

围绕完整访存指令 `lw x10, 16(x8)` 来看：

- `memory_base_address_range` 控制前置 `li x8, <addr>` 里的 `<addr>`
- `memory_offset_immediate_range` 控制 `16`
- `memory_base_register_number_range` 控制 `x8`
- `address_patterns` 显式区分普通对齐、窗口两端、cache-line/page edge，以及 deliberate
  misaligned/cache-line/page split 场景
- `cache_block_size_bytes` 是 CBO 执行所需的显式平台属性

这些字段只处理访存专用语义，不负责目标寄存器 `x10`。生成器同时验证 base、effective
address 和完整最后字节都在窗口内；不会只检查 `li` 的值。

```rust
use riscv_instruction_types::{MemoryAccessConfig, MemoryAddressPattern};

let memory_access_config = MemoryAccessConfig {
    memory_base_address_range: (0x10000, 0x20000),     // 控制前置 `li x8, <addr>` 里的 `<addr>`
    memory_offset_immediate_range: (-512, 511),        // 控制 `lw x10, 16(x8)` 里的 `16`
    memory_base_register_number_range: (8, 15),        // 控制 `lw x10, 16(x8)` 里的 `x8`
    address_patterns: vec![MemoryAddressPattern::AlignedInterior,
                           MemoryAddressPattern::CacheLineEdge,
                           MemoryAddressPattern::PageEdge,
                           MemoryAddressPattern::MisalignedInterior,
                           MemoryAddressPattern::CacheLineSplit,
                           MemoryAddressPattern::PageSplit],
    cache_block_size_bytes: Some(64),
};

// 完整的 MemoryAccessConfig 结构
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MemoryAccessConfig {
    pub memory_base_address_range: (u64, u64),          // 前置 `li x8, <addr>` 里 `<addr>` 的范围
    pub memory_offset_immediate_range: (i64, i64),      // `lw x10, 16(x8)` 里 `16` 的范围
    pub memory_base_register_number_range: (u8, u8),    // `lw x10, 16(x8)` 里 `x8` 的编号范围
    pub address_patterns: Vec<MemoryAddressPattern>,
    pub cache_block_size_bytes: Option<u32>,
}

// 注意：`memory_base_register_number_range` 用于访存基址寄存器包装类型，
// 不影响 `RegisterOperandConfig` 对 `lw x10, 16(x8)` 里目标寄存器 `x10` 的控制
```

### LrScExecutionConfig

LR/SC 的地址安全与结果策略是两层合同。`MemoryAccessConfig` 只保证目标地址自然对齐且完整 footprint
位于可访问窗口；它不能保证 SC 成功，也不能假定某个未配对 SC 必然对应希望测试的结果。

```rust
use riscv_instruction_types::{LrScExecutionConfig, StoreConditionalScenario};

let lr_sc_execution_config = LrScExecutionConfig {
    store_conditional_scenarios: vec![
        StoreConditionalScenario::ConstrainedLoopEventuallySucceeds,
        StoreConditionalScenario::ForcedFailureByInterveningSc,
    ],
    // 下面两个 capability 是 constrained-success loop 的执行环境合同。
    eventuality_region: true,
    reservation_set_has_no_external_writers: true,
    // forced-failure helper SC 与 target SC 之间，trap handler 不会插入新的 LR。
    trap_handlers_preserve_forced_failure: true,
};
```

具体 sequence 规则：

- 所有 `lr.w/lr.d` 及其 aq/rl variants 都携带 typed operation/width metadata；target 后紧跟同宽
  `sc.* x0, x0, (base)`，无论 helper 成败都会清除本 hart reservation；
- `ConstrainedLoopEventuallySucceeds` 生成 `label:; lr.*; <target sc.*>; bnez xd, label`。`xd` 会在
  caller 给定的 integer operand range 内选择非零且与 base/data source 分离的寄存器；找不到就报错；
- `ForcedFailureByInterveningSc` 在 target 前生成同地址同宽的 `lr.*` 和 helper `sc.*`。因为 target 与
  最新 LR 之间已经存在另一条 SC，Zalrsc 要求 target SC 失败；
- 空 scenario 域不会补成任意失败路径，eventual-success 缺 eventuality/no-writer capability、或
  forced-failure 缺 trap-handler capability 时都在生成前返回错误。

该模型覆盖单 hart success 与规范必败的 intervening-SC 关系。上层 testcase 拓扑已经另外实现六种
确定性跨 hart writer：同地址及显式 64B/128B reservation region 内不同地址的普通 store、AMO 和
成功 SC。它们不改变这个单 hart 配置的含义。多 hart 层另外为原始 typed WRS.STO 实现了
`LR.W reservation + external plain-store + finite writer delay`；WRS.NTO 仍使用 supervisor-TW trap
保证退出。连续竞争、停止干扰后的 progress、无先前 LR 以及 LR/SC 地址/宽度不匹配仍需继续补齐。

### CsrSelectionConfig

把它理解成 CSR 指令里 “CSR 名称那个槽位” 的过滤器。
例如在 `csrrw x10, mstatus, x11` 里，它控制的就是 `mstatus` 这个位置允许出现哪些 CSR。

```rust
use riscv_instruction_types::CsrSelectionConfig;

// 创建默认配置（所有域默认关闭）
let default_csr_config = CsrSelectionConfig::new();

// 创建自定义配置
let custom_csr_config = CsrSelectionConfig {
    machine_csr_operands_enabled: true,               // 允许 `csrrw x10, mstatus, x11` 里的 `mstatus`
    supervisor_csr_operands_enabled: false,           // 禁止 `satp/sstatus/...` 出现在 CSR 槽位
    hypervisor_csr_operands_enabled: false,           // 禁止 `hstatus/hgatp/...`
    virtual_supervisor_csr_operands_enabled: false,   // 禁止 `vsstatus/vsatp/...`
    rnmi_csr_operands_enabled: false,                 // 禁止 `mnstatus/mnepc/...`
    floating_csr_operands_enabled: true,              // 允许 `fflags/frm/fcsr`
    vector_csr_operands_enabled: false,               // 禁止 `vtype/vl/...`
    debug_csr_operands_enabled: false,                // 禁止 `dcsr/dpc/...`
};

// 完整的 CsrSelectionConfig 结构
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct CsrSelectionConfig {
    pub machine_csr_operands_enabled: bool,               // 允许 `mstatus/mtvec/mepc/...` 出现在 CSR 槽位
    pub supervisor_csr_operands_enabled: bool,            // 允许 `satp/sstatus/stvec/...`
    pub hypervisor_csr_operands_enabled: bool,            // 允许 `hstatus/hgatp/...`
    pub virtual_supervisor_csr_operands_enabled: bool,    // 允许 `vsstatus/vsatp/...`
    pub rnmi_csr_operands_enabled: bool,                  // 允许 `mnstatus/mncause/...`
    pub floating_csr_operands_enabled: bool,              // 允许 `fflags/frm/fcsr`
    pub vector_csr_operands_enabled: bool,                // 允许 `vtype/vl/vstart/...`
    pub debug_csr_operands_enabled: bool,                 // 允许 `dcsr/dpc/dscratch*`
}

// 应用场景：控制 `csrrw x10, <csr>, x11` 里的 `<csr>`
let config = RandomConfig {
    csr_selection_config: custom_csr_config,
    ..RandomConfig::new()
};
```

**支持的特权域**：
- **Machine CSRs**: `mstatus`, `mtvec`, `mepc`, `mcause`, `mtval`, `mip`, `mie` 等
- **Supervisor CSRs**: `sstatus`, `stvec`, `sepc`, `scause`, `stval`, `sip`, `sie`, `satp` 等
- **Hypervisor CSRs**: `hstatus`, `hedeleg`, `hideleg`, `hgatp`, `htval`, `htinst` 等
- **Virtual Supervisor CSRs**: `vsstatus`, `vsie`, `vstvec`, `vsscratch`, `vsepc`, `vscause` 等
- **RNMI CSRs**: 可恢复的不可屏蔽中断相关 CSR
- **Floating CSRs**: `fflags`, `frm`, `fcsr`
- **Vector CSRs**: `vstart`, `vxsat`, `vxrm`, `vcsr`, `vl`, `vtype`, `vlenb` 等
- **Debug CSRs**: `dcsr`, `dpc`, `dscratch0`, `dscratch1` 等

### 边界值概率配置

`RandomConfig` 支持配置边界值生成概率，用于让完整指令更容易落在边缘输入上。
例如：

- `lw x10, 0(x8)` 比一个随机大偏移更容易出现
- `addi x10, x11, -2048` 和 `addi x10, x11, 2047` 更容易出现
- 浮点相关生成更容易抽到 `+0`、`-0`、`inf`、`nan`

```rust
use riscv_instruction_types::RandomConfig;

// 默认配置：边界值概率为 0.2 (20%)
let default_config = RandomConfig::new();
assert_eq!(default_config.edge_case_probability, 0.2);

// 自定义边界值概率
let high_boundary_config = RandomConfig {
    edge_case_probability: 0.5,
    ..RandomConfig::new()
};  // 50% 概率生成边界值

// 完全禁用边界值
let no_boundary_config = RandomConfig {
    edge_case_probability: 0.0,
    ..RandomConfig::new()
};  // 0% 概率

// 强制边界值
let all_boundary_config = RandomConfig {
    edge_case_probability: 1.0,
    ..RandomConfig::new()
};  // 100% 概率

// 应用于立即数生成
let mut rng = rand::rng();
for _ in 0..20 {
    let imm = Immediate::<12, true>::random_with_rng(&mut rng, &high_boundary_config)?;
    // 约 50% 的立即数将是边界值 (MIN, MAX, 0, ±1)
}
```

**边界值类型**：
- `MIN`: 类型的最小值
- `MAX`: 类型的最大值
- `ZERO`: 零值
- `MIN + 1`: 最小值加一
- `MAX - 1`: 最大值减一

### 浮点标志捕获配置

配置每条浮点主指令的 5-bit `fflags` 初值域。以 static-rm `fadd.s` 为例：

- `csrrs x28, fflags, x0`
- `csrrwi x0, fflags, <initial>`
- `fadd.s f0, f1, f2, rne`
- `csrrw x29, fflags, x28`

```rust
use riscv_instruction_types::{FloatingPointExecutionConfig, RandomConfig};

// 建立 clear、单 flag 和全 sticky 的显式初值域
let config_with_fflags = RandomConfig {
    floating_point_execution_config: FloatingPointExecutionConfig {
        fflags_initial_values: vec![0, 1, 2, 4, 8, 16, 31],
        ..FloatingPointExecutionConfig::default()
    },
    ..RandomConfig::new()
};

// 与本节相关的 RandomConfig 字段摘录
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RandomConfig {
    pub isa_profile: IsaProfile,
    pub memory_access_config: MemoryAccessConfig,
    pub lr_sc_execution_config: LrScExecutionConfig,
    pub register_operand_config: RegisterOperandConfig,
    pub register_dependency_config: RegisterDependencyConfig,
    pub vector_register_dependency_config: RegisterDependencyConfig,
    pub floating_point_execution_config: FloatingPointExecutionConfig,
    pub vector_execution_config: VectorExecutionConfig,
    pub csr_selection_config: CsrSelectionConfig,        // 控制 `csrrw x10, <csr>, x11` 里的 `<csr>`
    pub edge_case_probability: f64,                      // 让完整指令更偏向边界操作数的概率
}
```

### 向量操作数初始化配置

`VectorExecutionConfig` 不仅声明 VLEN/ELEN、SEW/LMUL 和运行时 vector state，还必须显式声明
vector operand 的原始值域。生成器会按每个 operand 的 EEW/EMUL 构造整个物理 register group，
先把字节写到私有 scratch，再用 `vl1re8.v` 在目标前逐寄存器装载；destination 同样初始化，
使 accumulator、tail-undisturbed、mask-undisturbed 和部分写结果不再继承前一条指令的状态。

```rust
use riscv_instruction_types::{
    MemoryAccessConfig, RandomConfig, RegisterOperandConfig, VectorExecutionConfig, VectorLmul,
    VectorMaskPattern, VectorOperandValuePattern, VectorRegisterGroupRelationship,
    VectorStartStrategy,
};

let vector_config = RandomConfig {
    // 给 vector staging helper 留出至少两个非零、且不属于普通 operand/base 域的整数寄存器。
    register_operand_config: RegisterOperandConfig {
        integer_register_number_range: (1, 20),
        ..RegisterOperandConfig::new()
    },
    memory_access_config: MemoryAccessConfig {
        memory_base_address_range: (0x1000_0000, 0x2000_0000),
        ..MemoryAccessConfig::new()
    },
    vector_execution_config: VectorExecutionConfig {
        state_enabled: true,
        vlen_bits: 128,
        elen_bits: 64,
        sew_bits: vec![8, 16, 32, 64],
        lmul_values: vec![VectorLmul::M1, VectorLmul::M2, VectorLmul::M4],
        active_element_count_range: (1, 8),
        vstart_strategies: vec![VectorStartStrategy::Zero],
        mask_patterns: vec![VectorMaskPattern::AllActive,
                            VectorMaskPattern::SparseAlternating],
        register_group_relationships: vec![
            VectorRegisterGroupRelationship::Disjoint,
            VectorRegisterGroupRelationship::SourcesAlias,
            VectorRegisterGroupRelationship::SourcesOverlap,
            VectorRegisterGroupRelationship::AllOperandsAlias,
            VectorRegisterGroupRelationship::DestinationAliasesSource,
            VectorRegisterGroupRelationship::DestinationOverlapsLowSource,
            VectorRegisterGroupRelationship::DestinationOverlapsHighSource,
            VectorRegisterGroupRelationship::DestinationIsV0,
        ],
        operand_value_patterns: vec![
            VectorOperandValuePattern::Zero,
            VectorOperandValuePattern::One,
            VectorOperandValuePattern::AllOnes,
            VectorOperandValuePattern::SignedMinimum,
            VectorOperandValuePattern::SignedMaximum,
            VectorOperandValuePattern::AlternatingBitsLow,
            VectorOperandValuePattern::AlternatingBitsHigh,
            VectorOperandValuePattern::LaneIndex,
            VectorOperandValuePattern::ReverseLaneIndex,
            VectorOperandValuePattern::WalkingOne,
            VectorOperandValuePattern::RoundingTie,
            VectorOperandValuePattern::RandomBits,
        ],
        // 128-bit VLEN 至少需要 16 字节；该区间不得与普通 memory envelope 重叠。
        operand_scratch_memory_address_range: Some((0x8000_4000, 0x8000_400f)),
        ..VectorExecutionConfig::default()
    },
    ..RandomConfig::new()
};
```

空 `operand_value_patterns`、重复策略、缺失或过小的 scratch memory、非法 VLEN、scratch memory 与普通
memory envelope 重叠、或无法从普通可比较整数域临时租到两个未被目标占用的 helper register，都会返回
错误，不会自动补策略、扩大寄存器范围或改写调用者配置。record-only 整数域永远不能用于这些 helper。
indexed offset operand 仍由 `index_patterns` 初始化，mask operand 仍由 `mask_patterns` 初始化。

`register_group_relationships` 也是显式域。`SourcesAlias` 只允许相同 EEW/shape 的完整 source alias；
`SourcesOverlap` 允许相同 EEW source groups 的非完全重叠，`AllOperandsAlias` 要求所有 encoded groups
共享同一 shape 和起始寄存器；destination/source 则分别遵循同 EEW alias、
narrow destination 与 wide source 同低端、wide destination 与 EMUL≥1 source 同高端三条基础规则。
slide-up、gather、compress、indexed segment load、部分 mask 指令和 vector crypto 的额外 reserved encoding
会逐 opcode 拒绝。某种关系对目标没有合法布局时直接返回错误，不会退回 `Disjoint`。
`DestinationIsV0` 额外区分 concrete `vm`：unmasked data destination 可以从 `v0` 开始；读取 `v0`
source mask 时只有 mask result 或 reduction scalar result 允许覆盖它，更具体的 opcode 禁止规则优先。

跨指令标量和向量依赖使用两个独立的 `RegisterDependencyConfig`。二者都要求显式的 pattern、比例和
chain range，不能互相补默认值。向量 testcase pipeline 可通过
`InstructionSequenceHints::sequence_vector_type_immediate` 读取 VSET helper 的 typed `vtypei`，再调用
`vector_register_group_operands` 重建 encoded group，或调用
`vector_register_group_layout_is_legal` 以同一套 EEW/EMUL 和 reserved-overlap 规则验证改写后的布局。
这些接口避免 downstream 从汇编字符串猜测 SEW/LMUL。

## 特殊类型

### CSRAddress

控制状态寄存器地址：

```rust
use riscv_instruction_types::CSRAddress;

// 创建 CSR 地址
let mstatus = CSRAddress::new(0x300)?;      // mstatus 寄存器
let mcause = CSRAddress::new(0x342)?;       // mcause 寄存器

// CSR 地址范围: 0x000-0xFFF
println!("{}", mstatus);                    // 输出: 0x300
```

### RoundingMode

浮点舍入模式：

```rust
use riscv_instruction_types::RoundingMode;

// 创建舍入模式 (0-7)
let rne = RoundingMode::new(0)?;    // Round to Nearest, ties to Even
let rtz = RoundingMode::new(1)?;    // Round towards Zero
let rdn = RoundingMode::new(2)?;    // Round Down
let rup = RoundingMode::new(3)?;    // Round Up
let rmm = RoundingMode::new(4)?;    // Round to Nearest, ties to Max Magnitude
let dyn_rm = RoundingMode::new(5)?; // Dynamic rounding mode

println!("{}", rne);                // 输出: rne
println!("{}", rtz);                // 输出: rtz
println!("{}", rdn);                // 输出: rdn
println!("{}", rup);                // 输出: rup
println!("{}", rmm);                // 输出: rmm
println!("{}", dyn_rm);             // 输出: dyn
```

### FenceMode

内存屏障模式：

```rust
use riscv_instruction_types::FenceMode;

// 创建 Fence 模式 (1-15, 禁止0)
let fence_w = FenceMode::new(1)?;     // Write fence
let fence_r = FenceMode::new(2)?;     // Read fence
let fence_rw = FenceMode::new(3)?;    // Read-Write fence
let fence_o = FenceMode::new(4)?;     // Output fence
let fence_i = FenceMode::new(8)?;     // Instruction fence
let fence_io = FenceMode::new(12)?;   // Input-Output fence

println!("{}", fence_w);              // 输出: w
println!("{}", fence_r);              // 输出: r
println!("{}", fence_rw);             // 输出: rw
println!("{}", fence_io);             // 输出: iorw
```

### FliConstant

RISC-V "Zfa" 扩展中 `fli` 指令可以加载的32个硬件常量：

```rust
use riscv_instruction_types::FliConstant;

// 所有可用的浮点立即数常量
let neg_one = FliConstant::NegativeOne;     // -1.0
let min_norm = FliConstant::MinNormal;      // 最小正规数
let quarter = FliConstant::Point25;         // 0.25
let half = FliConstant::Point5;             // 0.5
let one = FliConstant::One;                 // 1.0
let two = FliConstant::Two;                 // 2.0
let inf = FliConstant::PositiveInfinity;    // +inf
let nan = FliConstant::NaN;                 // NaN

// 十六进制浮点常量
let pow_n16 = FliConstant::PowerOfTwoN16;   // 0x1.0p-16
let pow_15 = FliConstant::PowerOfTwo15;     // 32768.0

println!("{}", neg_one);                    // 输出: -1.0
println!("{}", min_norm);                   // 输出: min
println!("{}", pow_n16);                    // 输出: 0x1.0p-16
println!("{}", inf);                        // 输出: inf
```

### SavedRegListWithStackAdj<XLEN>

用于 RISC-V 栈操作指令的寄存器列表和栈调整量：

```rust
use riscv_instruction_types::{SavedRegListWithStackAdj, SavedRegListWithStackAdjRv32, SavedRegListWithStackAdjRv64};

// RV32 架构的寄存器列表
let rv32_list = SavedRegListWithStackAdjRv32::new(3, 64)?;  // {ra, s0-s3}, 64字节栈
println!("{}", rv32_list);                   // 输出: {ra, s0-s3}, 64

// RV64 架构的寄存器列表
let rv64_list = SavedRegListWithStackAdjRv64::new(5, 96)?;  // {ra, s0-s5}, 96字节栈
println!("{}", rv64_list);                   // 输出: {ra, s0-s5}, 96

// 只有 ra 的情况
let ra_only = SavedRegListWithStackAdjRv32::ra_only(32)?;
println!("{}", ra_only);                     // 输出: {ra}, 32

// 获取信息
assert_eq!(rv32_list.register_count(), 5);  // ra + s0-s3
assert_eq!(rv32_list.is_ra_only(), false);
assert_eq!(ra_only.is_ra_only(), true);

// 验证栈调整量是否有效
assert!(rv32_list.is_valid_combination());
let valid_adjustments = rv32_list.valid_stack_adjustments();
println!("有效的栈调整量: {:?}", valid_adjustments);

// 错误处理
let invalid = SavedRegListWithStackAdjRv32::new(10, 64); // s10 被禁用
assert!(invalid.is_err());

let invalid_stack = SavedRegListWithStackAdjRv32::new(3, 17); // 栈大小无效
assert!(invalid_stack.is_err());
```

## Trait 系统

### Random Trait

提供约束感知的随机生成功能，返回 `Result` 类型以支持错误处理：

```rust
use riscv_instruction_types::{Random, RandomConfig, RandomGenerationError, IntegerRegister};

// Random trait 定义（最新版本）
pub trait Random {
    type Output;
    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig
    ) -> Result<Self::Output, RandomGenerationError>;
}

// 使用示例
let mut rng = rand::rng();
let config = RandomConfig::new();

// 返回 Result，需要处理错误
let random_reg = IntegerRegister::random_with_rng(&mut rng, &config)?;
let random_imm = Immediate::<12>::random_with_rng(&mut rng, &config)?;

// 错误处理模式
match IntegerRegister::random_with_rng(&mut rng, &config) {
    Ok(reg) => println!("生成的寄存器: {}", reg),
    Err(e) => eprintln!("生成失败: {:?}", e),
}

// 基础类型也实现了 Random
let random_bool = bool::random_with_rng(&mut rng, &config)?;
let random_u32 = u32::random_with_rng(&mut rng, &config)?;
let random_string = String::random_with_rng(&mut rng, &config)?; // 生成 "label_123" 格式
```

### RandomGenerationError

随机生成过程中的错误类型,提供详细的上下文信息:

```rust
use riscv_instruction_types::RandomGenerationError;

// 错误类型定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RandomGenerationError {
    pub message: String,
    pub context: Option<String>,
}

// 错误实现了 std::error::Error trait
impl std::error::Error for RandomGenerationError {}

// 错误实现了 Display trait
impl std::fmt::Display for RandomGenerationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)?;
        if let Some(ctx) = &self.context {
            write!(f, " (context: {})", ctx)?;
        }
        Ok(())
    }
}

// 使用示例
let mut rng = rand::rng();
let config = RandomConfig::new();

match SomeType::random_with_rng(&mut rng, &config) {
    Ok(value) => {
        // 成功生成
        println!("Generated: {:?}", value);
    }
    Err(e) => {
        // 错误包含详细信息
        eprintln!("生成失败: {}", e);
        if let Some(ctx) = &e.context {
            eprintln!("错误上下文: {}", ctx);
        }
    }
}

// 错误传播
fn generate_something() -> Result<SomeType, RandomGenerationError> {
    let mut rng = rand::rng();
    let config = RandomConfig::new();
    SomeType::random_with_rng(&mut rng, &config) // ? 运算符自动传播错误
}
```

**RandomGenerationError 的特点**：
- **详细上下文**: 包含失败时的配置信息和调用栈
- **可序列化**: 实现了 `Serialize` 和 `Deserialize`，可保存失败案例
- **标准兼容**: 实现了 `std::error::Error`，可与其他错误类型互操作
- **调试友好**: 提供 `Debug` 输出，便于问题诊断

### ValidatedValue Trait

提供值验证和约束功能：

```rust
// ValidatedValue trait 的定义
pub trait ValidatedValue<T: 'static> {
    const MIN: T;
    const MAX: T;
    const MULTIPLE_OF: Option<T> = None;
    const FORBIDDEN: &'static [T] = &[];
    const ODD_ONLY: bool = false;
    type Error;
    
    fn new(value: T) -> Result<Self, Self::Error>
    where
        Self: Sized;
    
    fn get(&self) -> T;
    fn set(&mut self, value: T) -> Result<(), Self::Error>;
}

// 所有寄存器和立即数类型都实现了这个 trait
let reg = IntegerRegister::new(5)?;
assert_eq!(reg.get(), 5);

// 修改值
let mut reg = IntegerRegister::new(10)?;
reg.set(15)?;
assert_eq!(reg.get(), 15);
```

### MemoryAware Trait

标识类型是否与内存访问相关：

```rust
pub trait MemoryAware {
    fn is_memory_aware() -> bool;
}

// 示例实现
impl MemoryAware for IntegerRegister {
    fn is_memory_aware() -> bool {
        false  // 普通整数寄存器不是内存感知的
    }
}

impl<const BITS: u8, const MEM_AWARE: bool> MemoryAware for Immediate<BITS, MEM_AWARE> {
    fn is_memory_aware() -> bool {
        MEM_AWARE  // 根据泛型参数决定
    }
}

// 检查类型是否内存感知
assert_eq!(IntegerRegister::is_memory_aware(), false);
assert_eq!(Immediate::<12>::is_memory_aware(), false);
assert_eq!(Immediate::<12, true>::is_memory_aware(), true);
```

### RandomInstructionSequence Trait

支持指令序列生成：

```rust
pub trait RandomInstructionSequence {
    type Output;

    fn random_sequence_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig,
    ) -> Result<InstructionSequence<Self::Output>, RandomGenerationError>;
}

// 用于生成包含前置设置指令的完整序列
```

### NumericOperandMutation Trait

提供在保持寄存器不变的情况下变换数值操作数（立即数等）的能力：

```rust
use riscv_instruction_types::{NumericOperandMutation, RandomConfig};

// Trait 定义
pub trait NumericOperandMutation {
    /// 变换数值操作数（立即数），保持寄存器操作数不变
    ///
    /// # 返回值
    /// - `true`: 成功变换了至少一个数值操作数
    /// - `false`: 该类型没有可变换的数值操作数
    fn mutate_numeric_operands<R: rand::Rng>(
        &mut self,
        rng: &mut R,
        config: &RandomConfig,
    ) -> bool;
}

// 使用示例
use riscv_instruction::separated_instructions::*;

let mut rng = rand::rng();
let config = RandomConfig::new();

// 创建一条带立即数的指令
let xd = IntegerRegister::new(5)?;
let xs1 = IntegerRegister::new(6)?;
let imm = Immediate::<12, true>::new(100)?;

let mut addi = RV32_I_ADDI { imm, xs1, xd };
println!("原始指令: {}", addi);  // addi x5, x6, 100

// 变换数值操作数（仅改变立即数）
if addi.mutate_numeric_operands(&mut rng, &config) {
    println!("变换后: {}", addi);  // addi x5, x6, <新值>
    // 寄存器 x5 和 x6 保持不变
}

// 对于没有数值操作数的指令（如 ADD r1, r2, r3）
let mut add = RV32_I_ADD { xs2, xs1, xd };
let changed = add.mutate_numeric_operands(&mut rng, &config);
assert_eq!(changed, false);  // ADD 没有立即数，返回 false
```

**应用场景**：
- **模糊测试**: 基于种子指令生成大量数值变体
- **边界值探索**: 系统性测试边界值，同时保持寄存器分配
- **回归测试**: 在相同寄存器分配下测试不同数值
- **性能测试**: 测试不同立即数值对性能的影响

**实现范围**：
- 所有指令结构体都实现了此 trait
- 指令枚举通过模式匹配递归调用成员的方法
- 对于没有数值操作数的指令，方法返回 `false` 不做修改

### MemoryAccessInstruction Trait

提供运行时访问内存指令偏移量的能力：

```rust
use riscv_instruction_types::MemoryAccessInstruction;

// Trait 定义
pub trait MemoryAccessInstruction {
    /// 获取内存访问指令的偏移量值
    ///
    /// # 返回值
    /// - `Some(i64)`: 该指令有偏移操作数，返回其值
    /// - `None`: 该指令不是内存访问指令或没有偏移操作数
    fn offset_operand_value(&self) -> Option<i64>;
}

// 使用示例
use riscv_instruction::separated_instructions::*;

let xd = IntegerRegister::new(1)?;
let base = riscv_instruction_types::BaseAddressRegister::new(8)?;
let offset = Immediate::<12, true>::new(32)?;

// 在结构体级别使用
let lw = RV32_I_LW { imm: offset, xs1: base, xd };
if let Some(offset_value) = lw.offset_operand_value() {
    println!("LW offset: {}", offset_value);  // 输出: 32
}

// 在枚举级别使用
let lw_enum = RiscvInstruction::RV32(RV32Instruction::I(RV32IInstructions::LW(lw)));
if let Some(offset_value) = lw_enum.offset_operand_value() {
    println!("Enum offset: {}", offset_value);  // 输出: 32
}

// 对于非内存访问指令
let add = RV32_I_ADD { xs2, xs1, xd };
assert_eq!(add.offset_operand_value(), None);
```

**实现范围**：
- 所有带有 `memory_access` 元信息的指令结构体
- 所有包含这些结构体的枚举类型
- 统一返回 `i64` 类型，便于后续计算

## 序列化支持

所有类型都实现了 `serde::Serialize` 和 `serde::Deserialize` trait，支持完整的序列化和反序列化。

### 可序列化的类型

```rust
use serde_json;

// 所有寄存器类型都可序列化
let reg = IntegerRegister::new(5)?;
let json = serde_json::to_string(&reg)?;
let restored: IntegerRegister = serde_json::from_str(&json)?;
assert_eq!(reg, restored);

// 所有立即数类型都可序列化
let imm = Immediate::<12, true>::new(100)?;
let json = serde_json::to_string(&imm)?;
let restored: Immediate::<12, true> = serde_json::from_str(&json)?;
assert_eq!(imm, restored);

// 所有配置类型都可序列化
let config = RandomConfig {
    edge_case_probability: 0.3,
    floating_point_execution_config: FloatingPointExecutionConfig {
        fflags_initial_values: vec![0, 1, 2, 4, 8, 16, 31],
        ..FloatingPointExecutionConfig::default()
    },
    ..RandomConfig::new()
};
let json = serde_json::to_string_pretty(&config)?;
let restored: RandomConfig = serde_json::from_str(&json)?;
assert_eq!(config, restored);

// CSR 配置也可序列化
let csr_selection_config = CsrSelectionConfig {
    machine_csr_operands_enabled: true,
    floating_csr_operands_enabled: true,
    ..CsrSelectionConfig::new()
};
let json = serde_json::to_string(&csr_selection_config)?;
let restored: CsrSelectionConfig = serde_json::from_str(&json)?;
assert_eq!(csr_selection_config, restored);
```

### 序列化格式

```rust
// RandomConfig 的 JSON 表示
{
  "memory_access_config": {
    "memory_base_address_range": [65536, 131072],
    "memory_offset_immediate_range": [-512, 511],
    "memory_base_register_number_range": [5, 6],
    "address_patterns": ["AlignedInterior", "CacheLineEdge", "PageEdge"],
    "cache_block_size_bytes": 64
  },
  "register_operand_config": {
    "integer_register_number_range": [8, 31],
    "record_only_integer_register_number_range": [7, 7],
    "floating_point_register_number_range": [0, 31],
    "vector_register_number_range": [0, 31]
  },
  "floating_point_execution_config": {
    "fflags_initial_values": [0, 1, 2, 4, 8, 16, 31]
  },
  "csr_selection_config": {
    "machine_csr_operands_enabled": true,
    "supervisor_csr_operands_enabled": true,
    "hypervisor_csr_operands_enabled": false,
    "virtual_supervisor_csr_operands_enabled": false,
    "rnmi_csr_operands_enabled": false,
    "floating_csr_operands_enabled": true,
    "vector_csr_operands_enabled": false,
    "debug_csr_operands_enabled": false
  },
  "edge_case_probability": 0.2
}
```

### 应用场景

**测试用例持久化**:
```rust
// 保存失败的测试用例
fn save_failing_config(config: &RandomConfig) -> Result<(), Box<dyn std::error::Error>> {
    let json = serde_json::to_string_pretty(config)?;
    std::fs::write("failing_config.json", json)?;
    Ok(())
}

// 加载并重现失败的测试用例
fn reproduce_failing_case() -> Result<(), Box<dyn std::error::Error>> {
    let json = std::fs::read_to_string("failing_config.json")?;
    let config: RandomConfig = serde_json::from_str(&json)?;
    // 使用相同的配置重新运行测试
    Ok(())
}
```

**配置文件管理**:
```rust
// 保存常用配置
let configs = vec![
    (
        "boundary_testing",
        RandomConfig {
            edge_case_probability: 1.0,
            ..RandomConfig::new()
        },
    ),
    ("normal_testing", RandomConfig::new()),
    (
        "no_boundary",
        RandomConfig {
            edge_case_probability: 0.0,
            ..RandomConfig::new()
        },
    ),
];

for (name, config) in &configs {
    let json = serde_json::to_string_pretty(config)?;
    std::fs::write(format!("{}.json", name), json)?;
}
```

## 伪指令系统

RISC-V 伪指令用于简化常见操作，会被展开为一个或多个实际指令：

### PseudoInstruction 枚举

```rust
use riscv_instruction_types::PseudoInstruction;

// 与地址/立即数装载相关的枚举成员摘录；完整枚举还包含 label、跳转、汇编器选项等成员。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum PseudoInstruction {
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
}

// 创建伪指令
let rd = IntegerRegister::new(1)?;

let la = PseudoInstruction::LoadAddress {
    rd,
    address: XLenAddress::X64(0x10000000),
};

// 带用途标记的 LoadImmediate
let li_base = PseudoInstruction::LoadImmediate {
    rd,
    immediate: XLenImmediate::X64(0x1000),
    purpose: LoadImmediatePurpose::BaseAddress,
};

let li_csr = PseudoInstruction::LoadImmediate {
    rd,
    immediate: XLenImmediate::X64(0x300),
    purpose: LoadImmediatePurpose::CsrValue,
};

let li_generic = PseudoInstruction::LoadImmediate {
    rd,
    immediate: XLenImmediate::X64(42),
    purpose: LoadImmediatePurpose::Generic,
};

let lla = PseudoInstruction::LoadLabelAddress {
    rd,
    label: "main".to_string()
};

// 显示伪指令
println!("{}", la);          // 输出: la x1, 0x10000000
println!("{}", li_base);     // 输出: li x1, 4096
println!("{}", lla);         // 输出: lla x1, main

// 随机生成伪指令
let mut rng = rand::rng();
let config = RandomConfig::new();
let random_pseudo = PseudoInstruction::random_with_rng(&mut rng, &config)?;
```

### LoadImmediatePurpose 枚举

标识 `LoadImmediate` 伪指令的生成目的：

```rust
use riscv_instruction_types::LoadImmediatePurpose;

// 用途枚举定义
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum LoadImmediatePurpose {
    /// 用于设置内存访问的基址寄存器
    BaseAddress,
    /// 用于构造固定格式浮点源值的、可按 hart 重定位的私有 scratch 地址
    FloatingPointSourceAddress,
    /// 用于暂存一个物理 vector register；stride 让 harness 无需猜测 VLEN 即可按 hart 重定位
    VectorOperandSourceAddress { hart_stride_bytes: u32 },
    /// 用于设置 CSR 写入的值
    CsrValue,
    /// 通用立即数加载（默认）
    Generic,
}

// 应用示例
fn analyze_pseudo_instruction(pseudo: &PseudoInstruction) {
    if let PseudoInstruction::LoadImmediate { rd, immediate, purpose } = pseudo {
        match purpose {
            LoadImmediatePurpose::BaseAddress => {
                println!("设置基址寄存器 {} = {}", rd, immediate);
            }
            LoadImmediatePurpose::FloatingPointSourceAddress => {
                println!("设置浮点源 scratch 地址 {} = {}", rd, immediate);
            }
            LoadImmediatePurpose::VectorOperandSourceAddress { hart_stride_bytes } => {
                println!("设置向量源 scratch 地址 {} = {}，hart stride = {}", rd, immediate, hart_stride_bytes);
            }
            LoadImmediatePurpose::CsrValue => {
                println!("设置 CSR 值到寄存器 {} = {}", rd, immediate);
            }
            LoadImmediatePurpose::Generic => {
                println!("加载立即数 {} = {}", rd, immediate);
            }
        }
    }
}
```

**用途说明**：
- **BaseAddress**: 在内存访问指令序列的前置指令中，用于设置基址寄存器的值
- **FloatingPointSourceAddress**: 指向浮点源 staging scratch；harness 可按 hart 重定位
- **VectorOperandSourceAddress**: 指向一个完整物理 vector register 的 staging scratch，并携带每 hart stride
- **CsrValue**: 在 CSR 写入指令序列的前置指令中，用于设置要写入 CSR 的值
- **Generic**: 通用的立即数加载，没有特定用途

## 指令序列

### InstructionSequence<T>

指令序列包含前置伪指令、主指令和后置伪指令三个部分：

```rust
use riscv_instruction_types::{InstructionSequence, PseudoInstruction};

// InstructionSequence 结构定义
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstructionSequence<T> {
    pub pre_instructions: Vec<PseudoInstruction>,   // 前置设置指令
    pub instruction: T,                               // 主指令
    pub post_instructions: Vec<PseudoInstruction>,    // 后置指令
}

// 创建只有主指令的序列
let main_instruction = /* 某个指令 */;
let simple_sequence = InstructionSequence::new(main_instruction);
assert!(simple_sequence.pre_instructions.is_empty());
assert!(simple_sequence.post_instructions.is_empty());

// 创建包含前置伪指令的序列
let pre_instructions = vec![
    PseudoInstruction::LoadImmediate {
        rd: IntegerRegister::new(1)?,
        immediate: XLenImmediate::X64(0x1000),
        purpose: LoadImmediatePurpose::BaseAddress,
    },
    PseudoInstruction::LoadAddress {
        rd: IntegerRegister::new(2)?,
        address: XLenAddress::X64(0x2000),
    },
];

let complex_sequence = InstructionSequence {
    pre_instructions,
    instruction: main_instruction,
    post_instructions: vec![],
};

// 包含后置指令的序列（例如浮点标志捕获）
let sequence_with_post = InstructionSequence {
    pre_instructions: vec![],
    instruction: some_fp_instruction,
    post_instructions: vec![
        PseudoInstruction::LoadImmediate {
            rd: IntegerRegister::new(10)?,
            immediate: XLenImmediate::X64(0),
            purpose: LoadImmediatePurpose::Generic,
        },
    ],
};

// 访问序列内容
println!("前置指令数: {}", complex_sequence.pre_instructions.len());
println!("主指令: {}", complex_sequence.instruction);
println!("后置指令数: {}", complex_sequence.post_instructions.len());

// 显示完整序列
println!("{}", sequence);
/* 输出:
li x1, 4096   # 前置指令
la x2, 8192   # 前置指令
<main_instruction>
li x10, 0     # 后置指令（如果有）
*/
```

### 序列序列化

`InstructionSequence` 实现了完整的序列化支持：

```rust
use serde_json;

// 序列化
let json = serde_json::to_string_pretty(&inst_sequence)?;
println!("序列化结果:\n{}", json);

// 反序列化
let restored: InstructionSequence<RiscvInstruction> = serde_json::from_str(&json)?;
assert_eq!(restored, inst_sequence);

// JSON 格式示例
{
  "pre_instructions": [
    {
      "LoadImmediate": {
        "rd": 1,
        "immediate": 4096,
        "purpose": "BaseAddress"
      }
    }
  ],
  "instruction": {
    // ... 主指令的序列化表示
  },
  "post_instructions": []
}
```

### 序列操作

```rust
// 创建空序列
let sequence = InstructionSequence::new(instruction);
assert!(sequence.pseudo_instructions().is_empty());

// 检查是否有伪指令
if !sequence.pseudo_instructions().is_empty() {
    println!("序列包含 {} 个伪指令", sequence.pseudo_instructions().len());
}

// 迭代伪指令
for pseudo in sequence.pseudo_instructions() {
    match pseudo {
        PseudoInstruction::LoadImmediate { rd, immediate } => {
            println!("加载立即数 {} 到寄存器 {}", immediate, rd);
        }
        PseudoInstruction::LoadAddress { rd, address } => {
            println!("加载地址 0x{:x} 到寄存器 {}", address, rd);
        }
        PseudoInstruction::LoadLabelAddress { rd, label } => {
            println!("加载标签 {} 的地址到寄存器 {}", label, rd);
        }
    }
}
```
