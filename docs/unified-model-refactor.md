# 统一 IR / 最终指令模型重构方案

## 背景

当前项目里有两套彼此耦合但语义并不统一的模型：

- `riscv-instruction-parser` 里的中间 IR 更像“解析结果容器”。
- `riscv-instruction` / `riscv-instruction-types` 里的最终模型更像“可随机生成、可显示、可验证的运行时值类型”。

问题不只是“两套类型重复”，而是两套类型的抽象边界完全不一致：

- IR 只表达了 `OperandType + bit_lengths + restrictions`，语义粒度太粗。
- 最终模型把“物理值类型、约束、随机策略、显示风格、操作数角色”全都压进 Rust 类型名。
- 宏代码只能靠大量特判把 IR 投影成最终类型，所以越写越歪。

这份文档的目标不是直接定所有实现细节，而是先把重构方向收束成一条统一路线。

## 当前问题

### 1. IR 抽象太薄，表达不出真正的操作数语义

当前 IR 的核心定义在 [riscv-instruction-parser/src/types.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-parser/src/types.rs)。

- [`OperandType`](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-parser/src/types.rs#L41) 只区分 `IntegerRegister`、`FloatingPointRegister`、`SignedInteger` 这类大类。
- [`Operand`](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-parser/src/types.rs#L81) 只带 `name`、`bit_lengths`、`restrictions`。
- [`Instruction`](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-parser/src/types.rs#L103) 也只挂了一个非常薄的 `memory_access`。

这导致 IR 无法显式表达下面这些本来就独立的维度：

- 物理寄存器银行：整数 / 浮点 / 向量。
- 编码域约束：`x0..x31`、压缩 `x8..x15`、`s0..s11` 这种集合。
- 操作数角色：目的寄存器、普通源寄存器、内存基址寄存器、CSR 写入源等。
- 生成策略：该操作数应该走 `RegisterConfig` 还是 `MemConfig`。
- 展示策略：应该显示成 `x8`、`s0`，还是特殊聚合格式。
- 跨操作数关系：不相等、成对、带栈调整的寄存器列表。

于是后面所有真实语义都只能在 fixer、宏、运行时 derive 里继续猜。

### 2. 最终模型把“角色”和“物理类型”混成了一堆 Rust 类型

当前基础类型定义在 [riscv-instruction-types/src/lib.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-types/src/lib.rs#L546)。

现在整数寄存器相关就已经裂成了多种类型：

- [`IntegerRegister`](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-types/src/lib.rs#L548)
- [`BaseAddressRegister`](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-types/src/lib.rs#L578)
- [`CompressedBaseAddressRegister`](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-types/src/lib.rs#L610)
- [`SavedIntegerRegister`](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-types/src/lib.rs#L658)
- [`CompressedSavedIntegerRegister`](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-types/src/lib.rs#L673)
- [`CompressedIntegerRegister`](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-types/src/lib.rs#L828)

这里面很多类型物理上其实都是同一个东西：整数寄存器编号。

真正不同的是：

- 允许的取值集合不同。
- 随机生成时使用的配置源不同。
- 显示时 ABI 别名不同。
- 某些指令语法对它们的角色解释不同。

这些差异本应是“元数据 / 约束 / 展示策略”，而不是“物理值类型”。

### 3. 代码生成阶段把约束继续炸成更多类型

宏代码最核心的坏味道在 [riscv-instruction-macros/src/code_gen/utils.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/code_gen/utils.rs#L77)。

`operand_to_typed_struct` 现在会把一个 IR 操作数映射成：

- 基础寄存器类型。
- 特殊“基址寄存器”类型。
- 特殊“saved” 类型。
- 按操作数名和约束动态拼接出来的 `Restricted...` 类型。
- 带 `MEM_AWARE` 泛型布尔位的立即数类型。

也就是说，现在最终模型不是由“统一的值类型 + 元数据”构成，而是由“海量上下文特化类型”构成。

这会产生三个直接后果：

- 公共 API 越来越碎。
- 宏、derive、测试都只能继续依赖类型名约定。
- 同一个物理值在不同指令里完全无法统一抽象。

### 4. 随机生成逻辑依赖类型名字符串，不依赖语义模型

这个问题很严重，证据在 [riscv-instruction-macros/src/random.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/random.rs#L150)。

当前 `DeriveRandom` 会通过 `stringify!(#name)` 再 `contains("IntegerRegister")`、`contains("BaseAddressRegister")` 之类去决定：

- 用 `RegisterConfig.integer_register_range`
- 还是 `MemConfig.register_number_range`
- 还是 `MemConfig.immediate_ranges`

这意味着：

- 行为不是由类型语义驱动，而是由命名驱动。
- 任何重命名、统一类型、抽象泛型都会把随机逻辑打碎。
- 现在这些碎片化类型之所以“看似能工作”，只是因为所有代码都在互相迎合命名约定。

### 5. 指令序列生成还在靠格式化字符串反推语义

`RandomInstructionSequence` 的实现目前直接格式化主指令，再用正则去猜是不是内存访问、是不是 CSR 写入，位置在 [riscv-instruction-macros/src/random.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/random.rs#L376)。

这说明我们虽然已经有了部分 `memory_access` 元数据，但最终生成序列时并没有真正使用“结构化语义”。

这类代码短期能跑，长期一定会继续长出更多特判。

### 6. “共享指令 / 分离指令”分析也建立在一个过弱的 IR 之上

`analyze_instruction_sharing` 目前只比较：

- 操作数名字。
- 各 ISA 下 bit length。
- 汇编语法。

位置在 [riscv-instruction-macros/src/code_gen/analysis.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/code_gen/analysis.rs#L287)。

它甚至还要单独为 `SavedRegListWithStackAdj` 做一次“问题操作数”的特判拆分，位置在 [riscv-instruction-macros/src/code_gen/analysis.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/code_gen/analysis.rs#L232)。

这说明：

- 当前 IR 不能自然表达“同名指令在不同 ISA 下的真实差异”。
- 共享分析不是建立在语义等价之上，而是建立在几个脆弱字段之上。

## 统一模型应该长什么样

这里先给结论：

- 中间 IR 和最终运行时模型不能完全是同一个 Rust struct。
- 但它们必须共享同一套“操作数语义模型”。

也就是说，应该统一的是“领域模型”，不是简单把解析 struct 直接当运行时 struct。

### 统一后的分层

建议最终分成三层：

1. `schema / ir` 层
   - 表达指令定义、操作数语义、约束、展示、生成策略。
   - 来源是 unified-db。
   - 不关心随机值本身。

2. `value` 层
   - 表达物理运行时值。
   - 例如整数寄存器、浮点寄存器、向量寄存器、立即数、CSR。
   - 这些值类型应该尽量统一、尽量少。

3. `generated instruction` 层
   - 具体每条指令的 Rust struct / enum。
   - 字段使用统一值类型。
   - 结构体自身挂一份 schema 元数据或可访问的静态定义。
   - 验证、显示、随机生成都基于 schema 元数据，而不是基于字段类型名猜。

## 建议的新领域模型

建议把 parser 当前 `types.rs` 里的“核心 IR 类型”抽成一个独立共享 crate。

名字建议二选一：

- `riscv-instruction-schema`
- `riscv-instruction-ir`

我更倾向 `schema`，因为它更准确地表达“这是统一定义，不是解析过程私有实现”。

### 1. 指令定义

```rust
pub struct InstructionDef {
    pub name: String,
    pub extension: ISAExtension,
    pub isa_bases: Vec<ISABase>,
    pub operands: Vec<OperandSpec>,
    pub assembly: AssemblySpec,
    pub semantics: InstructionSemantics,
}
```

这里 `InstructionSemantics` 至少应该收纳：

- 内存访问。
- CSR 访问。
- 前置伪指令需求。
- 共享 / ISA 特异性判定所需的规范化语义字段。

### 2. 操作数定义

```rust
pub struct OperandSpec {
    pub key: String,
    pub kind: OperandKind,
    pub encoding: OperandEncoding,
    pub constraints: OperandConstraints,
    pub usage: OperandUsage,
    pub presentation: OperandPresentation,
}
```

这里最重要的是把现在揉在一起的几件事拆开：

- `kind`
  - 这是“它本质是什么值”。
- `encoding`
  - 这是“它在某 ISA 下编码宽度 / 允许值域是什么”。
- `constraints`
  - 这是“它额外受到哪些值约束 / 关系约束”。
- `usage`
  - 这是“它在指令语义里扮演什么角色”。
- `presentation`
  - 这是“它序列化 / 显示 / asm 输出时希望长什么样”。

### 3. 操作数 kind

```rust
pub enum OperandKind {
    Register(RegisterSpec),
    Immediate(ImmediateSpec),
    Csr(CsrSpec),
    RoundMode,
    FenceMode,
    FliConstant,
    SavedRegListWithStackAdj { xlen_dependent: bool },
    RegisterPair(RegisterPairSpec),
}
```

### 4. 寄存器语义

```rust
pub struct RegisterSpec {
    pub bank: RegisterBank,
}

pub enum RegisterBank {
    Integer,
    FloatingPoint,
    Vector,
}
```

注意这里故意不把“base address register”“saved register”塞进 `RegisterBank`。

因为那些不是物理 bank，而是角色 / 约束 / 展示策略。

### 5. 编码域与约束

```rust
pub struct OperandEncoding {
    pub bit_widths: HashMap<ISABase, u8>,
    pub allowed_values: Option<ValueDomain>,
}

pub struct OperandConstraints {
    pub multiple_of: Option<u64>,
    pub min_max: Option<(i64, i64)>,
    pub forbidden_values: Vec<i64>,
    pub odd_only: bool,
    pub relations: Vec<OperandRelation>,
}

pub enum OperandRelation {
    DistinctFrom(String),
}
```

`ValueDomain` 可以继续细化，例如：

- 全整数寄存器 `0..=31`
- 压缩整数寄存器 `8..=15`
- saved 集合 `{8, 9, 18..27}`

### 6. 操作数角色

```rust
pub enum OperandUsage {
    Destination,
    Source,
    MemoryBase,
    MemoryOffset,
    CsrAddress,
    CsrWriteSource,
    SyntaxOnly,
    Aggregate,
}
```

这是当前代码里最缺的一层。

有了它：

- `BaseAddressRegister` 这类角色就不需要做成值类型。
- 随机生成时就知道该走 `MemConfig` 还是 `RegisterConfig`。
- 前置伪指令生成时也可以直接用语义，不需要再正则扫字符串。

### 7. 展示策略

```rust
pub enum OperandPresentation {
    PhysicalName,
    AbiAliasPreferred,
    Custom,
}
```

例如：

- 普通整数寄存器默认 `x8`
- 某些 saved 语义寄存器可以显示成 `s0`
- 但它们的底层值仍然是同一个 `IntReg`

这一步很关键，因为它把“显示风格”和“值类型”分开了。

## 建议的新运行时值类型

运行时值类型应该尽量少。

### 寄存器

建议最终统一成：

```rust
pub struct IntReg(u8);
pub struct FpReg(u8);
pub struct VecReg(u8);
```

或者更进一步：

```rust
pub struct Register<const BANK: RegisterBankConst>(u8);
pub type IntReg = Register<{ RegisterBankConst::Integer }>;
pub type FpReg = Register<{ RegisterBankConst::FloatingPoint }>;
pub type VecReg = Register<{ RegisterBankConst::Vector }>;
```

但从工程可控性看，第一版直接做三个具体类型就够了。

### 立即数

立即数可以保留两族：

- `Immediate<const BITS: u8>`
- `UImmediate<const BITS: u8>`

这两个是真正的值类型差异：

- 有符号 / 无符号不同。
- 位宽不同。

但建议去掉当前的 `MEM_AWARE` 泛型布尔位，把它挪到 `OperandUsage` 或 `GenerationPolicy`。

原因很简单：

- “是否内存相关”不是值类型属性。
- 它是操作数在指令里的角色属性。

### 特殊聚合类型

下面这些可以保留为特殊值类型：

- `SavedRegListWithStackAdj`
- `RegisterPair`
- `RoundMode`
- `FenceMode`
- `FliConstant`
- `ReadableCsr` / `WritableCsr` 这类 CSR 能力类型

这些是真的“值结构不同”或者“语义类别不同”，不只是寄存器角色不同。

## 代码生成层如何改

### 原则

不要再让代码生成器为每个约束组合都造一个 Rust 类型。

当前这种模式的问题不是“类型太多不好看”，而是：

- 所有后续逻辑都被迫依赖这些类型名。
- 任何新约束都会继续推高组合爆炸。

### 新模式

生成器应该产出两类东西：

1. 薄的运行时 struct
2. 静态 schema / metadata

例如：

```rust
pub struct RV32_I_LW {
    pub xd: IntReg,
    pub xs1: IntReg,
    pub imm: Immediate<12>,
}

impl InstructionSpecProvider for RV32_I_LW {
    fn spec() -> &'static InstructionDef { ... }
}
```

然后：

- `Display` 从 `assembly + presentation` 生成。
- `Random` 从 `OperandSpec.usage + constraints + domain` 生成。
- `validate()` 从 `OperandSpec` 生成。
- `RandomInstructionSequence` 从 `InstructionSemantics` 生成。

换句话说，运行时 struct 只承载值，规则全部由 schema 驱动。

## 应该统一掉的旧类型

下面这些建议逐步收敛到更少的值类型：

- `IntegerRegister`
- `BaseAddressRegister`
- `CompressedBaseAddressRegister`
- `SavedIntegerRegister`
- `CompressedSavedIntegerRegister`
- `CompressedIntegerRegister`
- 各种动态生成的 `Restricted...IntegerRegister...`

它们最终都应当映射成：

- `IntReg`
- 再附带不同的 `OperandSpec`

同理：

- `FloatingPointRegister`
- `CompressedFloatingPointRegister`
- 各种 `Restricted...FloatingPointRegister...`

最终收敛成：

- `FpReg`

向量寄存器本来已经比较接近统一形态，最终也应保持：

- `VecReg`

## 不建议强行统一的类型

有些东西不应该为了“看起来统一”而硬合并：

- `Immediate<BITS>` 和 `UImmediate<BITS>`
- `RoundMode`
- `FenceMode`
- `FliConstant`
- `SavedRegListWithStackAdj`
- CSR 读写能力类型

这些类型的存在不是历史包袱，而是表达真实的值域差异。

## 迁移策略

这件事不能一把梭重写，必须分阶段。

### 阶段 0：先抽离共享 schema crate

目标：

- 把 parser 的核心 IR 从 `riscv-instruction-parser` 私有类型中抽出来。
- 让 `riscv-instruction-macros` 依赖共享 schema，而不是直接依赖 parser crate。

收益：

- 先切断“代码生成器直接吃 parser 私有实现”的耦合。

### 阶段 1：把 IR 从“粗粒度 OperandType”升级成“语义拆分模型”

目标：

- 引入 `OperandKind / OperandUsage / OperandPresentation / OperandConstraints / OperandEncoding`。
- parser 与 fixer 改为填充这套模型。

收益：

- 这一步完成之后，后面的统一才真正有地基。

### 阶段 2：随机生成逻辑改成 schema 驱动

目标：

- 删除基于类型名 `contains(...)` 的逻辑。
- 删除“内存相关靠 `MEM_AWARE` 布尔型”这一层。
- 改为直接读 `OperandUsage` 和 `InstructionSemantics`。

这是第一优先级很高的一步，因为当前最脆弱的逻辑就在这里。

### 阶段 3：指令 struct 字段收敛成统一值类型

目标：

- 所有整数寄存器字段先统一成 `IntReg`。
- 浮点统一成 `FpReg`。
- 向量统一成 `VecReg`。
- 立即数保留 signed / unsigned 两大族。

这一步可以先做“内部统一，外部兼容”：

- 老类型先保留别名或兼容构造器。
- 公共 API 逐步迁移。

### 阶段 4：Display / 前置伪指令 / 内存语义全部改成 metadata 驱动

目标：

- 不再从格式化字符串反推内存访问。
- 不再从寄存器显示名反推角色。
- 直接使用 `InstructionSemantics`。

### 阶段 5：清理共享分析逻辑

目标：

- `are_instructions_identical` 比较完整语义，而不是只比较名字、位宽和语法。
- `SavedRegListWithStackAdj` 这种“不好合并”的特判应该自然消失，或者退化成普通语义比较结果。

## 我建议的实际落地顺序

如果现在就开始动，我建议按下面顺序推进：

1. 先新建共享 schema crate。
2. 先重构 parser/fixer 输出到新 schema。
3. 先把 `DeriveRandom` 的类型名匹配逻辑去掉，改成 schema 驱动。
4. 再统一寄存器运行时值类型。
5. 最后处理 Display、共享分析、兼容层清理。

原因是：

- 第 1 到 3 步能先把系统从“靠命名约定勉强跑”拉回到“靠语义模型驱动”。
- 第 4 步才是真正的 API 收敛。
- 如果一上来先砍运行时类型，当前 derive/random 整套都会一起爆。

## 一个重要判断

这次重构的重点不该是“把类型数量变少”。

真正重点应该是：

- 物理值类型统一。
- 角色与约束显式化。
- 生成逻辑改成读 metadata。
- parser IR 和最终模型共享同一套领域语义。

只要这四点成立，就算最后仍然保留少量特殊类型，这个架构也是健康的。

## 下一步建议

下一步最值得直接开干的是：

- 新建 `riscv-instruction-schema` crate。
- 先把现有 `Instruction / Operand / OperandType / OperandRestriction / MemoryAddressInfo` 迁过去。
- 然后在这个 crate 里演进出新的 `OperandSpec` 体系。

如果你认可这条路线，下一轮我建议直接开始做“阶段 0 + 阶段 1 的骨架”：

- 抽共享 crate。
- 定义新的 schema 类型。
- 让 parser 先输出新 schema。
- 先不改最终 public API，只改内部流转。
