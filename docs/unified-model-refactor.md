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

## 当前进展

- 已完成阶段 0 的第一步：共享 IR 类型已从 parser 私有模块抽离到 [riscv-instruction-schema/src/lib.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-schema/src/lib.rs)。
- `riscv-instruction-parser` 与 `riscv-instruction-macros` 现在都直接依赖共享 schema crate，不再经过 parser 私有 `types.rs`。
- [riscv-instruction-parser/src/types.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-parser/src/types.rs) 已删除，旧兼容壳已经清理掉。
- 统一语义骨架目前先内嵌在 [riscv-instruction-schema/src/lib.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-schema/src/lib.rs) 里，通过 `Operand.kind / usage / presentation` 这些接口逐步替代旧的薄 `OperandType` 心智模型。
- schema 层新增了更偏“生成语义”的 helper，例如 `OperandType::is_restricted_immediate_family`、`OperandType::supports_numeric_mutation`、`Operand::uses_inline_boolean_value`，宏不再自己维护另一份相同规则。
- [riscv-instruction-macros/src/code_gen/analysis.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/code_gen/analysis.rs) 已开始消费 schema 层提供的规范化签名做共享分析，而不是继续完全盯着旧薄 IR 字段。
- [riscv-instruction-macros/src/code_gen/analysis.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/code_gen/analysis.rs) 的受限寄存器生成现在直接基于 `register_semantics`，不再先退化成旧 `OperandType` 再反推寄存器基类。
- 运行时寄存器层已经开始收敛到统一实现：[riscv-instruction-types/src/lib.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-types/src/lib.rs) 现在引入了 `Register<P>` + `RegisterProfile`，用共享实现承载整数 / 基址 / saved / 浮点 / 向量寄存器族，旧公开类型名暂时保留为别名壳。
- [riscv-instruction-macros/src/code_gen/structs.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/code_gen/structs.rs) 里共享/分离结构体生成流程已经抽成公共 helper，结构体字段、数值变异、内存偏移提取都开始统一走一套流程。
- [riscv-instruction-macros/src/code_gen/types.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/code_gen/types.rs) 的受限立即数生成不再为每个 `OperandType` 各自手写一整份 `Random` / `NumericOperandMutation` 模板，而是先归一成 `ImmediateRuntimeKind` 再复用 signed / unsigned / fixed 三类生成路径。
- parser/fixer 的名字驱动兜底推断也开始收敛到共享模块：[riscv-instruction-parser/src/operand_inference.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-parser/src/operand_inference.rs) 现在统一承载 `is_synthesizable_operand_name`、位宽兜底、`Unknown -> kind` 这些规则，避免 parser 和 fixer 各自维护一套重复表。
- schema 层现在已经补上序列生成语义：[riscv-instruction-schema/src/lib.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-schema/src/lib.rs) 新增了 `InstructionSequenceSemantics` 与 `Instruction::sequence_semantics()`，把内存基址、CSR 写源、PC 相对跳转目标、浮点副作用这些信息收敛成结构化 metadata。
- 这一步又继续往前收了一层：schema 现在已经有了显式的 `InstructionSemantics`，不再只保留“给 sequence 用的一层薄 hints”；parser 会直接从 unified-db 的 `operation()` / operand 集合里推断 CSR 读写、寄存器跳转目标、浮点/向量寄存器触达等行为语义。
- `Instruction::sequence_semantics()` 也不再硬编码匹配 `csrrw` / `jalr` / `c.jr` 这些指令名，而是改成从 `InstructionSemantics + memory_access` 投影出来；宏侧 `map_csr_operand_type()` 同样已经改成消费这份语义，而不是继续靠指令名字猜 `ReadableCsr` / `WritableCsr`。
- 这一轮继续把 sequence 这条路径从“专用投影 struct 直连宏”往回收：schema 现在直接暴露了 `memory_base_operand_name / writable_csr_operand_name / pc_relative_target_operand_name` 这一类 helper，宏侧生成 `#[sequence(...)]` 和 CSR 类型映射时已经优先消费这些统一 helper；`InstructionSequenceSemantics` 仍保留为兼容投影壳，但不再是主通路。
- parser 现在不再把 unified-db 的目录名直接当作最终 extension 归属，而是优先读取 `definedBy.extension.name`。这意味着最终生成的 `riscv-instruction` crate 里的 extension 集合真正来自 unified-db 本身，而不是来自仓库目录组织方式；像压缩/向量这一类之前被目录分组掩盖的真实边界，现在已经能反映出来。
- 运行时层新增了 [riscv-instruction-types/src/lib.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-types/src/lib.rs) 里的 `InstructionSequenceHints`、`CsrWriteSequenceSetup`、`SequenceIntegerRegisterOperand`，让“如何为一条指令补前后置伪指令”开始有统一接口，而不是散落在宏里硬猜。
- [riscv-instruction-macros/src/random.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/random.rs) 现在会从 `#[sequence(...)]` 生成 `InstructionSequenceHints` 实现；结构体直接落到字段，包装 enum 则自动把这些 hints 向内层单字段变体透传。
- [riscv-instruction-macros/src/code_gen/structs.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/code_gen/structs.rs) 也开始基于 schema 自动发出 `#[sequence(...)]`，所以“序列生成所需语义”已经打通为 `unified-db -> schema -> codegen -> runtime hints` 这一条显式链路。
- `RandomInstructionSequence` 的主路径已经去掉格式化字符串 + 正则回推，改成直接消费 `InstructionSequenceHints`；同时受限寄存器 newtype 也通过 `DeriveValidatedValue` 自动实现 `SequenceIntegerRegisterOperand`，不再假设所有寄存器操作数最终都必须是某一个具体公开寄存器类型。
- 普通 validated newtype 的随机范围推导也已经从 [riscv-instruction-macros/src/random.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/random.rs) 挪回 [riscv-instruction-macros/src/validated_value.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/validated_value.rs) 生成：`DeriveValidatedValue` 现在会额外实现 [ValidatedValueRandomRange](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-types/src/lib.rs)，由类型自身声明“如何从 `RandomConfig` 推导可采样范围”，`DeriveRandom` 只保留通用采样循环。
- [riscv-instruction-types/src/lib.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-types/src/lib.rs) 里的多类手写 immediate runtime（如 `ShiftAmount`、`CompressedImmediate`、`VectorImmediate` 等）也已经开始复用 `ValidatedValueRandomRange` 推导边界，而不是各自重复一份 `MEM_AWARE + RandomConfig` 范围裁剪逻辑。
- 这一轮继续把 `riscv-instruction-types` 里剩余的 immediate runtime 胶水逻辑收敛成局部模板宏：`ShiftAmount`、压缩/向量 immediate、线性化 branch/jalr 固定立即数，以及 `FloatImmediate{16,32,64,128}` 这几组原本重复的 `Random` / `NumericOperandMutation` / `Display` 实现已经统一走共享模板，减少运行时层的重复样板代码。
- schema 层现在继续承接了更多“运行时语义 helper”：`ImmediateKind` 已能直接回答 `is_restricted_runtime_family / runtime_base_type_name / sampler_function_name / fixed_value / supports_inline_boolean_value`，`RegisterSemantics` 也能直接给出 `plain_runtime_type_name / preferred_alias_type_name / runtime_display_format / runtime_type_label`，codegen 不再维护第二份并行表。
- [riscv-instruction-macros/src/code_gen/utils.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/code_gen/utils.rs)、[riscv-instruction-macros/src/code_gen/types.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/code_gen/types.rs) 和 [riscv-instruction-macros/src/code_gen/analysis.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/code_gen/analysis.rs) 已改成直接消费这些 schema helper；原来 macros 私有的 `ImmediateRuntimeKind` 和寄存器显示/随机域字符串表已经清理掉。
- 运行时层剩余的小型重复 glue 也进一步收敛：[riscv-instruction-types/src/lib.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-types/src/lib.rs) 里的 `CSRAddress` / `RoundingMode` / `FenceMode` 共用统一宏，[riscv-instruction-types/src/csr.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-types/src/csr.rs) 里的 `ReadableCsr` / `WritableCsr` 也改成共享 selector 模板。
- [riscv-instruction/src/march_util.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction/src/march_util.rs) 已经把原先“march 规则一套 `match`、CSR 域规则另一套 `match`”的平行逻辑收敛成单一 `ExtensionBuildState`。现在扩展只需要走一遍统一规则收集，就能同时导出 `-march` 和 CSR 配置，避免两份表继续漂移。
- 继续往前收敛后，`march_util` 现在也不再把所有 companion 依赖都写死在那份大 `match` 里，而是优先消费 parser 从 unified-db 产出的 `required_extensions`，再只保留一层显式命名的 GNU `as` 兼容补丁。这让“规范依赖”和“工具链兼容”终于变成两层可区分的逻辑，而不是继续糊在一起。
- 再往前一步，`march_util` 里原来混在“浮点基类开关”里的若干隐式附带项也开始被剥离回数据层：例如 `F -> zfa`、`Q -> zfhmin` 这种旧硬编码不再由表示层偷偷注入，而是交给 `required_extensions` 决定。现在 `march_util` 主要只负责三件事：extension 自身表示、CSR 域提示、少量 GNU `as` 兼容补丁。
- 配合最新 unified-db 的 extension 归属变化，`march_util` 这一轮也顺手修掉了 `Sm -> rv32i_sm/rv64i_sm` 这类 GNU `as` 不接受的 march 输出，当前 release 验证重新收敛到只有工具链尚未支持的 `RV32_Zalasr` / `RV64_Zalasr` 两个跳过项。
- 这一轮又把 `march_util` 里剩余的命名规则进一步收进了一张显式表：同一个 extension 的主表示、CSR 域提示、GNU 兼容补丁现在会落在同一条规则里，不再散落在多组 `match` / 名字数组里；同时也顺手删掉了 `I -> zilsd` 的重复兼容注入，并补上了 `B / Zaamo / Zabha / Zcmop / Smdbltrp / Sdext` 这些关键边界的单测。
- 这一轮重构后已重新通过全链路验证：最新 unified-db 可以重新 parse 并产出 JSON，`cargo test -p riscv-instruction --lib` 与 `RISCV_TEST_THREADS=4 cargo test --release -p riscv-instruction --lib -- --nocapture` 都通过；当前唯一跳过项仍只有 GNU as 尚未支持的 `RV32_Zalasr` / `RV64_Zalasr`。

## 当前问题

### 1. IR 抽象太薄，表达不出真正的操作数语义

当前 IR 的核心定义现在位于 [riscv-instruction-schema/src/lib.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-schema/src/lib.rs)。

- [`OperandType`](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-schema/src/lib.rs#L41) 只区分 `IntegerRegister`、`FloatingPointRegister`、`SignedInteger` 这类大类。
- [`Operand`](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-schema/src/lib.rs#L81) 只带 `name`、`bit_lengths`、`restrictions`。
- [`Instruction`](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-schema/src/lib.rs#L103) 也只挂了一个非常薄的 `memory_access`。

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

### 4. 随机生成逻辑仍有局部类型驱动痕迹，但主干已经开始转向语义模型

这个问题之前非常严重，证据在 [riscv-instruction-macros/src/random.rs](/home/canxin/Git/riscv_research/riscv-instruction-crates/riscv-instruction-macros/src/random.rs)。

当前状态已经比原来好一截：

- 指令序列生成主路径已经不再看格式化字符串，也不再靠正则猜测寄存器名字。
- 序列所需的寄存器投影也不再假设字段一定是某个具体 `Register<P>`，而是走统一的 `SequenceIntegerRegisterOperand`。
- 结构体/enum 的序列 hints 已经由 schema 驱动生成。
- validated newtype 的随机范围推导也已经回收到类型自身的 `ValidatedValueRandomRange` 实现，不再让 `DeriveRandom` 解析 `validated(random_domain = ...)` 属性后自己推导配置范围。

但剩余问题仍然存在：

- 仍有一些特殊立即数类型（例如固定值 branch/jalr immediate、vector immediate、shift amount）保留手写 `Random` / `NumericOperandMutation` 实现。
- 这些实现有明确理由，但还没有完全提升成统一 descriptor + sampler 组合。
- 后续如果继续收敛，最好把“随机来源 / 物理 bank / 展示策略 / memory-aware”继续抽到更显式的 runtime descriptor 上。

### 5. 指令序列生成这一块已经完成第一轮去字符串化

这一块现在已经从“格式化主指令 + 正则”迁到了“schema 生成结构化 hints + runtime 直接消费 hints”。

已经完成的点：

- `memory_access` 不再靠字符串回推。
- CSR 写入前置值注入不再靠格式化后再解析 CSR 名字与 `rs1`。
- `jalr/c.jr/c.jalr` 的 PC 相对 setup 已经改成结构化 `LoadLabelAddress` 路径。
- 浮点后置 `fflags` 捕获也不再扫描汇编文本，而是直接看 `touches_floating_point`。

剩余余量主要在于：

- 这些 hints 目前仍是“为 sequence generation 服务的专用语义”，还没有进一步并回更通用的 instruction semantics 层。
- 如果后续继续统一，还可以把这套 hints 和 memory/CSR/fence 等其他行为语义汇总成更完整的 `InstructionSemantics`。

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

这一步不需要为了历史包袱保留旧类型壳：

- 可以直接把字段收敛到统一值类型。
- 需要保留的是语义信息，而不是旧 API 的碎片化名字。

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
5. 最后处理 Display 和剩余的共享分析清理。

原因是：

- 第 1 到 3 步能先把系统从“靠命名约定勉强跑”拉回到“靠语义模型驱动”。
- 第 4 步才是真正的 API 收敛。
- 如果一上来先砍运行时类型，当前 derive/random 整套都会一起爆。

按当前代码状态看，上面这条顺序已经实际推进到：

1. 阶段 0 已完成。
2. 阶段 1 已完成第一轮骨架化，`OperandKind / usage / presentation / register_semantics / runtime_immediate_kind` 已经能支撑主要 codegen 决策。
3. 阶段 2 已完成主干迁移，随机范围、序列 hints、受限立即数运行时决策都已经主要走 schema helper。
4. 阶段 3 已完成寄存器统一实现与立即数 runtime 大量去重，但“最终指令字段完全收敛到更少的物理值类型”还没彻底收尾。
5. 阶段 4 和阶段 5 已经有第一轮成果，但还没有把所有行为语义统一折叠成一个完整 `InstructionSemantics`。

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

- 把 `InstructionSequenceSemantics` 扩成更完整的 `InstructionSemantics`，把 memory / CSR / branch / floating side effects / aggregate operand 规则真正收敛成一个统一语义入口。
- 继续压缩最终运行时公开类型，让“物理相同、只是角色不同”的寄存器字段进一步脱离上下文类型名。
- 评估 `march_util` 的 `ExtensionBuildState` 是否值得继续抽成共享 extension capability 数据层，避免 march / CSR / parser / fixer 对扩展知识继续各自留壳。

如果下一轮继续深入，我建议优先顺序是：

1. 先统一 `InstructionSemantics`，让 sequence / memory / CSR / jump 语义真正合流。
2. 再继续压缩最终运行时公开类型，把字段级 API 再收敛一轮。
3. 最后决定是否把 extension capability 模型彻底外提，做成共享数据层。
