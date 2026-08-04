# RISC-V 扩展关系模型

扩展关系的机器可读真相是
[`assets/riscv_extensions.json`](../assets/riscv_extensions.json)。该文件包含当前 Unified DB
中的全部扩展元数据，以及没有独立指令 YAML 的能力扩展；生成的 `RV32Extensions` 和
`RV64Extensions` 也来自这份 catalog，不再从“哪些目录恰好拥有指令文件”反推扩展全集。

## 表达方式

每个扩展按 RV32/RV64 分别保存一组 requirement branches。branches 是析取关系；一个
branch 内：

- `all_of` 中的扩展必须全部由调用方显式提供；
- `none_of` 中的扩展必须全部不存在；
- 至少满足一个 branch，扩展才合法。

这种 DNF 表达可以无损表示 Unified DB 的 `allOf`、`anyOf`、`oneOf`、`not`、`if/then`
和 `xlen` 条件。例如：

- `B` 的 branch 是 `all_of = [Zba, Zbb, Zbs]`，没有错误地包含 `Zbc`；
- `Zcb` 明确要求 `Zca`；这条关系目前只写在 Unified DB 的描述文本中，因此由规范补丁
  转成机器可读约束；
- `C` 永远需要 `Zca`，RV32 同时选中 `F` 时必须走包含 `Zcf` 的 branch，选中 `D` 时
  必须走包含 `Zcd` 的 branch；
- `Zcmp`、`Zcmt` 的 branch 使用 `none_of = [Zcd]`；
- `Zclsd` 仅存在于 RV32，要求 `Zilsd + Zca` 且 `none_of = [Zcf]`；
- `Supm` 的 `if S then Ssnpm, otherwise Smnpm` 被保存为两个明确的条件分支。

## 数据来源与规范补丁

parser 先读取 Unified DB 的扩展 YAML，并选择最新 ratified version（没有 ratified version
时选择最后一个 version）。随后应用一层有名字、可测试的批准规范补丁，用来补齐当前
上游 YAML 尚未表达完整的关系：

- `M -> Zmmul`；
- `Zihpm -> Zicsr`；
- `Zicfilp -> Zicsr`；
- `Zicfiss -> Zicsr + Zimop + Zaamo`，不依赖 `Zcmop`；
- `Zcb -> Zca`；
- `Zfbfmin -> F`；
- Zfinx、half/BF16 vector 和 vector crypto 的基础链；
- pointer masking 的 RV64 适用范围；
- 尚未进入当前 Unified DB YAML 的 ratified `Ziccid`；
- 标准缩写 `G = I + M + A + F + D + Zicsr + Zifencei`。

Profile properties（例如 Unified DB 中作为 `VLEN` 参数出现的约束）不会被误识别成 ISA
扩展。`Zvl64b -> Zvl32b`、`Zvl128b -> Zvl64b` 等真正的扩展关系则会保留。

## 严格校验语义

校验只检查调用方传入的原始集合，绝不计算或写回依赖闭包：

- `validate_rv32_gnu_extensions` / `validate_rv64_gnu_extensions`；
- `validate_rv32_spike_extensions` / `validate_rv64_spike_extensions`；
- `try_build_rv32_gnu_march` / `try_build_rv64_gnu_march`；
- `GenerationPlan` 驱动的 `generate_sequences` / `generate_instructions`。

`GenerationPlan::with_enabled_extensions` 用于声明不需要生成指令的能力扩展。例如 M 的
`Zmmul` 依赖需要显式启用，但不必为 Zmmul 请求单独的生成数量。所有依赖和冲突会在
随机采样前一次性校验；失败返回错误，不修改 plan。

扩展本身通过校验后，生成器还会在选择 target variant 之前检查 Unified DB 为具体指令
记录的 `required_extensions`。例如只请求 `Zcb + Zca` 时，仍可按请求数量生成 Zcb target，
但不会选择额外要求 `Zba` 或 `M/Zmmul` 的 Zcb 指令；生成器不会补扩展，也不会先生成再
删除 target。调用方还可使用 `generate_sequences_with_rng_filtered` 把实现级 mnemonic
能力合同合并进同一个候选域。若某个请求扩展的合法候选域为空，直接返回错误。

当前冻结 Unified DB 把 32 条 `vlux/vlox/vsux/vsox[seg*]ei64.v` 记录放在宽泛的
`Zvl32b` bucket，却没有结构化表达 64-bit index EEW 所需的 `Zve64x`。parser 因此为这
32 条具体指令补入 `Zve64x` 及其传递依赖；只声明 `Zve32x` 的 exact capability set 会在
采样前排除这些 target，而 `ei8/ei16/ei32` family 不会获得这个额外依赖。该修正不会自动
修改调用方的扩展集合，也不会在 GNU 拒绝后删除已经生成的 target。

未检查的 `build_rv32_march` / `build_rv64_march` 也只编码调用方明确给出的名字，不再注入
依赖、聚合子扩展或 GNU compatibility overlay。需要错误结果的调用方应使用 `try_build_*`。
