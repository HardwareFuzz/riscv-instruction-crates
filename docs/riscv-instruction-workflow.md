# RISC-V Instruction Crates 工作流总览

本文从 `riscv-unified-db` 的原始 YAML 指令定义开始，串起本仓库如何：

1. 解析并修复指令定义。
2. 生成中间 JSON 数据资产。
3. 在编译期自动生成 `riscv-instruction` crate 的全部指令模型。
4. 让这些指令模型具备约束感知的随机生成能力。

这份文档关注的是“端到端工作流”，也就是数据如何流动、在哪一层被增强，以及最后以什么 API 暴露给用户。

向量指令的运行序列还会消费调用者提供的显式 execution contract：生成器按每个 operand 的
EEW/EMUL 构造 raw bytes，通过私有 scratch 和 `vl1re8.v` 初始化整个物理 register group。
这些 staging helper 是目标语义的一部分；缺少 value pattern、scratch 或合法寄存器域时直接返回错误。

## 1. 仓库中的角色分工

整个 workspace 由 4 个 crate 组成：

- `riscv-instruction-parser`
  - 负责从 `riscv-unified-db` 解析 YAML。
  - 负责修复原始数据中的命名、语法、操作数类型、ISA 标记等问题。
  - 负责输出 JSON 数据资产和分析报告。
- `riscv-instruction-macros`
  - 负责在编译期读取 JSON。
  - 负责生成所有指令结构体、枚举、扩展枚举，以及相关 trait 实现。
- `riscv-instruction-types`
  - 负责提供寄存器、立即数、CSR、随机配置、伪指令、指令序列等基础类型。
  - 负责提供 `Random`、`RandomInstructionSequence`、`ValidatedValue`、`MemoryAccessInstruction` 等 trait。
- `riscv-instruction`
  - 面向用户暴露最终的指令 crate。
  - 在 `merged_instructions` 和 `separated_instructions` 两套视图下导出所有自动生成的指令模型。
  - 额外导出 `march` 组装和 CSR 配置辅助函数。

如果把它们按依赖方向看，可以理解成：

```text
riscv-unified-db (外部 YAML 数据源)
        ↓
riscv-instruction-parser
        ↓
assets/riscv_instructions*.json
        ↓
riscv-instruction-macros
        ↓
riscv-instruction-types + 自动生成代码
        ↓
riscv-instruction
```

## 2. 端到端流程图

```mermaid
flowchart TD
    A[riscv-unified-db<br/>arch/inst/**/*.yaml] --> B[riscv-instruction-parser::parser]
    B --> C[Vec<Instruction><br/>原始解析结果]
    C --> D[riscv-instruction-parser::instruction_fixer]
    D --> E[规范化并补充 memory_access 的 Instruction]
    E --> F[assets/riscv_instructions.json]
    E --> G[详细扩展报告]
    F --> J[riscv-instruction-macros<br/>编译期读取 JSON]
    J --> K[生成指令结构体/枚举/扩展枚举]
    K --> L[riscv-instruction crate]
    L --> M[merged_instructions / separated_instructions]
    K --> N[DeriveRandom / RandomInstructionSequence]
    N --> O[随机生成单条指令和指令序列]
```

## 3. 第一阶段：从 Unified DB 解析出原始指令模型

入口函数是 `riscv_instruction_parser::parser::parse_insts_from_riscv_unified_db`。

这一阶段做的事情可以概括为四步：

1. 扫描 `riscv-unified-db` 仓库中的 `arch/inst` 目录。
2. 按扩展目录读取每个 `.yaml` 指令文件。
3. 将 YAML 反序列化为 `YamlInstruction`。
4. 转换成仓库内部统一使用的 `Instruction` 结构。

### 3.1 扩展枚举是怎么来的

`arch/inst` 的子目录名会先被映射为内部的 `ISAExtension` 枚举，例如：

- `I`
- `M`
- `F`
- `Zicsr`
- `Zvbb`

这一步很重要，因为从这里开始，后续所有生成逻辑都不再关心原始目录结构，而是基于统一的枚举类型工作。

### 3.2 一条 YAML 指令会被抽成什么样

parser 的目标数据结构是 `Instruction`：

```rust
pub struct Instruction {
    pub name: String,
    pub extension: ISAExtension,
    pub isa_bases: Vec<ISABase>,
    pub operands: Vec<Operand>,
    pub assembly_syntax: AssemblySyntax,
    pub memory_access: Option<MemoryAddressInfo>,
}
```

其中几个字段的来源分别是：

- `name`
  - 来自 YAML 中的指令名，例如 `add`、`lw`、`c.lwsp`。
- `extension`
  - 来自目录名。
- `isa_bases`
  - 由 YAML 的 `base` 字段推断。
  - 当前逻辑是：如果显式写了 `32` 或 `64`，就只标记对应 ISA；否则默认同时支持 `RV32` 和 `RV64`。
- `operands`
  - 来自 YAML 的 `encoding.variables`。
- `assembly_syntax`
  - 来自 YAML 的 `assembly` 字段。
- `memory_access`
  - 第一阶段先留空，后面单独补。

### 3.3 操作数是如何从编码字段推导出来的

这一层不是简单抄 YAML，而是把编码变量转换为后续代码生成真正需要的形式。

对于每个操作数，parser 会提取：

- `name`
  - 例如 `rd`、`rs1`、`imm`、`csr`。
- `bit_lengths`
  - 解析位段位置，例如 `31-20`、`11-7`、`31-25|11-7`。
  - 对 `Encoding::PerISA`，会分别计算 RV32 和 RV64 的位宽。
- `restrictions`
  - 从 YAML 中提取约束，例如：
    - `left_shift` 推导为 `multiple_of`
    - `not` 推导为 `forbidden_values`
    - 某些“所有奇数都被禁用”的模式会进一步归约成 `multiple_of: 2`

也就是说，parser 的输出已经不是“原始 YAML 的镜像”，而是“面向 Rust 类型系统和随机生成的中间表示”。

## 4. 第二阶段：修复和规范化指令定义

parser 得到的 `Instruction` 还不是最终可用版本，接下来会进入 `riscv_instruction_parser::instruction_fixer::fix_instructions`。

这一阶段的定位非常重要：它不是额外装饰，而是把 Unified DB 的原始定义修成“适合代码生成和汇编输出”的统一形式。

### 4.1 这一层解决什么问题

主要解决以下几类问题：

- 操作数名称与汇编语法不一致。
- 某些指令的汇编格式在 Unified DB 中不完整、不规范或直接有误。
- 某些操作数类型需要重新判定。
- 某些指令的 ISA 标记不准确。
- 某些复杂指令需要自定义汇编格式生成代码，而不是普通模板字符串。

### 4.2 操作数名对齐

一个常见问题是：

- YAML 编码里写的是 `rd/rs1/rs2`
- 汇编语法里实际需要的是 `xd/xs1/xs2`、`fd/fs1/fs2`、`vd/vs1/vs2`

因此 fixer 会先从汇编语法中提取操作数集合，再通过名称映射表做协调，例如：

- `rd -> xd/fd/qd`
- `rs1 -> xs1/fs1/qs1`
- `imm -> offset/imm12/uimm`

这一步结束后，内部 `Instruction.operands` 会和最终汇编语法使用同一套名字，后面的代码生成才不会错位。

### 4.3 汇编语法标准化

fixer 会把原始 `assembly` 修成两种形式之一：

- `AssemblySyntax::Format(String)`
  - 普通格式字符串，后续可直接驱动 `Display` 实现。
- `AssemblySyntax::RustCode(String)`
  - 对复杂场景生成一段 Rust 代码，在 `Display` 时动态拼装。

之所以需要 `RustCode`，是因为有些指令无法靠简单模板表达，例如：

- 带 `aq/rl` 后缀的原子指令。
- 带 `vm` 掩码语义的向量指令。
- `cm.push/cm.pop/...` 这类需要把复合操作数拆成寄存器列表和栈调整量的压缩指令。
- 某些压缩指令里 `uimm` 实际只编码成布尔位，但显示时要展开成真实偏移值。

### 4.4 特殊修复规则

fixer 中包含大量“仓库级知识”，它们是工作流能成立的关键一环。典型例子包括：

- 修正 `fence` 的操作数字段。
- 把某些 `imm` 改成 `uimm`。
- 修正浮点/向量/整数寄存器类型误用。
- 修正 `vsetvli` 某些操作数名称。
- 把 `cm.*` 指令中的 `reg_list + stack_adj` 合并成一个复合类型操作数。
- 修正极少数指令错误的 `isa_bases`。

换句话说，`instruction_fixer.rs` 实际上承担了“把通用数据库定义变成本项目可执行规范”的职责。

### 4.5 操作数语义补全

fixer 的最后一步是 `assign_operand_kinds`，根据操作数名给每个 operand 补上结构化 `OperandKind`，例如：

- `xd/xs1/xs2` -> `OperandKind::Register(RegisterSpec { bank: Integer })`
- `fd/fs1/fs2` -> `OperandKind::Register(RegisterSpec { bank: FloatingPoint })`
- `vd/vs1/vs2` -> `OperandKind::Register(RegisterSpec { bank: Vector })`
- `imm/offset` -> `OperandKind::Immediate(ImmediateSpec { kind: Signed })`
- `uimm/vm/aq/rl` -> `OperandKind::Immediate(ImmediateSpec { kind: Unsigned })`
- `shamt` -> `OperandKind::Immediate(ImmediateSpec { kind: ShiftAmount })`
- `csr` -> `OperandKind::Csr(CsrSpec)`
- `rm/frm` -> `OperandKind::RoundMode`
- `pred/succ` -> `OperandKind::FenceMode`

从这一刻开始，后续的代码生成直接消费 `kind + bit_lengths + restrictions + memory_access + semantics`，而不再依赖旧的扁平枚举分类。

## 5. 第三阶段：生成 JSON 资产

### 5.1 `riscv_instructions.json`

`riscv-instruction-parser` 的可执行入口在 `src/main.rs`，当前主流程是：

1. 解析 `assets/riscv-unified-db`
2. 执行 `fix_instructions`
3. 补充 `memory_access` 元数据
4. 输出 `assets/riscv_instructions.json`
5. 生成 `assets/riscv_detailed_extension_report.md`

这份 `riscv_instructions.json` 已经包含：

- 标准化后的指令名
- ISA 扩展
- RV32/RV64 归属
- 操作数位宽
- 操作数约束
- 最终汇编语法
- 结构化操作数 `kind`
- `memory_access` 信息

当前资产的规模是：

- 指令总数：`1377`
- 带 `memory_access` 的指令数：`587`
- fixed/vector/cache-block/prefetch 分类：`251 / 310 / 4 / 3`
- 扩展目录条目数：`170`
- CSR 目录条目数：`396`
- Unified DB：`main@79922bb4fdf987be018cd3279a0bef1052ca67ad`
- 当前 catalog 包含 `Zvabd 0.7.0` 五条指令；依赖为 `Zvabd -> Zve32x`

### 5.3 为什么要多一份 `memory_access`

随机生成“能打印汇编”的指令还不够，很多访存指令还需要：

- 识别哪个字段是基址寄存器。
- 识别哪个字段是偏移量。
- 知道基址是固定 `sp`，还是来自某个操作数字段。
- 知道访问是固定 1/2/4/8/16-byte、向量动态 footprint、cache block，还是 prefetch hint。

这层信息会被后续两部分直接消费：

1. 类型映射
   - 访存基址寄存器会被映射到 `BaseAddressRegister` 或 `CompressedBaseAddressRegister`，从而改用 `MemoryAccessConfig` 的寄存器号约束。
   - 访存偏移立即数会被标记为 `memory-aware immediate`，从而改用 `MemoryAccessConfig.memory_offset_immediate_range`。
2. 随机序列生成
   - 当自动生成一条访存指令时，系统能按 base、signed offset、访问宽度和自然对齐收窄完整
     footprint，再为对应寄存器插入 `li`。空合法域直接报错。

### 5.4 这层元数据是怎么推断的

当前实现以汇编字符串为主要依据，使用：

- 正则匹配通用地址模式，如 `imm(rs1)`。
- 特判某些特殊指令，例如：
  - `lpad`
  - `c.addi4spn`
  - `c.addi16sp`
  - 没有显式 offset 但仍属于访存的原子类指令

最终得到：

- `base_register_operand`
- `base_register_fixed`
- `offset_operand`

这就把“只是能打印的指令模型”，升级成了“可做访存感知随机生成的指令模型”。

## 6. 第四阶段：编译期读取 JSON 并生成最终指令 crate

`riscv-instruction` crate 的 `src/lib.rs` 非常关键，它没有手写所有指令，而是直接这样做：

```rust
pub mod merged_instructions {
    riscv_instruction_macros::generate_merged_riscv_instructions!(
        "../assets/riscv_instructions.json"
    );
}

pub mod separated_instructions {
    riscv_instruction_macros::generate_separated_riscv_instructions!(
        "../assets/riscv_instructions.json"
    );
}
```

这意味着：

- 最终用户看到的全部指令 API 都不是手写的。
- crate 暴露什么指令、字段类型是什么、随机生成怎么工作，全部受 `riscv_instructions.json` 驱动。

### 6.1 宏内部做了什么

`riscv-instruction-macros` 的两个入口宏会在编译期：

1. 根据 `CARGO_MANIFEST_DIR` 读取 JSON 文件。
2. 反序列化为 `Vec<Instruction>`。
3. 交给 `CodeGenerator`。
4. 输出完整 Rust 代码。

### 6.2 生成代码前的共享性分析

在 merged 模式中，宏会先分析“同名指令在 RV32/RV64 之间是否真的可以共享”。

如果两个 ISA 下的同名指令：

- 操作数个数一致
- 操作数名称一致
- 对应位宽一致
- 汇编语法一致

那么它们会被视为共享指令，进入 `SharedInstruction`。

否则就会拆成：

- `RV32SpecificInstruction`
- `RV64SpecificInstruction`

这就是 merged 视图能同时做到“共用结构”和“保留架构差异”的根本原因。

### 6.3 生成出来的代码包含什么

编译期最终会生成以下几类代码：

- 受约束寄存器类型定义
- 受约束立即数类型定义
- 每条指令对应的结构体
- 每个扩展的指令枚举
- 顶层 `RiscvInstruction` 枚举
- `RV32Extensions` / `RV64Extensions` 枚举
- `Display`、`Random`、`RandomInstructionSequence`、`MemoryAccessInstruction` 等 trait 实现

### 6.4 字段类型如何从 JSON operand 映射到 Rust 类型

宏在生成结构体字段时，会依据：

- `kind`
- `bit_lengths`
- `restrictions`
- `memory_access`
- `semantics`

来决定具体字段类型。

典型映射如下：

- 普通整数寄存器
  - `IntegerRegister`
- 访存基址寄存器
  - `BaseAddressRegister`
  - 压缩指令下可能是 `CompressedBaseAddressRegister`
- 普通有符号立即数
  - `Immediate<BITS, false>`
- 访存偏移立即数
  - `Immediate<BITS, true>`
- 普通无符号立即数
  - `UImmediate<BITS, false>`
- 访存相关无符号偏移
  - `UImmediate<BITS, true>`
- 带限制的寄存器/立即数
  - 会自动生成专门的新类型，而不是直接使用基础类型

所以最终生成的 struct 字段类型，已经把位宽、是否访存感知、以及值域限制都编码进去了。

## 7. 第五阶段：生成两套最终导出 API

`riscv-instruction` 最终给用户的是两种视图。

### 7.1 `merged_instructions`

这一套视图强调“跨架构统一处理”。

顶层形态是：

```text
RiscvInstruction
├── Shared(SharedInstruction)
└── Specific(SpecificInstruction)
```

适用场景：

- 希望统一处理 RV32/RV64 公共指令。
- 做跨架构分析、生成或测试。

### 7.2 `separated_instructions`

这一套视图强调“按架构完全分离”。

顶层形态是：

```text
RiscvInstruction
├── RV32(RV32Instruction)
└── RV64(RV64Instruction)
```

适用场景：

- 只关心某一套 ISA。
- 需要明确区分 RV32 和 RV64 下的所有指令分类。

### 7.3 扩展级 API

除了指令枚举本身，宏还会生成：

- `RV32Extensions`
- `RV64Extensions`

这些扩展枚举本身支持：

- `random_instruction`
- `random_sequence_with_rng`
- `instruction_count`

因此用户不只能“随机抽一条任意指令”，还可以做到“只从某个扩展里随机生成”。

## 8. 第六阶段：随机生成能力是如何附着到所有指令模型上的

这一部分是本仓库最有特点的地方之一。

目标不是“随便构造一个值”，而是“让所有自动生成出来的指令类型都自动获得合理的随机生成实现”。

### 8.1 基础类型层：`riscv-instruction-types`

随机生成能力的基础在 `riscv-instruction-types`。

这里定义了：

- 寄存器类型
  - `IntegerRegister`
  - `FloatingPointRegister`
  - `VectorRegister`
  - `BaseAddressRegister`
  - `CompressedBaseAddressRegister`
  - 各种压缩/保存寄存器类型
- 立即数类型
  - `Immediate<BITS, MEM_AWARE>`
  - `UImmediate<BITS, MEM_AWARE>`
- 特殊类型
  - `CSRAddress`
  - `RoundingMode`
  - `FenceMode`
  - `FliConstant`
  - `SavedRegListWithStackAdjRv32/Rv64`
- 配置类型
  - `RegisterOperandConfig`
  - `MemoryAccessConfig`
  - `CsrSelectionConfig`
  - `RandomConfig`
- 序列和伪指令
  - `PseudoInstruction`
  - `InstructionSequence<T>`

### 8.2 值约束先由类型保证

很多基础类型先通过 `DeriveValidatedValue` 或手写逻辑保证“值本身必须合法”，例如：

- 整数寄存器只能在 `x0..x31`
- 压缩寄存器只能落在对应子集
- 立即数必须满足位宽范围
- 某些复合类型必须满足额外组合约束

这意味着随机生成不是“先乱生成，再靠运气碰对”，而是在一个已经受限的类型空间里工作。

### 8.3 `DeriveRandom` 如何自动覆盖所有生成的指令类型

`riscv-instruction-macros` 中的 `DeriveRandom` 会同时为：

- 结构体
- 枚举
- newtype 值类型

生成 `Random` 和 `RandomInstructionSequence` 实现。

这非常关键，因为自动生成的指令结构体和指令枚举都会统一 `#[derive(DeriveRandom)]`。

于是：

- 每个字段会递归调用字段类型自己的 `Random::random_with_rng`
- 每个指令 struct 自动获得随机生成
- 每层 enum 自动通过随机选择 variant 获得随机生成
- 顶层 `RiscvInstruction` 也就自然获得随机生成

最终效果是：只要 JSON 驱动生成出某个指令模型，这个模型默认也具备随机生成能力。

## 9. 随机生成为什么能“感知约束”

这里有三层约束共同作用。

### 9.1 寄存器范围约束

`RegisterOperandConfig` 可以限定：

- 整数寄存器范围
- 浮点寄存器范围
- 向量寄存器范围

最好直接按完整指令理解这件事：

- 如果主指令是 `add x10, x11, x12`，把整数寄存器范围限定为 `x13..x20` 后，`x10/x11/x12` 都只会从这个范围里选
- 如果主指令是 `lw x10, 16(x8)`，它只影响目标寄存器 `x10`，不影响访存基址寄存器 `x8`

### 9.2 访存相关约束

`MemoryAccessConfig` 负责访存场景：

把它直接映射到 `lw x10, 16(x8)` 这条指令更容易理解：

- `memory_base_register_number_range`
  - 用于控制 `x8` 这个基址寄存器槽位
- `memory_base_address_range`
  - 用于控制前置 `li x8, <addr>` 里的 `<addr>`
- `memory_offset_immediate_range`
  - 用于控制 `16` 这个访存偏移立即数
- `address_patterns`
  - 显式选择普通对齐地址、窗口两端、cache-line edge 或 page edge
- `cache_block_size_bytes`
  - CBO 所需的平台 cache-block-size 合同；扩展名本身不会自动补出这个属性

这里依赖的前提正是前面 `memory_access` 元数据的存在。

因为宏知道某个字段是：

- 基址寄存器
- 访存偏移立即数

所以它能自动把这些字段接到 `MemoryAccessConfig` 上，而不是走普通寄存器/普通立即数的默认逻辑。

### 9.3 operand restriction 约束

如果某个操作数在 JSON 中带有额外限制，例如：

- `multiple_of`
- `min_max`
- `forbidden_values`
- `odd_only`

宏会为它自动生成专用受限类型。

该类型的随机实现会：

- 先计算配置范围和类型范围的交集。
- 再按 `multiple_of` 或 `odd_only` 收缩候选空间。
- 避开 `forbidden_values`。
- 最终调用 `new()` 校验。

所以最终生成值既满足统一配置，也满足该操作数自己的局部约束。

## 10. `RandomInstructionSequence` 如何生成“可执行上下文更完整”的序列

单条随机指令还不够。

比如随机到：

- `lw x5, 16(x8)`

如果 `x8` 没有预先装入一个可用地址，这条指令虽然语法合法，但上下文是空的。

因此 `DeriveRandom` 还会自动生成 `RandomInstructionSequence`。

### 10.1 前置伪指令生成

序列生成时，系统会先：

1. 随机生成主指令。
2. 调用其 `Display` 得到汇编字符串。
3. 用正则匹配是否存在访存地址模式，例如括号里的 `sp` 或 `xN`。
4. 如果发现是访存指令，则对基址寄存器插入前置伪指令：
   - `PseudoInstruction::LoadImmediate { purpose: BaseAddress }`

也就是说，系统不是靠 AST 做访存序列化，而是利用：

- 先前的字段类型和格式化逻辑保证打印结果可靠
- 再从格式化后的汇编反向识别需要准备的执行上下文

这是一种非常实用的工程折中。

### 10.2 CSR 指令前置值准备

对于 CSR 写类指令，例如 `csrrw x10, mstatus, x11`、`csrrs x5, fflags, x6`，随机序列生成还会：

- 识别源寄存器 `rs1`，例如上面的 `x11` 或 `x6`
- 为其插入一条 `li`
- 随机装入一个满足该 CSR 合法域的值

也就是说，对于 `csrrw x10, mstatus, x11` 这类主指令，最终序列通常会先准备：

- `li x11, <legal_value_for_mstatus>`
- `csrrw x10, mstatus, x11`

这一步依赖 `WritableCsr::from_name` 和对应的合法值生成逻辑。

### 10.3 浮点 `fflags` 线性化

旧的 `RandomConfig.append_fflags_readback` 尾部读回已经删除。现在调用者必须通过
`FloatingPointExecutionConfig.fflags_initial_values` 提供非空的 5-bit 初值域。对每条 scalar/vector
浮点 target，生成器会：

1. 在全部 source/vector helper 之后保存 ambient `fflags`；
2. 写入本条 target 的 concrete sticky 初值；
3. 执行主指令；
4. 用一条 `CSRRW` 把结果写到从普通可比较整数域临时租用的 helper register，同时恢复 ambient flags。

static scalar 的典型序列是：

```text
csrrs  x28, fflags, x0
csrrwi x0,  fflags, <initial>
fadd.s f0, f1, f2, rne
csrrw  x29, fflags, x28
```

最后一条写入 x29 的值是 `initial | target-raised-flags`。`rm=dyn` 或 vector-FP 还需要独立保存
`frm`，因此总共要求至少三个普通可比较整数域内、未被目标占用的临时 helper register。x28/x29/x30/x31
只是优先租用顺序，不是永久保留区；record-only 域永远不会被租用。空初值域、保留高位、重复值或 helper
不足都会直接返回结构化错误。

这样最终得到的不是“只包含主指令”的序列，而是：

```text
前置伪指令*
主指令
后置伪指令*
```

这正是 `InstructionSequence<T>` 的意义。

## 11. `MemoryAccessInstruction` 如何贯穿到最终导出类型

一旦某条指令在 JSON 里带了 `memory_access.offset_operand`，宏在生成 struct 和 enum 时就会继续生成：

- `impl MemoryAccessInstruction for <InstructionStruct>`
- `impl MemoryAccessInstruction for <InstructionEnum>`

其效果是：

- 对具体指令结构体，可以直接读出运行时 offset。
- 对上层扩展枚举、架构枚举、顶层 `RiscvInstruction`，也可以层层透传读取 offset。

这让“访存感知”不只服务于随机生成，也服务于运行时分析。

## 12. 最终产物是什么

站在最终用户视角，本仓库产出的核心产物是 `riscv-instruction` crate，它具备以下特征：

### 12.1 导出了完整的指令模型

所有指令都以强类型 Rust 结构体和枚举暴露，包括：

- 普通指令
- 压缩指令
- 标准扩展
- 多数 `Z*`、`S*`、`Zv*` 扩展

当前 `assets/riscv_instructions.json` 对应：

- `1151` 条指令
- `55` 个扩展

### 12.2 导出了两套组织方式

- `merged_instructions`
- `separated_instructions`

这让用户可以根据场景选择“跨架构统一视图”或“按架构完全分离视图”。

### 12.3 所有导出模型都可随机生成

随机生成不仅支持：

- 单个基础类型
- 单条具体指令
- 某个扩展下的随机指令
- 顶层任意随机指令

还支持：

- 自动生成带前置/后置伪指令的 `InstructionSequence`
- 按配置限制寄存器范围、访存偏移范围和 CSR 域

因此这里的“随机生成”不是附加 demo，而是整个类型系统的一等能力。

## 13. 当前仓库里最值得记住的三个关键点

### 13.1 真正驱动最终 crate 的是 `riscv_instructions.json`

当前只有一份正式 JSON 资产：

- `assets/riscv_instructions.json`

它由 parser 主流程直接生成，并且已经包含 `memory_access` 元数据。

### 13.2 `instruction_fixer.rs` 是工作流的“规范化核心”

如果没有这层，Unified DB 到 Rust 类型系统之间会有大量命名、语义和格式不匹配的问题，最终很难稳定生成可用 API。

### 13.3 随机生成能力不是手写在每条指令上的

它本质上是：

- 基础类型提供约束模型
- JSON 提供操作数字段语义
- 宏统一派生实现

所以这套系统能随指令集扩展一起扩展，而不需要为每条新指令单独写随机逻辑。

## 14. 推荐把这条链路记成一句话

可以把整个工程概括成一句话：

> 先把 `riscv-unified-db` 的 YAML 解析成一个足够规范、足够类型化、带访存语义的中间 `Instruction` 数据集，再用过程宏在编译期把这份数据集整体展开成 Rust 指令类型系统，并让随机生成能力沿着类型层次自动附着到所有最终导出模型上。

## 15. 当前工作流对应的常用命令

如果要刷新整条链路，当前仓库里最接近真实流程的命令如下：

前提：

- 你已经把 `riscv-unified-db` 仓库内容准备到 `assets/riscv-unified-db`。

```bash
# 1. 从 riscv-unified-db 重新解析并生成最终 JSON 与报告
cargo run -p riscv-instruction-parser

# 2. 编译最终 crate，触发过程宏重新读取 JSON 并生成全部指令代码
cargo check -p riscv-instruction

# 4. 如需做完整校验，再运行测试
cargo test -p riscv-instruction
```

从工作流角度看，步骤 2 是当前仓库里最容易忽略、但又最关键的一步。
