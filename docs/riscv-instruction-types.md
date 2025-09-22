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
    - [RegisterConfig](#registerconfig)
    - [MemConfig](#memconfig)
  - [特殊类型](#特殊类型)
    - [CSRAddress](#csraddress)
    - [RoundingMode](#roundingmode)
    - [FenceMode](#fencemode)
    - [FliConstant](#fliconstant)
    - [SavedRegListWithStackAdj<XLEN>](#savedreglistwithstackadjxlen)
  - [Trait 系统](#trait-系统)
    - [Random Trait](#random-trait)
    - [ValidatedValue Trait](#validatedvalue-trait)
    - [MemoryAware Trait](#memoryaware-trait)
    - [RandomInstructionSequence Trait](#randominstructionsequence-trait)
  - [伪指令系统](#伪指令系统)
    - [PseudoInstruction 枚举](#pseudoinstruction-枚举)
  - [指令序列](#指令序列)
    - [InstructionSequence<T>](#instructionsequencet)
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
│   ├── RegisterConfig (寄存器约束)
│   └── MemConfig (内存配置)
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
use riscv_instruction_types::{Immediate, MemConfig, RandomConfig, MemoryAware};

// 检查是否内存感知
assert_eq!(Immediate::<12>::is_memory_aware(), false);
assert_eq!(Immediate::<12, true>::is_memory_aware(), true);

// 配置内存感知的随机生成
let mem_config = MemConfig::new()
    .with_immediate_ranges(-512, 511);

let config = RandomConfig::new()
    .with_mem_config(mem_config);

let mut rng = rand::rng();
let mem_aware_imm = Immediate::<12, true>::random_with_rng(&mut rng, &config);
```

## 配置系统

配置系统提供了灵活的约束和参数设置机制，用于控制随机生成行为。

### RandomConfig

全局随机生成配置：

```rust
use riscv_instruction_types::{RandomConfig, RegisterConfig, MemConfig};

// 创建默认配置
let default_config = RandomConfig::new();

// 创建自定义配置
let custom_config = RandomConfig::new()
    .with_register_config(
        RegisterConfig::new()
            .with_integer_register_range(8, 15)
    )
    .with_mem_config(
        MemConfig::new()
            .with_register_ranges(0x10000, 0x20000)
    );
```

### RegisterConfig

寄存器约束配置：

```rust
use riscv_instruction_types::RegisterConfig;

let register_config = RegisterConfig::new()
    .with_integer_register_range(0, 15)        // 限制整数寄存器到 x0-x15
    .with_floating_point_register_range(0, 7)  // 限制浮点寄存器到 f0-f7
    .with_vector_register_range(16, 31);       // 限制向量寄存器到 v16-v31

// 获取配置值
let (start, end) = register_config.integer_register_range;
assert_eq!(start, 0);
assert_eq!(end, 15);
```

### MemConfig

内存访问配置：

```rust
use riscv_instruction_types::MemConfig;

let mem_config = MemConfig::new()
    .with_register_ranges(0x10000, 0x20000)   // 基址寄存器值范围
    .with_immediate_ranges(-512, 511);        // 偏移量范围

// 配置用于内存访问指令的随机生成
// 确保生成的地址在合理范围内
```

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

提供约束感知的随机生成功能：

```rust
use riscv_instruction_types::{Random, RandomConfig, IntegerRegister};

// Random trait 定义
pub trait Random {
    type Output;
    fn random_with_rng<R: rand::Rng>(rng: &mut R, config: &RandomConfig) -> Self::Output;
}

// 使用示例
let mut rng = rand::rng();
let config = RandomConfig::new();

let random_reg = IntegerRegister::random_with_rng(&mut rng, &config);
let random_imm = Immediate::<12>::random_with_rng(&mut rng, &config);

// 基础类型也实现了 Random
let random_bool = bool::random_with_rng(&mut rng, &config);
let random_u32 = u32::random_with_rng(&mut rng, &config);
let random_string = String::random_with_rng(&mut rng, &config); // 生成 "label_123" 格式
```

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
    ) -> InstructionSequence<Self::Output>;
}

// 用于生成包含前置设置指令的完整序列
```

## 伪指令系统

RISC-V 伪指令用于简化常见操作，会被展开为一个或多个实际指令：

### PseudoInstruction 枚举

```rust
use riscv_instruction_types::PseudoInstruction;

// 三种伪指令类型
pub enum PseudoInstruction {
    /// Load address - la rd, symbol (expands to auipc + addi)
    LoadAddress { rd: IntegerRegister, address: u64 },
    /// Load immediate - li rd, imm (expands to lui + addi or just addi)
    LoadImmediate { rd: IntegerRegister, immediate: i64 },
    /// Load address of label - lla rd, label (expands to auipc + addi)
    LoadLabelAddress { rd: IntegerRegister, label: String },
}

// 创建伪指令
let rd = IntegerRegister::new(1)?;

let la = PseudoInstruction::LoadAddress { 
    rd, 
    address: 0x10000000 
};

let li = PseudoInstruction::LoadImmediate { 
    rd, 
    immediate: 42 
};

let lla = PseudoInstruction::LoadLabelAddress { 
    rd, 
    label: "main".to_string() 
};

// 显示伪指令
println!("{}", la);   // 输出: la x1, 0x10000000
println!("{}", li);   // 输出: li x1, 42
println!("{}", lla);  // 输出: lla x1, main

// 随机生成伪指令
let mut rng = rand::rng();
let config = RandomConfig::new();
let random_pseudo = PseudoInstruction::random_with_rng(&mut rng, &config);
```

## 指令序列

### InstructionSequence<T>

指令序列包含零个或多个伪指令，后跟一个实际指令：

```rust
use riscv_instruction_types::{InstructionSequence, PseudoInstruction};

// 创建只有主指令的序列
let main_instruction = /* 某个指令 */;
let simple_sequence = InstructionSequence::new(main_instruction);

// 创建包含伪指令的序列
let pseudo_instructions = vec![
    PseudoInstruction::LoadImmediate { 
        rd: IntegerRegister::new(1)?, 
        immediate: 0x1000 
    },
    PseudoInstruction::LoadAddress { 
        rd: IntegerRegister::new(2)?, 
        address: 0x2000 
    },
];

let complex_sequence = InstructionSequence::with_pseudo_instructions(
    pseudo_instructions,
    main_instruction
);

// 动态添加伪指令
let mut sequence = InstructionSequence::new(main_instruction);
sequence.add_pseudo_instruction(PseudoInstruction::LoadImmediate { 
    rd: IntegerRegister::new(3)?, 
    immediate: 42 
});

// 访问序列内容
let main_inst = sequence.main_instruction();
let pseudos = sequence.pseudo_instructions();

// 修改序列中的立即数值
sequence.add_to_load_immediate(100); // 所有 LoadImmediate 的值增加100

// 显示完整序列
println!("{}", sequence);
/* 输出:
li x1, 1100
li x3, 142
actual_instruction
*/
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
