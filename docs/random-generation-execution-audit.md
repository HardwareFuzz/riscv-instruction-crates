# 随机生成与可执行上下文审计

本文记录 `riscv-instruction-crates` 与 `riscv_fuzz_test` 的随机指令生成审计基线。文中带有
`2182be2`/1356 的段落是历史复现记录；当前生成数据基线已经切换到 Unified DB `79922bb4`。
它不是“未发现问题”的完成声明，而是把当前已证明的能力、已确认缺口和后续验收条件固定下来，
避免用局部测试通过替代全量指令可执行性证明。

## 数据基线

- Unified DB：`https://github.com/riscv-software-src/riscv-unified-db.git`
- 分支：`main`
- commit：`79922bb4fdf987be018cd3279a0bef1052ca67ad`
- 指令记录：1377 条
- 扩展记录：170 条
- 访存指令记录：587 条
- 固定宽度标量/原子访存：251 条 catalog 记录、440 个 RV32/RV64 变体
- 向量访存：310 条 catalog 记录
- cache-block 访存：4 条 catalog 记录、8 个 RV32/RV64 变体
- prefetch hint：3 条 catalog 记录、6 个 RV32/RV64 变体
- 带向量寄存器或向量状态语义的指令：674 条
- 带浮点寄存器或浮点状态语义的指令：214 条
- 控制流语义记录：18 条
- CSR 指令记录：6 条
- 当前生成器主线：`riscv-instruction-crates/main@ef74c3489d7ad0f0b97017f5a20c87dc0f9f164c`；该 revision 包含版本化 litmus
  与 stateful multi-hart property plan。fuzz harness 必须固定到同一 revision，不能混用旧 schema。

当前 1377 条指令共有以下结构化操作数：

| 操作数类别 | 数量 |
| --- | ---: |
| 整数寄存器 | 1750 |
| 浮点寄存器 | 396 |
| 向量寄存器 | 1295 |
| 无符号立即数 | 654 |
| 有符号立即数 | 66 |
| shift amount | 16 |
| rounding mode | 79 |
| CSR | 6 |
| fence mode | 2 |
| FLI 常量 | 4 |
| register pair | 1 |
| Zcmp register-list/stack-adjustment | 4 |

这些数字来自 checked-in 的 `assets/riscv_instructions.json`，是后续覆盖率和完成度审计的分母。

## 整数结果可比性与临时寄存器

`RegisterOperandConfig::record_only_integer_register_number_range` 是唯一的跨实现非比较结果区。默认整数角色
现在是三个边界清楚的连续区间：memory base 使用 `x5..x6`，record-only 使用 `x7`，普通可比较 operand/helper
使用 `x8..x31`。默认配置不存在“普通范围包含 x7、再靠采样器排除”的隐藏洞。
普通整数随机采样、寄存器依赖反馈、内存基址、控制流、原子/多核协议和所有 helper allocator 都排除该区；
动态 CSR target 可以把 `rd` 改写到该区，harness 只按 trace ID 记录写入，不做数值相等、地址/控制流使用、
上下文恢复或后续反馈。

配置校验强制 record-only 与普通整数范围、memory-base 范围分别不相交。普通 operand 与 memory base 之间只有
架构编码确实要求时才允许重叠，例如压缩 load/store 的两类寄存器都受限于 `x8..x15`。显式的 x0 constant-source、
discard-link 和 x1 return-address 场景属于命名架构角色，不从普通随机值域采样，因此无需为了覆盖这些场景把
普通范围扩大成 `x0..x31`。

原先 `CsrExecutionConfig::scratch_register_number_range` 与
`InstructionFetchFaultConfig::scratch_register_number_range` 已删除。确定性的 CSR、浮点、向量、wait、特权
return、table jump 和显式取指异常 helper 都从 `integer_register_number_range` 的可比较部分按当前 capsule
临时租用，排除原 target 的 live integer operands；结束后释放。默认优先租用 `x28..x31` 以保持稳定汇编
形状，但它们没有永久所有权，普通目标仍可使用。DRET 的 Spike external-debug Program Buffer 是唯一固定协议，
临时使用普通可比较的 x30/x31，并在二者不可用或属于 record-only 时直接报错。数量不足返回结构化错误，
不扩大范围、不占用 record-only、不换 opcode，也不删除目标。

## 全 catalog 自动执行基线

全量证明不再等待逐 opcode 手写数学公式。`riscv_fuzz_test` 的 `riscv-catalog-audit` 直接遍历
1377 条 catalog 记录及其全部 RV32/RV64 变体，对每个变体执行：精确 mnemonic 生成、typed opcode
identity 校验、GNU 汇编、Spike 执行、target trace、异常策略、唯一 continuation marker 和成功
`tohost` 退出验证。GNU/Spike capability 不足会成为稳定状态，不能删除记录或缩小分母。

历史固定 seed `0x434154414c4f475f` 的 2026-07-29 baseline 为：

| 最终状态 | catalog 指令数 |
| --- | ---: |
| `PASS` / `normal_exit` | 1294 |
| `ASSEMBLER_UNSUPPORTED` | 30 |
| `SPIKE_UNSUPPORTED` | 32 |
| 其他生成、依赖、异常、marker、trace、timeout、exit 失败 | 0 |

强制不变量全部成立：`catalog_total=reported_total=1356`、`silently_omitted=0`，互斥最终状态之和为
1356。30 条 GNU capability 缺口来自 `sctrclr`、`amocas.b/h`、`Zalasr` 和五条 `Zvabd`；32 条
Spike capability 缺口集中在 RV32 indexed EEW=64 vector memory family。RV32 `ld/sd` 已显式请求
`Zilsd` 并在 GNU/Spike 上通过。完整 JSON、Markdown 和逐失败 replay artifacts 由命令输出，定向回归
继续作为 family adapter 的回归锚点。

当前冻结基线的最新单 seed rerun（2026-08-06，instruction-crates
`2b9eda8a9e606067e1d5bb72bcce579791e2532b`）已经把历史工具缺口重新分类：1356/1356 record、2574/2574
variant attempts、`silently_omitted=0`；2534 个 GNU 可汇编 attempt 全部由 Spike 到达 target、marker 和
`tohost=1`，40 个 attempt 明确为 `sctrclr`、Zalasr 和 frozen Zvabd 0.7.0 的 GNU capability gap；当前
Spike capability gap 为 0。当前 generator pin 是 `3345b4df31051bc5111d9f1b8a09f852cfa3c8b8`（仅加强报告
不变量校验，catalog 生成输入不变）；精简结果见 fuzz 仓库的
[`catalog-audit-baseline-2182be2-rerun-2026-08-06.json`](../../riscv_fuzz_test/docs/catalog-audit-baseline-2182be2-rerun-2026-08-06.json)。

## 分层数值生成与无饥饿覆盖调度

通用 integer sampler 不再维护一组与 catalog plan 脱节的匿名常量，而是使用
`ScalarIntegerValuePattern` 的 26 个 typed value class：zero、one、negative/all-ones、signed
minimum/maximum 及相邻值、最低/最高单 bit、两种交替位、稀疏/稠密位、`2^n±1` 邻域、small signed
magnitudes、byte/halfword/word 边界邻域、窄值 sign/zero extension、长 carry/borrow propagation、
walking-one/walking-zero、非对称 byte-lane sentinel、seeded high-entropy，以及 RV64 low-word 加无关
high-word noise。signed/unsigned/immediate/memory-data sampler 会先按真实 encoded/architectural width
和合法范围过滤 pattern；空 pattern 不会被换成另一种值，普通 random lane 仍保留全范围高熵采样。
生成器和报告共用同一套 `scalar_integer_values_for_pattern`/`classify_scalar_integer_value` 权威定义，
避免审计端复制常量后与实际生成域漂移。

浮点 source 域同时覆盖 H/BF16/S/D/Q 的正负零、正负一、正负二、正负 0.5、正负 infinity、正负
最小/最大 subnormal、正负最小 normal、正负最大 finite、`+1/-1` 两侧各一个 ULP、qNaN/sNaN 的
payload/sign，以及 full-width random bits。向量 operand 域在 zero/ones/sign/alternating/lane index 的
基础上增加 walking-zero、small-signed lane cycle、byte-lane sentinel、carry propagation 和 rounding
tie 的 `-1/exact/+1` 三点邻域。

`GenerationCoverageConfig` 提供两种互不混淆的选择方式：

- `Random`：继续消费调用者的 seeded RNG，适合长时间 fuzz；
- `CoverageCycle`：使用稳定 domain salt 和显式 `cycle_index`，连续 cycle 在重复前遍历每个合法
  candidate，适合 catalog value sweep 和 CI。

coverage cycle 已接到整数 family、LR/SC、浮点 source/NaN/boxing/rounding/fflags、向量
SEW/LMUL/VL、mask/value/register-group、memory address，以及 branch/jump topology。对于包含多个
维度的 family，不再把 scenario × register relationship × immediate 压平后只抽一个大向量下标；
scenario、relationship 和 immediate 分别做 coverage-balanced 选择，再从匹配的合法 assignment 中
选择，因此 26 个通用 cycle 不会只落在某一个 AES/SM4 scenario 或某一类 alias 上。非法组合仍先被
typed metadata 过滤，过滤后空域直接返回结构化错误。

`riscv-catalog-audit --mode value-sweep` 会自动执行至少 26 个 cycle，并在每个 RV32/RV64 variant
中记录 coverage index、planned value/state domains，以及从 Spike commit stream 重建的目标执行前
integer/floating register raw value。向量 provider trace 尚不能暴露完整 vector register content 时，
报告保留确定性的 staging pattern，不伪造 observed value。`catalog_stress.json` 和
`catalog_value_coverage.md` 分别提供机器可读和人类可读统计。

2026-07-30 的 frozen `2182be2` value sweep 执行了 `2575 × 26 = 66950` 个 variant attempts。该结果是
修正 Zalasr D-form XLEN、AMOCAS.B/H companion dependency，以及恢复三个 RV32 Zclsd variants 之前的
历史观测值，不能冒充当前 `2574`-variant catalog 的执行结果：

- `reported_variant_attempt_total=66950`，`silently_omitted_variant_attempts=0`；
- 64558 个 attempt 完整 PASS；
- 1560 个 GNU assembler unsupported attempts，对应原有 60 个 RV32/RV64 capability-gap variants 的
  26 个 cycle；
- 832 个 Spike unsupported attempts，对应原有 32 条 RV32 indexed EEW=64 capability gap 的 26 个 cycle；
- generation/dependency/exception/marker/timeout/trace/normal-exit 失败均为 0；
- 65390 个 GNU 可汇编 attempt 全部到达 continuation marker 并完成成功 `tohost` 退出；
- 63076 个 attempt 重建出了目标执行前 operand raw values；
- target 前实际观测到 small-signed 2445、walking-one 2620、walking-zero 310、word-boundary 1467、
  sign-extended narrow 577、zero-extended narrow 1141、byte-lane sentinel 110、carry-propagation 75 和
  RV64 low-word/high-noise 501 次，同时保留 31478 个 seeded high-entropy observations。

因此 baseline 的 catalog 分母和最终状态没有被 value sweep 改变；新增数值覆盖没有通过删除目标、
替换 opcode、自动补扩展或把执行失败降级为 unsupported 来维持退出。

## 已经有明确模型和回归证据的部分

- 标量立即数已经按有符号、无符号、shift、压缩、向量立即数等类型限制编码位宽，并有零、
  正负一、边界、交替位等 edge-case 偏置。
- 8 条 M 扩展的 `div/divu/rem/remu/divw/divuw/remw/remuw` catalog 记录现在携带结构化的
  signed/unsigned/full-width/word metadata。14 种显式 operand relationship 覆盖零被除数、零除数、
  同寄存器相等非零源、被除数小于除数、除数 `1/-1`、非平凡 exact quotient、非零 remainder、异号
  signed operands、signed overflow、signed/unsigned extremes、交替位以及 RV64 word 高 32 位噪声。
  12 个 RV32/RV64 指令变体共 130 个合法“变体 × 场景”组合逐一构造并
  往返；不兼容场景空域或缺少所需不同寄存器会返回错误，不扩大寄存器范围或换成普通随机值。
- `add/sub/addw/subw` 现在携带 add/sub/full-width/word 结构化 metadata，并有 13 种显式数值关系：
  zero identity、同寄存器相等非零源、unsigned carry、unsigned borrow、无 carry/borrow、内部长链
  carry/borrow、异号极值产生全一、精确 cancellation-to-zero、正/负 signed overflow、交替位以及
  RV64 W 高 32 位噪声。`slt/sltu` 携带 signed/unsigned metadata，
  8 种比较关系覆盖相等、低值升/降序、sign-bit 与零的双向比较、`INT_MAX/INT_MIN` 双向比较和交替位。
  62 个 add/sub 与 32 个 comparison 合法实例逐一构造、检查精确源值与 alias 并往返；这些新增矩阵
  进入 fuzz 侧 Spike 回归前仍保留原有 RV32/RV64 定向执行锚点，原始指令与唯一 marker 的 trace
  multiset 数量完全匹配、无异常并
  正常退出。carry-only 配 sub、borrow-only 配 add、word-only 配非 W 指令或寄存器空域会返回错误。
- `mul/mulh/mulhsu/mulhu/mulw` 携带 low/signed-high/signed×unsigned-high/unsigned-high/word
  metadata。10 种配置场景覆盖零、乘一、同寄存器相等源、跨 low/high half 的 `2^(N-1) × 2`、
  `INT_MIN × -1`、`INT_MIN²`、`-1 × UINT_MAX`、`UINT_MAX²`、交替位和 RV64 MULW 高位噪声。
  54 个合法实例（RV32 24、RV64 30）逐一检查精确源值、高半数学结果、alias 与 round-trip，并用 Spike
  验证原始指令/唯一 marker trace multiset、无异常和正常退出；signedness/word 不兼容空域直接报错。
- 10 条寄存器形式 `sll/srl/sra/rol/ror/sllw/srlw/sraw/rolw/rorw` 与 4 条 Zbs register-index
  `bclr/bext/binv/bset` 现在携带精确 operation/word metadata。8 种配置场景覆盖 amount/index 为 0、1、
  有效最大值、operand width、width+1、全 1，同寄存器相等非零 source，以及 RV64 W data/amount
  高位噪声。width 与 width+1 必须原样送入目标，分别由硬件掩码为 0 和 1；生成器不预先 clamp。
  Zbs 会按 effective index 分别构造全 1、单独选中 bit、交替位和全 0 source，直接观察
  clear/extract/invert/set。166 个合法实例（RV32 63、RV64 103）逐一检查精确 source、raw/effective
  amount、alias 和 round-trip；相同矩阵用 Spike 逐项验证目标 x13 精确结果、原始 opcode/唯一
  marker、无异常和正常退出。word-only 场景配非 W 指令（包括 Zbs）、`x0`-only 非零请求、重复场景
  或寄存器域无解都直接报错，不换成普通随机输入或扩大范围。
- 全部 16 条带 typed `ShiftAmount` operand 的 catalog 记录现在也携带精确 operation metadata：
  `rori/roriw`、`c.slli/c.srli/c.srai`、`slli/slliw/srli/srliw/srai/sraiw`、`slli.uw` 和
  `bclri/bexti/binvi/bseti`。六种显式数值场景覆盖编码量 0、1、width/2、width-1、非边界
  width/3 交替位，以及 RV64 W/`slli.uw` source 高 32 位噪声；普通形式另有 source/destination
  distinct 与 alias 两种关系。压缩形式按编码合同拒绝 shamt=0，只允许 source=destination；
  `c.srli/c.srai` 还严格限制到 x8..x15。W 结果按规范 sign-extend，`slli.uw` 则先把 source 低
  32 位零扩展再左移，四条 Zbs 指令逐位构造 clear/extract/invert/set 输入。RV32 的 92 项与 RV64
  的 152 项、共 244 项矩阵逐一检查精确 shamt/source/register relationship、typed setter 和
  assembly round-trip；fuzz 侧再只用 Spike 对同一 244 项逐目标读取真实 destination commit write，
  验证精确结果、紧邻唯一 marker、无异常和正常退出。缺失一半配置域、重复项、保留/不兼容场景或
  寄存器域无解都返回错误，不改 shamt、寄存器范围、场景或 opcode。
- dependency-safe allowlist 中剩余的 22 条普通双 source 标量整数指令现在也有精确
  `IntegerBitManipOperation`：I 的 `and/or/xor`，Zba 的 `add.uw` 与六种 shNadd 形式，Zbb 的
  `andn/orn/xnor/max/maxu/min/minu`，Zbc 的 `clmul/clmulh/clmulr`，以及 Zicond 的
  `czero.eqz/czero.nez`。10 种显式值场景覆盖 zero/ones 边界、交替位、相等非零、signed/unsigned
  extremes、carry-less cross-half、条件源零/非零和 `.uw` 高 32 位噪声；7 种寄存器关系覆盖三寄存器
  全不同、destination 分别 alias 两个 source、两个 source alias、全 alias，以及 `xs1=x0`/`xs2=x0`。
  `.uw` 严格先零扩展 `xs1[31:0]`，signed/unsigned min/max 使用相同 raw bits 对照，CLMUL 三种结果从
  完整 2×XLEN carry-less product 的低半、高半和反向窗口计算。RV32 的 259 项、RV64 的 331 项，共
  590 项静态矩阵逐一检查精确 operand bits、物理寄存器关系、operation metadata 和 round-trip；fuzz
  侧只用 Spike 对相同 590 项逐目标验证真实 destination commit write、紧邻 marker、无异常和正常
  退出。两个配置域必须同时启用或同时 opt-out；不兼容场景、alias/value 冲突、缺 x0 或寄存器容量
  不足均直接报错，不替换关系、数值、寄存器范围、扩展或 opcode。
- 14 条 unary Zbb/Zbkb 指令现在携带精确 `IntegerUnaryBitManipOperation`：
  `clz/clzw/ctz/ctzw/cpop/cpopw/orc.b/rev8/sext.b/sext.h/zext.h/brev8/zip/unzip`。10 种显式
  source 场景覆盖 zero/all-ones、最低/最高单 bit、交替位、稀疏 byte、正负扩展边界、RV64 W 高
  32 位噪声以及 RV32 zip/unzip 的 half/interleave pattern；三种寄存器关系覆盖 source/destination
  distinct、destination alias source 与真实 `xs1=x0`。word count 只读取低 32 位，byte/halfword
  extension 的高位噪声不会被生成器预先清除，rev8/brev8 与 zip/unzip 的方向分别独立建模。
  RV32 的 127 项、RV64 的 140 项，共 267 项静态矩阵逐一检查精确 source、operation、物理寄存器
  关系、结果模型和 round-trip；fuzz 侧只用 Spike 对相同矩阵逐目标读取真实 destination commit
  write，验证原始 opcode、紧邻 marker、无异常和正常退出。两个配置域必须同时非空或同时 opt-out；
  不兼容值/关系、缺 x0、寄存器容量不足与重复项均直接报错，不替换值、关系、范围、扩展或 opcode。
- 21 条 scalar crypto building-block/SHA/SM3 指令现在携带精确 `IntegerCryptoOperation`：
  `pack/packh/packw`、`xperm4/xperm8`、四条 SHA-256、十条 RV32/RV64 SHA-512，以及
  `sm3p0/sm3p1`。14 种显式值场景覆盖 zero/all-ones、交替位、最低/最高单 bit、相等非零源、
  PACK halfword/byte 边界、XPERM identity/reverse/out-of-range、已知 hash pattern、RV64 word
  高位噪声和 RV32 SHA-512 跨 word；十种物理寄存器关系分别覆盖 unary 的 distinct/alias/x0 与
  binary 的 all-distinct、destination alias 任一 source、source alias、all-alias 和任一 source=x0。
  XPERM4 的 RV64 4-bit index 恰好完整覆盖 16 个 nibble，因此不存在可编码的 out-of-range index，
  该组合从合法域排除而不是伪造边界；RV32 XPERM4 和双 XLEN XPERM8 均覆盖越界归零。RV64 上
  SHA-256/SM3 与 PACKW 的 32-bit 结果按规范 sign-extend；RV32 SHA-512 high/low/result-pair 形式按
  两个 32-bit source 的精确 rotate/shift 跨 word 公式独立建模。RV32 的 400 项、RV64 的 301 项，
  共 701 项静态矩阵逐一检查精确 source、operation、物理寄存器关系、结果模型和 round-trip；fuzz
  侧只用 Spike 对同一矩阵读取真实 destination commit write，验证原始 opcode、唯一 marker、无异常
  和正常退出。即使 objdump 把 `pack rd, rs, x0` 显示为 `zext.h`，trace 也使用生成器保存的 typed
  source opcode，不把别名当成替换结果。单边/重复配置、不兼容场景、alias/value 冲突、缺 x0 或
  寄存器容量不足都直接报错，不替换值、关系、范围、扩展或 opcode。
- 82 条经过审计的普通标量整数指令现在携带结构化 `ScalarIntegerDependencyClass`。除原有
  add/sub、comparison、multiply、logical 外，白名单还覆盖 I shifts、Zba/Zbb/Zbc/Zbs 的双寄存器
  bitmanip、上述 unary Zbb/Zbkb、21 条 scalar crypto 和 Zicond conditional-zero；立即数形式仍不在
  白名单。fuzz testcase
  pipeline 可以显式生成 RAW、WAR、WAW 和 result-feedback 链；每条 edge 都记录前后 slot、物理
  寄存器和 operand name，并在提交前从 typed instruction 重新验证。候选必须无 pre/post 胶囊、
  无 memory operand 且只含 plain integer source/destination；依赖覆盖空域、双 hart 保护后容量不足、
  `x0`-only 范围或 operand 重写失败都会返回错误，不会改写控制流/CSR/访存/向量/特权胶囊，也不会
  回退成独立寄存器。RV32/RV64 的四种单-pattern workload 已用 Spike 检查目标 trace multiset、
  无异常、continuation marker 与正常退出；这不是其余 catalog 指令的动态执行证明。
- 568 条访存记录都带有 `fixed(bytes)/vector/cache_block/prefetch` footprint 分类，并全部带有
  typed concurrency class。251 条固定宽度标量/原子记录逐条标明 1/2/4/8/16-byte 宽度；不再从
  XLEN 或字符串后缀在运行时猜测。
- 440 个固定宽度标量/原子双 XLEN 变体、8 个 CBO 变体和 6 个 prefetch 变体都经过 catalog
  级 sequence 构造证明：base、signed offset、完整最后字节和自然对齐同时落在配置窗口内。
  `AlignedInterior/AlignedLowest/AlignedHighest/CacheLineEdge/PageEdge` 以及显式 intentional
  `MisalignedInterior/CacheLineSplit/PageSplit` 都是独立策略；空策略、空合法域以及 CBO 缺
  cache-block-size 平台合同会直接返回错误。
- 直接分支、JAL/JALR、压缩跳转、Zcmp return、Zcmt table jump、MRET/SRET/MNRET/DRET、
  WFI/WRS 已有局部 continuation 或受控特权态胶囊，不再依靠删除指令维持程序结束。
- 8 条条件分支另有 5 种显式 XLEN-wide operand scenario：小值、signed extremes、unsigned
  extremes、交替位和 seed 可复现高熵值。RV32/RV64 × 5 场景 × taken/not-taken × 8 opcode 的
  160 个组合逐一静态验证实际比较结果，并全部进入 Spike；每个 XLEN 的 40 个 not-taken sentinel、
  所有原始 branch、continuation marker、无异常和正常退出均已验证。场景空域或重复项直接报错。
- 条件分支 target shape 现在独立支持 forward outcome 和 taken `-4` backward redirect。backward
  capsule 保留原始 branch opcode，把 offset typed field 改为负值，命中 `PC-4` 的固定 32-bit
  trampoline，再前跳到共同 continuation。RV32/RV64 × 8 opcode 的 16 条静态 sequence 检查 offset、
  label/jump 引用和 round-trip；Spike-only 回归逐条证明下一条执行 PC 确为 branch PC-4、16 个原始
  target/marker 完整、零 sentinel、无异常并正常退出。它是一次 backward redirect，与 counted loop
  分开建模。target-shape 空域或重复项直接报错。
- 默认随机配置只启用上述两个无环 topology。`BackwardLoopCounted` 与
  `BackwardLoopOperandExit` 仍可用于显式 directed loop sweep，但不再进入普通长随机程序的默认场景域。
- 条件 branch 现在另有 `BackwardLoopCounted` topology 和显式 inclusive
  `conditional_branch_loop_iteration_count_range`。range 必须位于 `2..=256`，不截断；counter 必须是
  调用者范围内非零、且与原始 branch source 分离的寄存器。固定 32-bit `ADDI/BNEZ/J` helper block
  让所有标准/压缩原始 branch 都使用 typed `-12` offset 并精确执行 N 次，随后由 counter helper 退出；
  缺 counter、非法 range、空域或重复项直接报错。16 条双 XLEN 静态 sequence 逐一检查 N=4 的结构与
  round-trip。Spike-only 动态回归为每个 XLEN 的 8 个 opcode 配置 2/3/4/5 次并重复一轮，从原始
  commit log 证明两个 XLEN 共 56 次 target retirement、每次 `PC→PC-12→PC-8`、counter 逐次降到 0、
  末次经 `PC-4 J` 到 marker，且零 sentinel、无异常并正常退出。该场景尚不覆盖原始 branch 自身由
  taken 变为 not-taken 的 data-dependent exit；后者现在由下面的独立 topology 覆盖。
- `BackwardLoopOperandExit` 让前 N-1 次原始 branch taken，counter 归零时才修改原始 source relation，
  最后一次由同一个原始 opcode not-taken 结束循环。BEQ/C.BEQZ 使用非零偏移破坏 equal/zero，BNE、
  BLT/BLTU 将 `xs1` 变为 `xs2`，BGE/BGEU 构造 `xs1<xs2`，C.BNEZ 清零 source；一或两条固定 32-bit
  mutation helper 对应 typed `-12/-16` offset。生成器按 XLEN 验证最终关系确为 not-taken；counter
  必须与 source 分离，缺寄存器或非法 range 直接报错。`2 XLEN × 5 operand scenarios × 8 opcodes = 80`
  个静态 sequence 逐一验证初始/final outcome、helper 和 round-trip。Spike-only 回归覆盖 16 个 loop、
  56 次原始 retirement，从原始 commit log 证明前 N-1 次下一 PC 为 backward helper、最后一次下一 PC
  为顺序 exit `J`，随后到 marker、零 sentinel、无异常并正常退出。该证据尚不代表嵌套或多 branch
  组合退出条件。
- `jal/c.j/c.jal` 的 link destination 也有显式场景域：discard `x0`、return-address `x1`、配置范围
  中最低/最高/seed-random 的 alternate link。JAL 五种场景在两个 XLEN 下都覆盖，C.J 固定 discard，
  C.JAL 仅 RV32 固定 `x1`，共 13 个合法实例。静态回归检查精确 link 与 bounded capsule；Spike-only
  回归证明全部 13 条 target/marker、零 sentinel、无异常和正常退出，并从 commit write 精确验证
  JAL=`PC+4`、C.JAL=`PC+2`。空域、重复、opcode 不兼容或寄存器范围无解直接报错。
- 直接跳转 continuation topology 另有显式
  `SkipFallthroughSentinel/CallAndReturn/NestedCallAndReturn` 域。
  `CallAndReturn` 必须与非零 link 联合可实现：标准 JAL 跳到本地 callee，由 `JR link` 返回到
  `PC+4` 的 return-site `J`；RV32 C.JAL 固定 `x1`，返回到 `PC+2`。无 link 的 C.J、discard link、
  空域、重复项或配置范围无解都报错，不换 opcode/场景或扩大范围。RV32 5 个、RV64 4 个合法实例
  已逐一静态检查；Spike-only 回归证明 9 条执行链均按
  `JAL/C.JAL → callee JALR(JR) → return-site J → marker` 前进，link 精确、无异常并正常退出。
  `NestedCallAndReturn` 在 topology 采样前进一步联合要求配置范围内存在非零且不同于 link 的 scratch；
  outer callee 先保存 link，inner JAL 用同一个 destination 覆盖它，inner JR 后恢复，再由 outer JR
  返回。缺 scratch 直接报错，不先选无解场景再失败。相同的 RV32 5 项、RV64 4 项静态矩阵检查
  original opcode、same-link inner `JAL +12`、save/restore、两次 JR 和 round-trip；Spike-only 回归证明
  9 条链的 outer `PC+4/PC+2` link、scratch save、inner `PC+4` 覆盖、恢复、两级返回、marker、无异常
  与正常退出。该证据固定为两层寄存器保存，不代表任意深度、ABI stack frame 或 link spill/reload。
- `jalr/c.jr/c.jalr` 的 target/link 不再只是独立随机寄存器。catalog→schema→宏→runtime 链路显式
  携带 target operand、可写/fixed link destination 和 typed opcode form；四种场景分别覆盖 discard
  link、`x1` return-address link、alternate nonzero link 和 target/link alias。RV32/RV64 各 7 个合法
  “opcode × 场景”组合逐一静态检查寄存器关系与 continuation capsule。普通 topology 进一步覆盖
  local forward、一次性 backward trampoline 和 target-address bit-zero clearing；它们都只跳到 capsule
  内的合法 label，不访问 trap CSR。Spike 验证两个 XLEN 共 42 条原始 target、42 个 marker、零
  fallthrough sentinel、无异常与正常退出。Spike commit write 还逐条证明
  JALR=`PC+4`、C.JALR=`PC+2`；alias 场景同时证明跳转使用旧 target、随后同寄存器收到 link。
  空域、重复项、opcode 不兼容或配置寄存器范围无解均直接报错，不扩大范围或替换场景/opcode。
  `InstructionAccessFaultAndResume` 不再属于 normal topology 轴，而是
  `InstructionFetchFaultConfig.scenarios` 中的显式 intentional-fault 域。它要求
  caller-certified 偶数不可取指 target、M-mode/Zicsr trap-state 权限，以及从普通可比较整数域临时
  租用的 7 个未被目标占用的 helper；私有 4-byte-aligned handler 保存并恢复
  `mstatus/mtvec/mepc/mcause/mtval`，只把 access-fault
  EPC 改为显式 continuation，其他 cause 委托原 handler。缺合同、奇数/XLEN 溢出地址、普通可比较
  helper 不足、重复 fault scenario，或同时配置 normal/fault 域都报错，不回退 local，也不会使用
  record-only 域。相同 14 项静态矩阵验证 capsule；Spike-only
  回归从原始 log 证明两个 XLEN 共 14 个 access fault 的 EPC 等于显式 target，原始 opcode/link、
  marker、零 sentinel 和最终退出完整。instruction page fault 与 S/HS/VS translation 尚未覆盖。
- Zicsr 已区分只读和可写 CSR；可写访问在显式合同下保存、中断隔离、执行并立即恢复。
  缺访问合同、PMP reset 合同或普通可比较 helper register 不足时返回错误，不自动补全或扩大范围。
- 214 条含浮点寄存器的 catalog 指令、396 个浮点 operand 已有 checked-in per-operand format
  metadata：Binary16 85、BFloat16 3、Binary32 91、Binary64 92、Binary128 85、VectorSew 40。
  40 个 VectorSew operand 中 39 个是 scalar f-register source，另一个是 `vfmv.f.s` 的 destination；
  此外 `vfwmaccbf16.vf` 还有一个 fixed BFloat16 vector-scalar source。转换指令分别保存
  source/destination 格式，parser 无法分类任一浮点 operand 时直接失败。
- fixed-format 标量浮点 source 支持 13 类显式 raw-bit pattern：正负零、正负一、正负无穷、最小/最大
  subnormal、最小 normal、最大 finite、quiet/signaling NaN 和 RandomBits；NaN-boxing 另有
  `Valid`、`InvalidUpperZero`、`InvalidUpperAlternating`、`InvalidUpperRandom` 四种独立策略。
  quiet/signaling NaN 不再固定成正号最低 payload：quiet/signaling discriminator、
  `Minimum/Maximum/Alternating/Random` 四种低 payload 策略和 `Positive/Negative` sign 是三个独立轴。
  H/BF16/S/D/Q 共 80 个“格式 × NaN class × payload × sign”组合逐一验证 exponent、quiet bit、
  payload 边界和 sign；`Minimum` 的 qNaN 是 canonical encoding，sNaN 强制 payload bit 0，随机 sNaN
  也强制非零，不能退化成 infinity。directed NaN 缺 payload/sign 域或任一域有重复项都会返回错误。
  value/boxing/scratch memory 必须同时启用；完整 opt-out 还必须同时清空 NaN payload/sign 域。缺失、重复
  pattern、FS 关闭、scratch memory 小于 16 bytes/未对齐/超出 RV32/与普通 16-byte memory envelope 相交、
  或普通可比较整数域无法提供 target 之外的 helper register 都会返回错误，不会静默回退、扩大范围或使用
  record-only 域。
- `Valid` 的 H 使用 `SH + FLH`，BF16 先构造 32-bit NaN-box 后使用 `SW + FLW`，S/D/Q 分别使用
  `FLW/FLD/FLQ`。BF16 不再错误依赖 `FLH/Zfhmin`，而只使用其正式依赖 F 提供的 FLW。RV32 D 使用
  2 × `SW`，RV32 Q 使用 4 × `SW`，RV64 Q 使用 2 × `SD`，因此不假定 Zfa pair-move，也不把
  FP128 截断为 u64。fuzz harness 以独立 pseudo address purpose 重定位 source scratch，并为双 hart
  分配两个互不相交的 16-byte slice。RV32/RV64 的 H/S/D/Q/BF16 `PositiveOne` 代表路径已用 Spike
  验证 source helper、原始目标、classification、continuation marker、无异常和正常退出；Q trace
  register write 保留完整 128 bits。这 10 个“XLEN × 格式路径”场景不是 214 条指令或 396 个 operand
  的全量动态证明。
- 三种 invalid boxing 策略都保留目标格式的低位 raw value，并保证 FLEN 内的高位不全为 1：全零、
  零一交替，或随机但强制至少一个零。为避免窄 load 自动恢复合法 NaN-box，构造统一使用 full-FLEN
  transfer：FLEN=32 使用 `SW + FLW`；FLEN=64 在 RV32 使用 `2 × SW + FLD`、在 RV64 使用
  `SD + FLD`；FLEN=128 在 RV32 使用 `4 × SW + FLQ`、在 RV64 使用 `2 × SD + FLQ`。
  因此 H/BF16 可在 FLEN 32/64/128 下生成 invalid box，S 可在 FLEN 64/128 下生成，D 可在
  FLEN 128 下生成；Q 与最大 FLEN 同宽，没有 invalid NaN-box 编码。若指定 source 的格式宽度等于
  FLEN 且配置只允许 invalid 策略，合法域为空并直接返回错误，不会改用 `Valid`、改变格式或扩大 FLEN。
- fuzz 侧在 RV32/RV64、FLEN=128 下分别用 `InvalidUpperZero` 构造 H/S/D/BF16 的 `PositiveOne`
  raw value，逐条证明 source 经 `FLQ` 完整载入坏高位。四个消费者结果在每个 XLEN 上均为
  `FCLASS=512`，即 canonical quiet NaN；full-FLEN store/load、原始目标和 continuation marker
  trace multiset 完整、无异常且 Spike 正常退出。这 8 个“XLEN × 格式”场景不代表全部 value/boxing
  组合或 214 条浮点指令都已经动态执行。
- fuzz 侧还在 RV32/RV64、FLEN=128 下逐一执行 H/S/D/Q 的 quiet/signaling × 4 payload × 2 sign，
  即每个 XLEN 64 个、合计 128 个 NaN source 场景。生成前逐项重建 scratch raw bits 并验证配置轴，
  Spike 中每条窄 load、`FCLASS.*` 和唯一 continuation marker 的 trace multiset 完整；qNaN 均返回
  `FCLASS=512`，sNaN 均返回 `FCLASS=256`，无异常并正常退出。BF16 的五格式 sampler 静态矩阵已
  覆盖，但本组 128 个动态场景不包含 BF16，也不能外推成全部浮点指令的结果/`fflags` 证明。
- 39 个 VectorSew source 现在按选定的 active SEW 严格映射为 e16/H、e32/S、e64/D；其他 SEW
  直接返回错误，不猜测格式。e16 使用 `SH + FLH`，e32 使用 `SW + FLW`，e64 在 RV32 使用
  `2 × SW + FLD`、在 RV64 使用 `SD + FLD`。`vfwmaccbf16.vf` 的 fixed BF16 source 同样使用 boxed
  `SW + FLW`。FS 未启用、FLEN 小于格式宽度、source pattern/scratch 合同缺失或所有 floating SEW
  被 FLEN 排除时都返回错误；仅有 vector-state 合同不能替代 FS。`vfmv.f.s` 只有 destination，因此
  显式 source opt-out 不会被误判。checked-in 回归对 RV32/RV64 共 80 个 vector scalar f-source
  变体逐一证明恰有一条对应 scratch load；VMF comparison 也已从错误的 integer-SEW 分类改为
  floating-SEW 分类。fuzz 侧另用 Spike 动态验证 e16/e32/e64 和 BF16 代表路径、分类结果、后续
  marker 与正常退出；这些代表场景仍不能外推为 80 个变体的逐条动态覆盖。
- catalog 中带 `rounding mode` 操作数的 scalar 指令现在通过宏生成结构化 `rm` metadata。静态
  `rne/rtz/rdn/rup/rmm` 不读取 `frm`；`rm=dyn` 则必须由调用者显式提供非空的
  `FloatingPointExecutionConfig.dynamic_rounding_modes`，其中只允许不重复的 `0..=4`。
  动态序列会从普通可比较整数域临时租用寄存器保存 `frm`、写入选定的 concrete 模式、执行原始指令并
  立即恢复。缺少模式集合、FS 关闭、保留/重复编码或扣除 record-only 与目标 live operands 后数量不足都会
  返回错误，不把 `dyn` 改成静态 `rm`。RV32/RV64 各 5 个 `FADD.S dyn` 场景已在 Spike 中逐一验证：
  保存值和恢复后读回值等于执行前 `frm`，目标与唯一 marker 的 trace multiset 完整、无异常且正常退出。
  这 10 个场景是 scalar 动态舍入状态合同的证据，不是 79 个 rounding-mode 操作数实例的全量动态覆盖。
- V 规范要求所有标准向量浮点指令隐式使用 `frm`；即使指令的数学结果不受舍入模式影响、`vl=0` 或
  `vstart>=vl`，非法 `frm` 仍是 reserved。原先只能声明“ambient frm 合法”的布尔占位合同已经删除。
  现在每个 vector FP sequence 都从同一份显式 `dynamic_rounding_modes` 集合选择 concrete 模式，并在
  最后一条 vector helper 写 `vstart` 后依次执行 `CSRRS save frm`、`CSRRWI select frm`；目标之后先
  原子捕获/恢复 `fflags`，再立即 `CSRRW restore frm`。checked-in 回归逐一证明 105 条 catalog 记录的
  210 个 RV32/RV64 变体均
  具有且仅具有一套 save/select/restore 胶囊，非 vector-FP 变体不注入该胶囊。空模式集合、FS 关闭或
  scratch 合同冲突直接报错，不信任前一条指令遗留的 CSR 状态。fuzz 侧用结果本身不受舍入影响的
  `VFSGNJ.VV` 验证 RV32/RV64 × 5 个 concrete 模式：save 值和 restore 后读回值均等于执行前 `frm`，
  全部 helper、目标与 marker 无异常并正常退出。这 10 个代表场景不是 210 个变体的逐条动态证明。
- 原有 `append_fflags_readback` 只在整个 post 序列尾部读取累积状态：它不清除前一条指令的 sticky
  flags、不恢复调用者状态，并且没有 scalar f-register operand 的 vector-FP 可能完全不触发。该布尔
  路径已经删除，替换为 `FloatingPointExecutionConfig.fflags_initial_values` 的显式 5-bit 域。
  每条 scalar/vector FP sequence 都在所有 helper 之后保存 ambient `fflags`、写入选定初值；目标后的
  第一条 `CSRRW` 同时把结果写入作用域租用寄存器并恢复 ambient flags。static scalar 使用两个
  临时租用；`rm=dyn` scalar 和 vector FP 与 `frm` 同时存活，因此严格要求三个互不冲突的
  普通可比较寄存器。空域、`>31`、重复值、FS 关闭或扣除 record-only 与目标 live operands 后数量不足
  都会返回错误。210 个 vector-FP 双 XLEN 变体已逐一证明 fflags 胶囊的顺序与唯一性。
- fuzz 侧在 RV32/RV64 分别执行 no-flag、NV、DZ、OF+NX、UF+NX 和 NX 六种场景，并为每个场景设置
  非零或全一 sticky 初值。原子 capture 精确得到 `initial | raised`；新产生的 flag 分别为 `0`、`16`、
  `8`、`5`、`3`、`1`，save 和最终 readback 都等于目标前 ambient 值。全部 helper、目标、capture、
  continuation marker 无异常且 Spike 正常退出。这 12 个动态场景证明了状态线性化和六类代表性
  标志结果，不代表全部浮点指令/数值/舍入模式的精确 `fflags` 矩阵。
- `TestCaseConfig.seed` 现在驱动同一条 `StdRng` 流完成内存窗口选择、目标指令、双 hart 耦合以及
  整数/浮点/向量/内存初始化；同一 seed 会重放完整的 typed hart program，不再只有目标指令可复现、
  初始化前缀却从 thread RNG 重新取值。单元回归覆盖双 hart FP/向量/整数/内存初始化，端到端回归覆盖
  完整 testcase；相邻不同 seed 还必须产生不同程序。RV32/RV64 的 seeded I+Zicsr program 还会
  各生成 32 条目标序列，用 Spike 验证尾部唯一 marker 和正常退出。
- `vtypei` 使用拒绝 reserved VSEW/VLMUL/high bits 的结构化类型；向量执行合同显式声明
  VLEN、ELEN、整数 SEW、浮点 SEW、LMUL、VL 范围和 tail/mask policy。
- 向量上下文会在调用者给出的集合内筛选，而不是固定到单一 canonical 组合；空合法域返回错误，
  不修改 SEW/LMUL/VL，也不补扩展。
- 向量寄存器分配已经按逐操作数 EEW/EMUL 处理普通、widening、narrowing、mask、reduction、
  indexed/fixed-EEW memory、segment、whole-register 和 crypto scalar-element group；检查
  `[1/8,8]`、对齐、尾界与 `NFIELDS × EMUL <= 8`，并永久避让作为 mask source 的 `v0`。
- `VectorExecutionConfig.register_group_relationships` 现在显式区分 disjoint、同 shape source alias、
  同 EEW source partial overlap、all-operands alias、同 EEW destination/source alias、narrow destination 的低端 overlap、
  wide destination 对 EMUL≥1 source 的高端 overlap。source 以不同 EEW 读取同一物理寄存器、非法
  destination partial overlap，以及 slide-up/gather/compress/indexed-segment-load/mask/crypto 的专用
  reserved encoding 都返回错误，不会退回 disjoint。完整规则和例外见
  `docs/vector-register-relationships.md`。
- 过去普通 vector operand 只分配寄存器组，不初始化逐目标数值，因而实际输入来自前序程序状态。
  现在 `VectorExecutionConfig.operand_value_patterns` 显式提供 12 种 raw-element 域：zero、one、
  all-ones、signed min/max、两种交替位、正/反 lane index、walking-one、rounding-tie 和 random。
  生成器按每个 operand 的实际 EEW 与全部物理 group register 构造字节，借助调用者提供的私有
  `operand_scratch_memory_address_range` 和 `vl1re8.v` 在目标前初始化；destination 也初始化，以便
  accumulator、mask/tail-undisturbed 和部分写结果可观察。indexed `vs2` 继续由专用 offset pattern
  初始化，mask operand 继续使用 `mask_patterns`，不会被普通 raw-value 策略覆盖。
- 空 value 域、重复策略、缺 scratch memory、scratch memory 小于一个 VLEN register、VLEN 超出架构上限
  65536、scratch memory 与普通 memory envelope 重叠、或普通可比较整数域无法提供两个 target 之外的
  helper register 都直接返回错误。`VectorOperandSourceAddress { hart_stride_bytes }` 把 VLEN slice 大小带给
  harness，不从扩展名字猜测，也不让双 hart 共用 staging 数据。
- 591 条带 `vm` 的 catalog 记录会明确选择 masked/unmasked。masked 以及 14 条固定读取 `v0`
  的 carry/merge 指令必须从显式 `mask_patterns` 初始化 `v0`；空 pattern 集返回错误。
- checked-in 回归逐一生成 1354 个 RV32/RV64 向量变体（674 条向量寄存器/状态记录加 3 条
  vset 指令的双 XLEN 展开），其中 1182 个 `vm` 变体逐一证明 `v0.t`、mask 初始化和 `v0`
  operand 避让，不是随机抽样；同一矩阵还逐一证明 2334 个非 indexed-offset encoded vector
  operands 各有唯一 whole-register staging load，且所有更宽 group 的后续物理寄存器也逐一装载。
- 1348 个非 VSET 向量变体都会在全部 helper 之后显式写 `vstart`。22 条读取 VXRM 的 catalog
  指令（44 个双 XLEN 变体）显式选择 `vxrm=0..3`；18 条可能设置 VXSAT 的指令（36 个变体）
  显式初始化 sticky bit，并可立即读回到普通可比较整数域临时租用的 helper register。
- 向量访存基址按当前 VL、EEW、segment field 和 whole-register footprint 收窄。128 条 indexed
  catalog 记录（256 个双 XLEN 变体）显式选择单元素零 offset、正向 element-span offset 或反向
  element-span offset；64 条 strided 记录（128 个双 XLEN 变体）显式选择单元素零 stride、正
  element-span stride 或负 element-span stride。空策略集、index EEW 无法表示完整 offset 域、
  base/stride register 无法避让、或 signed displacement footprint 放不进地址窗口都直接返回错误。
- indexed helper 先按 `index EMUL = data LMUL × index EEW / SEW` 切换到精确 index VTYPE，生成
  `vid.v`/reverse/scaled offsets，再恢复主指令 VTYPE；地址规划同时覆盖最低 signed displacement、
  最高 displacement 和最后一个 segment field。edge 模式仍会在不越出配置窗口的前提下覆盖
  cache-line/page/large-page 的起点、终点和跨界访问。

## 已确认但尚未全部修复的缺口

### 向量状态和向量寄存器组

本轮已经修复向量初始化和逐指令上下文中的确定性错误：

- RV64 初始化曾写入 `VLMUL=0b100`，这是 reserved 编码，会设置 `vill`。
- 初始化曾使用 `vsetvli x0,x0,...`，该形式保留原 `vl`；reset 后通常为零，导致随后全部
  `vmv.v.x` 都成为 no-op。
- masked 指令曾始终写 `v0=-1`，因此 masked 路径实际上等同 unmasked；现在可显式选择
  all-active、all-inactive、sparse alternating 和 dense alternating。
- 固定读取 `v0`、但没有 `vm` 字段的 carry/borrow/merge 指令曾完全不初始化 mask。
- 普通指令曾固定到 e8 fractional LMUL，掩盖 widening/narrowing、fixed EEW、index EEW 和
  segment EMUL 的非法组合；现在逐候选计算并拒绝非法组。
- 向量 footprint 地址曾可能被通用 scalar base 初始化覆盖；现在向量序列独占并最后确定
  footprint-safe base。
- 序列收尾曾按目标寄存器全局删除后续 `li/la/mv`，即使中间真实指令已经读取过该寄存器；这会把
  reverse-index 的第二次 scaling load 错删。现在保留有序 helper 写入，不再把跨真实读操作的
  重复目标寄存器写入当成冗余初始化。
- `vstart/vxrm/vxsat` 曾依赖 reset 或前一条指令遗留值；现在分别使用显式 restart、fixed-point
  rounding 和 sticky-saturation 合同。缺列表、reserved VXRM、VL=1 却只允许 nonzero vstart、
  或 reduction/crypto/prefix-scan 指令只配置 nonzero vstart 都会直接返回错误。

现在初始化在显式 vector-state 合同下设置 `mstatus.VS=Dirty`，使用合法 `e8,m1`，并通过
`rd != x0, rs1 = x0` 请求 VLMAX。Spike RV32/RV64 回归证明初始化、`vmv.v.x`、`vadd.vv`、
`vmv.x.s`、后续 marker 和正常退出路径能够执行且不产生异常。这个回归只证明该基础链，
不能把 1354 个变体的静态 sequence 构造证明外推成 1354 个变体都已经在 Spike 动态执行。

新增 Spike 回归在 RV32/RV64 × 12 种 operand pattern 的 24 个场景中使用 e32,m1、VL=4，逐字节
比较 staging 后由 `vse32.v` 观察到的三个 operand register；全部 staging store、whole-register load、
观察 store、原始 `vadd.vv` 和 continuation marker 无异常并正常退出。高 LMUL、wide/narrow、mask、
indexed/strided/segment、floating 和 crypto 的既有结构化向量矩阵也按小批次分别到达正常退出，避免
把扩大的 helper 序列截断在单个 Spike trace ceiling。24 个数值场景证明 raw storage 与执行胶囊，
不是 1354 个 target 的逐条动态数值结果矩阵。

向量侧剩余缺口：

- 单指令 encoded operands 已覆盖 disjoint、source alias/partial overlap、all-operands alias 和 destination 的合法同组、
  低端、高端和 destination=`v0` 关系；checked-in 1354 variants 的精确可实现分母分别为
  1354、270、142、444、458、140、142、1062，并由 catalog 回归逐项固定。`DestinationIsV0` 已区分
  unmasked data、masked mask result、reduction scalar result 与更具体的 opcode reserved cases。
  非 memory、单 destination target 的跨指令 vector RAW/WAR/WAW/result-feedback 已由 fuzz testcase
  engine 使用 typed vtype/group metadata 实现；vector memory、跨 hart dependency 与多 destination
  仍未完成。普通 encoded source groups 仍避让 `v0`，不会用非法 encoding 冒充覆盖。
- crypto EGS/EGW 已有安全的固定 VL、零 vstart 和最小 group-bit 约束，但还没有覆盖所有
  SHA-256/SHA-512 双宽组合；VXSAT 目前读回 sticky result，尚未为每条饱和指令构造必饱和与
  必不饱和的跨 operand 关系。12 种独立 raw-value pattern 不等价于这些逐 opcode 关系。
- 627 条指令当前由上游记录为 `Zvl32b`。`Zvl32b` 只是最小 VLEN property，不足以证明这些
  整数、浮点、64-bit element 或 memory/vector-crypto 指令都存在；必须继续区分 instruction
  ownership、最低 capability extension 与 software profile。

### 地址和内存行为

- 标量地址 edge 模式已覆盖 cache-line/page/large-page 附近，但尚未把安全跨界、地址回绕、
  fault region、MMIO、同址/邻址 alias 分成独立可配置策略。
- 标量安全路径已经统一扣除完整 footprint，并覆盖正负 offset、固定 `sp`、可改写的 `x0` base、
  FP128/AMOCAS.Q 的 16-byte 访问、cache-block 平台尺寸，以及窗口内 misaligned/cache-line split/
  page split。尚未加入的是地址回绕、映射外 intentional fault、MMIO 和 memory-type/PMA 场景；
  这些必须带各自异常或平台合同，不能混进当前无异常安全策略。
- 向量 unit/segment/whole-register/indexed/strided 已计算完整安全 footprint；indexed 已覆盖
  正向和反向非零 offset，strided 已覆盖正负 stride。重复地址（除显式 VL=1 零模式）、稀疏/随机
  offset、非 element-span stride 和 fault-only-first 仍需要各自的显式窗口与 resume 合同。
- 多 hart 当前有共享地址比例，但还缺 cache-line false sharing、reservation 干扰和精确冲突拓扑。

### CSR、特权态和 Debug

- 当前 CSR 值生成只覆盖部分已知 WARL mask；仍需逐 CSR 区分 WARL/WLRL/WPRI、可选 CSR
  presence、stateen gate、counter delegation 和 mode-dependent 可见性。
- Debug CSR 的普通 Debug Mode 执行仍未建立；DRET 的外部 Debug controller 合同不能替代它。
- 有副作用或不可完全恢复的 CSR 需要单独策略，不能泛化为普通 save/write/restore。

### 浮点

- H/BF16/S/D/Q fixed-format 与 VectorSew e16/e32/e64 标量 f-register source 的合法 NaN-box 已建模；
  H/BF16/S/D 的故意 invalid upper bits、full-FLEN transfer 和消费者 canonical quiet NaN substitution
  也已有结构化策略与代表性 Spike 证据。Q 因格式宽度等于最大 FLEN，不存在 invalid NaN-box 编码。
- 显式 `rm=dyn` scalar 与隐式读取 `frm` 的全部 vector FP 已有逐指令 concrete-mode 保存恢复合同；
  scalar/vector FP 的 `fflags` 也已有逐目标 save/init/atomic-capture+restore 合同。尚未完成的是全 catalog
  逐运算、逐数值、逐舍入模式的精确结果/`fflags` 矩阵，而不是 CSR 线性化本身。
- 13 类 source raw-bit pattern、quiet/signaling NaN 的 4 种 payload 和正负 sign 已可配置；尚未完成的是
  各组合在全 catalog 中的覆盖比例和逐指令精确结果；NV/DZ/OF+NX/UF+NX/NX 已有代表性关系，但尚未
  扩展到每条可产生对应 flag 的指令与所有舍入模式。
- 尚未建立全部 214 条含浮点寄存器指令、396 个 operand 的逐条 RV32/RV64 动态矩阵；代表性 H、
  BF16、S、D、Q 路径不能外推为全量覆盖。
- fuzz 顶层现已提供 None/F/FD/FDQ 四个精确宽度选择；FD 会排除 Q，FDQ 显式要求
  `F + D + Q` 并把运行时 FLEN 设为 128。具体指令的附加扩展要求与实现级 mnemonic 能力会在
  target 采样前限制候选域，请求数量不会再因采样后的 filter 而减少。当前 Spike 的 RV32/RV64
  FDQ 回归只证明所采样 Q batch 的 continuation、无异常和正常退出，不能外推为全 Q 精确结果矩阵。

### 跨操作数与多指令关系

- 通用 `DeriveRandom` 仍主要逐字段独立生成，不能表达所有 `rd != rs*`、允许/禁止 alias、
  register pair、group overlap 等跨操作数约束。
- 普通标量整数白名单已有显式 RAW/WAR/WAW/result-feedback 和 2..N 长依赖链；非 memory、单
  destination 向量 target 也已有完整 physical-group dependency 与 staging-clobber 验证。尚未扩展到
  浮点、vector memory、跨 hart vector、CSR dependency、允许/禁止 alias 的全 catalog 精确分类。
- RV32/RV64 展开后的 24 个 LR/SC variants 已有 typed operation/width metadata。LR target 会在紧邻
  post helper 中执行同宽 SC，利用“每次 SC 都清除本 hart reservation”的规范规则，避免状态泄漏到下一
  逻辑序列。SC target 必须显式选择 `ConstrainedLoopEventuallySucceeds` 或
  `ForcedFailureByInterveningSc`：前者用不超过 3 条指令的 constrained retry loop，并要求 eventuality
  region 与无 external reservation-set writer 合同；后者在 target 前执行 LR+SC，利用 intervening-SC
  必败规则。缺策略或缺平台合同直接报错。上层已实现同地址和已知 64B/128B reservation-set shape 内
  不同地址的 store/AMO/SC writer 六种协议；尚未完成的是连续竞争、干扰停止后的 progress、WRS、
  普通 store/AMO/CMO 和设备写对 implementation/platform-specific reservation 行为的完整矩阵。
- 除法/余数、加减 carry/borrow/overflow、signed/unsigned 比较边界、multiply high-half、上述 10 条
  register shift/rotate、4 条 Zbs register-index、全部 16 条 typed `ShiftAmount` 立即数指令，以及
  22 条 dependency-safe logical/Zba/Zbb/Zbc/Zicond、14 条 unary Zbb/Zbkb 和 21 条
  PACK/XPERM/SHA/SM3 scalar crypto 指令已有可复现 relationship profile。这些定向模型用于校验
  family strategy 和高风险边界；全 catalog 执行不以继续逐 opcode 复制 AES/SM4 公式为前置条件。
  saturating/rounding、AMO/CSR/privileged 与 vector 的更深数值和状态 oracle 应由自动报告或差分
  不一致驱动增加；当前 result-feedback 解决的是寄存器数据流，不等价于这些语义边界场景。

## 需要增加的显式策略

后续配置必须由调用者显式选择，不能看到某个扩展后静默补齐依赖或执行合同：

- vector execution contract：VLEN、ELEN、合法 SEW/LMUL 集合、VL 范围、mask/tail policy、
  vstart 策略、VXRM 值、VXSAT 初值/读回、indexed offset pattern、strided signed pattern、
  operand raw-value 与 per-hart scratch、register-group relationship allocator 和 crypto EGS/EGW。
- memory scenario：普通安全窗口、cache-line/page 边界、故意 fault、wraparound、alias、共享/竞争。
- register relationship：独立、全 alias、部分 alias、RAW/WAR/WAW、特殊寄存器边界。
- arithmetic scenario：零、单位元、最大/最小、进位链、除数零、商溢出、饱和和舍入边界。
- exception policy：合法执行与故意异常必须分开标记；故意异常仍必须验证 trap handler 回到精确的
  下一条逻辑指令，不能把任意异常当作“覆盖成功”。

## 全局完成条件

只有同时满足以下证据，才能宣称本次总体目标完成：

1. 当前 1377 条 checked-in 指令都进入自动审计报告，且被分类到一种明确的执行上下文策略，或者以结构化
   失败状态保留在分母中。
2. 每个跨操作数约束和扩展依赖都有正例、缺依赖负例和冲突负例；生成器不做自动补全。
3. 每类控制流指令的原始指令都出现在 trace 中，并能到达唯一后续 marker 和最终退出。
4. 正常结束/退出的真实执行回归只使用 Spike，分别覆盖 RV32/RV64；其他 provider 不作为开发阶段
   终止性证明的前置条件。
5. 故意异常场景与合法无异常场景分开验证，且 trap resume PC 与逻辑序列一致。
6. 两个 workspace 的全部静态、单元和生成测试通过；真实运行回归证明的是对应分类，不以少量 smoke
   test 外推全部指令。
