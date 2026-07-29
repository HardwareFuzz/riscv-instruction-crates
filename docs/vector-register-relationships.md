# Vector register group 关系模型

## 规范基线

本模型按 RISC-V Vector 1.0 的 EEW/EMUL overlap 规则实现，并逐条加入 vector memory、permutation、
mask 和 crypto 的专用 reserved encodings。审计时使用的官方 ISA manual checkout 为：

```text
repository: https://github.com/riscv/riscv-isa-manual.git
branch:     main
commit:     4757308fad67f6a8bc7235703d4bb8101ccf296a
```

关键规范位置是 `src/unpriv/vector-common.adoc` 的 `norm:vreg_source_eew_rsv`、
`norm:vreg_overlap_legal`、`norm:vreg_vmask_rsv`，以及 `src/unpriv/zvk.adoc` 的各条
`Reserved Encodings`。本仓库仍以 [Unified DB 数据源](unified-db-source.md)生成 instruction catalog；
manual checkout 只用于核对 Unified DB 当前没有结构化表达的 register-overlap 约束。

## 配置域

`VectorExecutionConfig.register_group_relationships` 是调用者提供的非空策略域：

```text
Disjoint
SourcesAlias
SourcesOverlap
AllOperandsAlias
DestinationAliasesSource
DestinationOverlapsLowSource
DestinationOverlapsHighSource
DestinationIsV0
```

这些名字描述必须真正出现在目标 encoding 中的关系，不是 preference。生成器会先对目标的每个
vector operand 计算 EEW、EMUL、物理 register count、alignment、segment field count 和 source/destination
角色，再只在所选策略能够满足时生成。若整个配置域对该 opcode、SEW、LMUL、VL 和 register range
没有合法布局，生成器返回错误；不会加入 `Disjoint`、换 opcode、扩大 register range 或修改调用者配置。

## 基础规则

source/source：

- 同一物理 vector register 不能在一条指令中作为两个不同 EEW 的 source；违反时 encoding reserved。
- `SourcesAlias` 要求两个 source 的 EEW、group size 和起始寄存器完全相同。
- `SourcesOverlap` 要求 EEW 相同并共享至少一个物理寄存器，但不能是完全相同的 group。
- `AllOperandsAlias` 要求所有 encoded vector operands 的 EEW、group size 和起始寄存器完全相同，
  且每一对 destination/source 都通过 opcode 专用限制。

destination/source：

- EEW 相同：可以使用完全相同的 register group。
- destination EEW 更小：destination 与 source 必须从同一个最低编号寄存器开始。
- destination EEW 更大：source EMUL 必须至少为 1，且 destination/source 的最高编号寄存器必须相同。
- reduction 使用规范的专用例外：scalar destination 可以占用任一 source group 中的物理寄存器。
- 非端点 partial overlap 没有策略表示；它是 reserved encoding，不会被随机数碰巧生成。

destination=`v0`：

- `DestinationIsV0` 显式要求 destination group 从 `v0` 开始；
- 普通 data destination 只在 unmasked 执行时允许这样做；
- target 读取 `v0` source mask 时，只有 mask result 或 reduction scalar result 可写 `v0`；
- `vmsbf.m/vmsif.m/vmsof.m` 的 masked 形式仍按更具体规则拒绝；
- `vadc/vsbc/vmerge` 等隐式读取 `v0` 且产生 data result 的形式同样拒绝；
- 配置的 vector register range 必须实际包含 `v0`，生成器不会自动扩大范围。

所有 group 仍验证：

```text
1/8 <= EMUL <= 8
group start 满足 EMUL/NREG alignment
group end <= v31
EMUL × NFIELDS <= 8
```

## 专用禁止关系

即使基础 EEW 规则允许，以下 destination/source overlap 仍被拒绝：

- indexed segment load 的 data destination 与 index `vs2`；
- `vmsbf.m`、`vmsif.m`、`vmsof.m`、`viota.m`；
- `vslideup.*`、`vslide1up.*`、`vfslide1up.*`；
- 所有 `vrgather*`；
- `vcompress.vm` 的 data source 或 mask source；
- vector crypto `*.vs` 的 destination 与 scalar element group `vs2`；
- `vsha2ch*`、`vsha2cl*`、`vsha2ms*` 的 destination 与 `vs1/vs2`；
- `vsm3c*`、`vsm3me*` 的 destination 与 `vs2`。

vector-vector AES 等没有额外禁止的 equal-EEW 形式继续遵循基础规则；例如 `vaesdf.vv vd,vs2`
允许 `vd=vs2`，而 `vaesdf.vs` 明确拒绝该关系。

## 初始化语义

alias/overlap 后，多个 operand 名称会指向同一物理 storage。staging 不能为每个名称分别写入不同
随机图像，否则后写入者会静默覆盖前一个 operand。实现按物理寄存器去重，每个共享 register 只执行
一次 `vl1re8.v` 初始化；同一 raw byte image 会按各 operand 的 EEW 解释。indexed offset 仍由专用
index pattern 最后建立，因此与 indexed-store data source 合法重叠时，共享 register 的最终内容就是
明确的 index/data 共享值，而不是未初始化状态。

本轮同时修正两个相关 EEW/EMUL 缺口：

- `vwred*`/`vfwred*` 的 scalar destination 和 accumulator 使用 2×SEW raw storage；vector source 仍用 SEW。
- vector crypto `*.vs` 的 `vs2` 是 128-bit scalar element group；在 VLEN≥128 时只占一个物理寄存器，
  不再错误地按当前 LMUL 扩成整个 vector group。

## Catalog 证据

checked-in catalog 的 RV32/RV64 展开共有 1354 个 vector variants。对每个关系使用单元素策略域逐一
构造；不适用的 target 必须返回“没有合法 requested relationship”错误。精确分母为：

| 关系 | 成功 variants | 显式拒绝 variants |
| --- | ---: | ---: |
| `Disjoint` | 1354 | 0 |
| `SourcesAlias` | 270 | 1084 |
| `SourcesOverlap` | 142 | 1212 |
| `AllOperandsAlias` | 444 | 910 |
| `DestinationAliasesSource` | 458 | 896 |
| `DestinationOverlapsLowSource` | 140 | 1214 |
| `DestinationOverlapsHighSource` | 142 | 1212 |
| `DestinationIsV0` | 1062 | 292 |

定向回归还逐一检查 narrowing low-end、widening high-end、reduction 任意 source overlap、extension
source EMUL≥1、不同 source EEW、slide/gather/compress/mask/indexed-segment/crypto reserved cases，
并验证 alias 后每个共享物理 register 只被 staging 一次。

## 尚未完成的关系

encoded source groups 仍避让 `v0`，但 `DestinationIsV0` 已覆盖 unmasked data destination 以及 masked
mask-result/reduction-scalar 例外，并显式拒绝 opcode-specific reserved cases。
instruction crates 现已暴露 typed `vtypei`、EEW/EMUL group reconstruction 和 concrete layout
validator；`riscv_fuzz_test` 使用它们为非 memory、单 destination target 建立跨指令 vector
RAW/WAR/WAW/result-feedback，并移除会覆盖 carried group 的后继 staging load。Vector memory、跨 hart
依赖仍需单独完成，不会通过非法 overlap、删除 target 或跳过 helper 来替代。
