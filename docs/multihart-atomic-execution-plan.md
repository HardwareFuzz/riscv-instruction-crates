# 多 hart、原子与内存顺序自动验证计划

## 2026-08-08：执行合同完整性校验

`MultihartSequencePlan::validate_execution_contracts()` 现在会拒绝以下会破坏重放身份的
结构：

- shared/protected/dependency per-hart 表长度与 `hart_count` 不一致；
- dependency plan 出现在错误的 hart 索引；
- 同一个 hart/epoch/phase 出现重复 schedule point；
- 任意 generator-owned loop 没有显式声明为 bounded。

这些检查发生在 provider 渲染 assembly 之前，避免执行仓库通过截断表、覆盖 schedule
或忽略某个 hart 来制造“可以退出”的假阳性。

## 2026-08-07：参数化多 hart matrix strategy

在已经覆盖普通读写、AMO/CAS、LR/SC、Zawrs、缓存块、FENCE.I、CMO、向量访存和活动地址转换
capsule 的基础上，继续补充两类容易被随机序列稀释、但对微架构压力很高的 typed target domain：

1. `FenceDomainMatrix`（四 hart）由 `build_multihart_litmus_variants` 展开为 15 个非零
   predecessor mask × 15 个非零 successor mask 的完整 225 格。每个变体的四个 hart 都保留同一个
   原始 `fence pred, succ`，观察值只记录，不成为等待或退出条件。这样可以覆盖读/写域过滤、I/O
   域位、store-buffer drain 和 fence decode，而不会把稀有 mask 隐藏在随机抽样中。
2. `AmoOrderingMatrix`（四 hart）由同一 API 展开为 9 类 AMO、B/H/W（RV32）或 B/H/W/D（RV64）
   宽度以及 relaxed/aq/rl/aqrl 的完整矩阵。B/H 变体精确声明 `Zabha`，D 变体只进入 RV64；四个
   hart 保留同一个 typed opcode/ordering，再做 record-only readback，禁止 harness 将缺失变体替换
   为 `aqrl` 或其它 AMO。

这两个 family 都由 `MultihartLitmusFamily::ALL` 纳入 typed 分母（当前 42 个 family），每个 target
在返回前经过 canonical decoder，exact extension set 分别为 `I+Zicsr` 与 `I+Zaamo+Zicsr`。它们
不增加任何结果正确性假设，也不引入无界 barrier、retry 或 peer wait；缺少 assembler/Spike 能力时
仍保留 target 并分类为 capability gap。

本轮同时把 `RfiFrRsw` 加入 typed domain：三个 hart 分别保留内部 store→load、load→peer-store
以及 LR/SC reservation handoff 三种关系形状。它的 exact extension set 为 `I + Zalrsc + Zicsr`，
只记录关系形状、target retirement、marker 和 Spike 退出，不把某次交错当作 RVWMO 正确性证明。

另外新增了 RV64-only 的 `AtomicWidthOrdering` stateful family：两个 hart 保留 W/D 组合，并由
variants API 覆盖 9 类 AMO 与两侧独立的 4×4 aq/rl 配对，共 144 个 typed 变体。它使用 exact
`I + Zaamo + Zicsr`，RV32 请求会结构化拒绝，不会把 D-width target 降级成 W-width；old value、
最终内存值和不同 hart 的交错都只作为 record，不成为退出条件。

当前 schema 版本为 `rvwmo-litmus-schema-v12`。每个 plan 都保存稳定 `variant_key`，执行器按
variant 逐条装配、分类并运行 Spike。当前 79922bb4 生成数据与此前 e909b6c9 指令语义一致；最近一次
完整 litmus sweep 为 782 条 scenario，
778 条 PASS、2 条 Zalasr assembler gap、2 条 Ztso Spike gap；property sweep 为 154 条 scenario，
149 条 PASS、5 条 Spike capability gap，所有 scenario 的 marker 都到达且没有 timeout 或 marker
丢失。完整命令和原始 JSON 见 fuzz-test 的
`docs/multihart-matrix-baseline-e0ee19e-seed1.md`。

本轮又增加了两个显式 opt-in 的生成维度：

- `MultihartInteractionGraph::DisjointPairs` 将偶数 hart 划分为
  `(0,1)、(2,3)...` 的独立 pair，作为共享热点之外的无跨 pair 交互控制组。它要求偶数 hart 数，
  plan 校验每个 hart 恰好出现在一条边中；默认 `ALL` 图域不改变，必须通过
  `MultihartInteractionGraph::EXTENDED` 或配置显式选择。
- `MultihartScheduleShape::{BoundedShuffle,EpochStagger,FanOutFanIn,RelayWave}` 为每个
  hart/epoch/phase 生成可重放的有限延迟。所有延迟仍由原有 per-hart budget 限制，新增 shape
  不会改变旧配置的默认 shape 域；完整 opt-in 域由
  `MultihartSchedulePerturbationConfig::extended_shapes()` 提供。

这些策略只改变拓扑和有限调度，不替换 typed opcode、不引入运行时随机控制流，也不把任意共享值
变成退出条件。`DisjointPairs` 的断开图是有意的 control topology，不能被通用 connected-graph
校验误判为生成错误。

下一阶段按收益/风险排序的候选 strategy：

* `Rfi/Fr/Rsw` 三种关系形状：把内部 reads-from、from-read 和 reservation-synchronizes-with 的
  目标流显式化，仍只记录 Spike 的执行和退出，不建立错误的单次交错 oracle；
* `FenceMaskPairwise` 和 `AmoWidthAndOrdering` 的基础完整矩阵已经落地；下一步是在不改变现有
  分母的前提下增加 register alias、地址 topology、value pattern 和 schedule 的 pairwise/3-way
  轴，遇到 RV32 不合法宽度直接返回结构化 domain-empty 错误；
* `Zalasr` release/acquire relay、`Zawrs` 短等待/外部 store、LR/SC mixed-width 和 reservation
  alias 组合成有限 phase graph，所有等待都有独立 countdown，绝不用另一个 hart 的完成作为永久
  退出前提；
* interrupt/WFI、remote MSIP、FENCE.I/Ziccid、自修改代码、CMO/NTL、vector-memory 和 active
  translation 继续保持独立 platform-contract domain，不把缺少 CLINT、可执行共享文本、页表或
  coherent PMA 的平台伪造成普通 PASS；
* 最后建立覆盖 ledger：按 family、opcode、XLEN、hart 数、地址 topology、access width、aq/rl、
  fence mask、schedule graph 和 fault policy 统计 pairwise/3-way 组合。每个 domain 的分母必须
  来自 typed plan，任何缺失组合报告为 `MISSING_DOMAIN`，不能由 fallback 或删除 target 掩盖。

以上候选中，前两类属于纯 I/Zaamo 且可在 Spike 上快速批量执行；其余涉及异步事件或地址转换的
strategy 必须等显式平台合同和最小复现 artifact 完整后再接入全量 sweep。

## 2026-08-05：生成职责与当前实现

多 hart 的**指令选择和序列关系**现在由 `riscv-instruction` 负责，而不是由某个 Spike/DUT
插件临时拼汇编。公共入口位于 `riscv-instruction/src/multihart.rs`：

当前可复现 pin 为 `riscv-instruction-crates/main@3cd5de040fd3de5080477b13f0333217cd297f48`，Unified DB
冻结为 `main@79922bb4fdf987be018cd3279a0bef1052ca67ad`（1377 条指令、170 个扩展、587 条访存记录、396 条 CSR）。
文中后续明确标注为 `2182be2` 的数字是历史设计基线；当前可执行分母和 Spike 证据以
`riscv_fuzz_test/docs/catalog-audit-latest-e909b6c9.md` 与
`riscv_fuzz_test/docs/multihart-sweep-latest-e909b6c9.md` 为准。

- `generate_multihart_sequences_with_rng_filtered()` 从同一个精确扩展集合为 `2..=64` 个 hart 生成完整
  typed stream；
- `build_multihart_instruction_program_with_rng()` 可接收已经通过实现能力筛选的 N 个 stream，
  再产生实际地址关系、分块调度和机器可读 `MultihartSequencePlan`；
- `build_bounded_multihart_initialization_boundary()` 产生初始化后的双 hart rendezvous；所有轮询
  都有本地 countdown，预算耗尽后沿有限路径继续，不再生成用于等待超时的自跳死循环。
- `append_bounded_coupled_target_rendezvous_with_rng()` 会按
  `coupled_target_rendezvous_ratio` 为已经建立真实地址关系的 target pair 增加双向 launch
  rendezvous。每个 hart 先发布独立 ready word，再以本地 countdown 轮询对端；对端缺席或延迟时预算
  耗尽后直接进入原 target，不把正常退出建立在另一个 hart 必须响应的前提上。
- 可选 `MultihartHotspotConfig` 从至少三个不同 hart 各选择一个不同的原始 typed target，并记录完整
  N-hart contention group。`SameAddress` 把它们重定位到同一有效地址；`SameCacheLine` 给每个成员分配
  同一配置 cache block 中互不重叠的不同 byte footprint，用于真正的 N 路 false sharing。它覆盖多普通
  写者、多 AMO/CAS 写者、普通/原子混合写者和单发布者多读取者。新增的
  `MixedWidthPlainWriters` 要求至少两种不同的 fixed access width，并强制所有成员从同一地址开始，形成
  真实的 N-hart overlapping byte-lane hotspot；它不能静默退化成统一宽度或 same-line non-overlap。
  `MixedWidthAtomicAndPlainWriters` 把相同约束扩展到至少一个原始 AMO/CAS 与至少一个原始 plain store，
  用同一地址上的不同 access width 增加 mixed-size atomic/plain byte-lane 压力；结果值不被误当作一个
  未建模的 mixed-size linearization oracle。
  当前 N-way topology 还显式支持 `PartialOverlap` 和 `DifferentCacheLine`：前者要求每个新成员使用
  不同起始地址但与 anchor 的固定 footprint 实际重叠，后者要求成员落在不同的已声明 cache block；
  两者都不能在无法满足时退化成 `SameAddress`。`AmoOperationMix` 严格只选择普通 AMO RMW 且至少
  两种 typed opcode，`CasOutcomePressure` 严格只选择至少两种 typed CAS opcode，`ReleaseSequenceRelay`
  则要求 publisher、至少两个 AMO/CAS RMW 和 reader。比较结果仍是 record-only，所有 epoch 和等待继续
  使用有限生命周期协议。
  只有显式配置 `AnyMemory` 才允许 catch-all。
- `append_bounded_hotspot_rendezvous_with_rng()` 给选中的 hotspot 增加真正的 N 路 launch rendezvous。
  每个 hart 发布独立 ready word，再以本地 countdown 扫描所有其他参与者；任一 hart 缺席时仍会在预算
  耗尽后执行原 target，不会形成 N 路互等死锁。`target_epoch_count_range` 还可让每个参与 hart 在 rendezvous
  后以本地有限 counter 重复执行同一个原始 typed target，增加 cache-line bouncing、store-buffer 与 AMO
  contention 压力；上限固定为 1024，每个循环都可静态看到退出分支。
- 可选 `CrossHartNonTemporalHintConfig` 保留原始 typed `ntl.*`/`c.ntl.*` target 和同一 hart 的原始
  typed plain load/store target。生成器把访存 setup 移到 hint 之前，并把两个未受保护 slot 排成相邻
  main instruction，因此实际 executable stream 中 NTL 后面紧跟它所修饰的访存；另一 hart 的原始
  plain store/load 被重定位到同一有效地址。两侧 launch rendezvous 有本地 countdown，plan 同时保存
  三个 opcode/slot、地址、helper registers 和 poll budget；不会把 hint 自身误报成 memory access。
- 可选 `CrossHartInstructionFetchConfig` 从两个不同 hart 各保留一个原始 typed `fence.i` target。writer
  先改写一个自然对齐的 32-bit inline code slot，执行自己的原 target，再发布 ready；executor 用本地
  countdown 有限轮询 ready，执行自己的原 target，然后调用该 code slot。slot 的旧内容是安全 32-bit
  NOP，patch 后是 `addi x16, x0, 77`，两条路径都通过保存的私有 return register 回到同一个精确
  continuation。helper registers 明确排除 x16，避免 patch 覆盖返回地址；任一 hart 缺席或延迟时也没有
  无界 peer wait。该 family 只有在配置显式声明 `writable_executable_shared_text=true` 时才能生成，不会
  猜测平台代码区权限，也不会把 Ziccid/Ziccif 自动加入 exact extension set。
- 可选 `CrossHartTableJumpConfig` 从一个 hart 保留原始 typed `cm.jt`/`cm.jalt`，从另一 hart 保留原始
  typed XLEN-wide integer plain store。生成器建立 64-byte aligned inline JVT，初始 entry 和 peer 改写后的
  entry 分别指向两个安全 trampoline；两者都跳回原 table-jump capsule 已有的精确 continuation，因此
  executor 看见旧值或新值都不会离开有限控制流。writer 以原 store 的原 base/data/offset operand 写 selected
  entry，随后发布 ready；executor 只做带 countdown 的有限轮询，再执行本地 `fence.i`、安装 JVT 并执行原
  table jump。plan 保存 table index、`cm.jalt` link register、entry width、两个 typed target/slot、原 operand、
  所有 label、poll budget 和 helper registers。该 family 同时要求 `jvt_writable=true`、
  `writable_shared_text=true` 以及 exact Zicsr/Zifencei capability；缺少任一项都结构化失败，不补扩展、不换
  store width、不改 encoded operand，也不把一次实际跳到旧/新 entry 的结果当 cache/RVWMO oracle。
- 可选 `CrossHartShadowStackConfig` 将 Zicfiss 的 hart-local state 与共享内存场景明确分开。每个 pair 的
  两个原始 typed target 来自不同 hart，并获得不同的 aligned slot/top label；plan 保存两边 opcode/slot、
  implicit access width、companion、private labels、poll budget、rendezvous/state helpers 和 privilege policy。
  所有 target 会在保存 `mstatus/mtvec/medeleg/mepc/mcause/mtval/menvcfg/ssp/satp` 后，构造私有
  Sv32/Sv39 页表：一个 root leaf identity-map 程序区，另一个 root path 将私有物理页 alias 成
  `R=0/W=1/X=0/A=1/D=1` shadow-stack PTE；随后显式打开 `menvcfg.SSE`、以 MRET 进入 S-mode，执行原
  target，再通过私有 direct-mode M trap 返回并恢复全部状态。
  SSPUSH 后的 helper SSPOPCHK、SSPOPCHK 前的 helper SSPUSH 只用于闭合一个有限 one-entry stack capsule，
  原 target 身份不变；target 或 helper fault 也回到同一 M-mode continuation。SSAMOSWAP.W/D 同样在 active
  S-mode shadow-stack mapping 中运行，保留原 aq/rl、register operands 与 width，只把 base setup 指向各 hart
  不同的自然对齐私有对象。两边进入 target 前仍有
  countdown rendezvous，peer 缺席不阻塞。该 family 要求 exact Zicfiss/Zicsr/Zimop/Zaamo，active SSP state
  还要求 exact S-mode，以及显式 M-CSR、SSE、Sv32/Sv39 paging、single identity region、virtual alias、
  writable-private-stack 平台合同；bare translation 下的 shadow-stack access 会 fault，不能当成 active PASS。
  `ssp` 同时进入 typed writable CSR 表，但被标为 `ShadowStack` execution risk，通用 CSR 随机写仍禁止；只有
  这个会保存、恢复并控制 privilege 的专用 capsule 可以写它。
- 可选 `CrossHartCmoConfig` 从一个 hart 保留原始 typed `cbo.clean`/`cbo.flush`/`cbo.inval`/
  `cbo.zero` target，从另一个 hart 保留原始 typed 32-bit load，并把二者安排到调用者明确声明的同一个
  cache block。两侧在 target 前使用有界双向 rendezvous；任一 hart 缺席时仍会在本地 countdown 耗尽后
  执行原 target。plan 保存 cache-block 起始地址、observer 地址、两个原始 opcode/slot、poll budget 和
  helper registers。生成器只验证 target 被执行、continuation 可达和程序可退出，不把 peer load 的某个
  具体数值当作 CMO 正确性 oracle。
- 可选 `CrossHartVectorMemoryConfig` 保留一个 hart 的原始 typed vector-memory target 和另一个 hart 的
  原始 typed byte load/store。vector target 继续使用生成器已经证明安全的完整地址窗口，peer byte target
  被重定位到 vector base；紧邻 target 的 typed setup 显式选择 `VL=1`、`vstart=0`，indexed form 还把原
  `vs2` 第一个 index 初始化为 0，所以 base 确实是一个 active element 地址，而不是把动态 footprint 当成
  fixed-width scalar 来猜。plan 保存原/执行 VL、VTYPE、linear/strided/indexed class、两个 opcode/slot、
  anchor 地址、helper registers 和 poll budget。masked target 不会被偷偷改成 unmasked；当前 adapter 找不到
  足够的原始 unmasked target/byte peer 时结构化失败。
- 可选 `CrossHartStackFrameConfig` 用 typed `StackFrameSequenceSetup` 计算 CM.PUSH/CM.POP 的真实隐式
  register-frame byte 区间。原 stack target 保持生成器给出的 16-byte aligned SP 和完整安全 frame，另一
  hart 的原始 byte load/store 只重定位到实际被保存/恢复的一个 byte；两侧仍使用有界 rendezvous。plan
  保存初始 SP、stack adjustment、register count、XLEN word bytes、anchor、slot/opcode 和 helper/poll。
  CM.POPRET/POPZ 不进入这个 domain，因为让 peer 改写它们即将加载的 link address 会把退出性绑定到竞态；
  CM.JT/JALT 与 shadow-stack 已分别由上面的独立 stateful adapter 处理；后续真实分页 shadow-stack guard、
  PTE `R=0/W=1/X=0`、mismatch/fault matrix 仍是单独 platform-property 轴，不能由 bare private object 冒充。
- `build_multihart_litmus_plan()` 现在由 instruction-crates 直接提供版本化的 `MP`、`SB`、`LB`、`IRIW`、
  `WRC`、`RWC`、`Dekker` 和四 hart `ReleaseSequenceChain` target domain。每个 opcode 在返回前经过 typed decoder，plan 保存 hart 数、canonical
  opcode 和 expected-outcome classes；fuzz harness 不再自己复制 litmus mnemonic，也不能在 capability gap
  时替换 target。
- `build_multihart_property_plan()` 同样提供 vector-memory、translation-fence、shadow-stack、Zcmp
  stack-frame、Zcmt table-jump 五个 stateful family 的 exact extension set、platform contract、exception
  policy 和 typed target。RV32/RV64 可用域由 family 明确给出，缺少合法依赖或不满足 XLEN 时返回结构化错误，
  不会自动补扩展或把 family 降级成普通 load/store。

`MultihartSequencePlan` 明确记录每个 pair 的两个最终 slot、关系类型、地址 topology、受保护 slot
和需要共享重定位的 `BaseAddress` sequence。这里特别纠正了旧模型中的概念错误：两个 hart 都使用
`x8` 并不构成多核交互，因为每个 hart 有自己的 GPR 文件；这种情况现在只叫
`CorrelatedHartLocalRegisters`。真正的共享状态关系分成：

- `SameAddress`：同一有效字节地址，用于普通访存竞争、AMO/CAS contention、atomic/plain overlap；
- `PartialOverlap`：起始地址不同，但两个 fixed-width footprint 至少共享一个 byte，用于 mixed-width
  和 byte-lane 压力；
- `SameCacheLine`：不重叠地址但位于配置声明的同一 cache block，用于 false-sharing 压力；
- `DifferentCacheLine`：位于不同的配置 cache block，作为 disjoint control case。

cache block 大小不由 ISA 固定为 64 bytes。只有调用者提供
`memory_access_config.cache_block_size_bytes`，生成器才允许选择 `SameCacheLine` 或
`DifferentCacheLine`；缺少平台合同会结构化失败。地址重定位继续满足 harness alignment 与原子访问
自然对齐的较大值，不能为了制造共享地址而把 8-byte AMO 放到只满足 4-byte 对齐的位置。

pair planner 使用 frozen catalog 的 typed concurrency metadata，显式覆盖
`PlainLoadLoad`、`PlainStoreStore`、`PlainLoadStore`、`AtomicAtomic`（AMO/CAS）、
`AtomicWithPlainLoad`、`AtomicWithPlainStore`、Zalasr `AcquireRelease` 和
`PrefetchWithStore`。`AnyMemory` 只有在配置明确包含它时才是 catch-all；请求 `AtomicAtomic` 但
现有 stream 没有可行原子 pair 时直接失败，不用普通 load/store 顶替。计划会保存实际 scenario 以及
两侧 typed memory class，方便 replay 和覆盖率统计。

hotspot 与 pairwise coupling 使用同一套 typed class 和严格地址重定位，但两者分开计数。hotspot 的每个
member 必须来自不同 hart、使用不同原始 slot；生成器先保留 hotspot slots，再从剩余 slots 中建立普通
pair 和寄存器依赖，因此不会把同一 target 当成多个成员来伪造 N-hart 压力。配置的多 epoch 只增加每个
真实成员的有限动态执行次数，不改变 group 分母。机器可读 plan 保存 group index、
scenario、topology、anchor effective address、每个成员自己的 effective address、每个 hart 的最终 slot、
原始 typed opcode、memory class、fixed access width，以及可选 N-way rendezvous 的 poll budget、target
epoch count 和 helper registers。旧的持久化 plan 没有 width 字段时读为 0，不把它猜成某个宽度；新的
mixed-width scenario 只会生成非零且至少两种不同的 width。

`prefer_writer_pressure=true` 时，pair planner 会在用户已经允许的 scenario 中优先尝试
`PlainStoreStore`、`AtomicWithPlainStore` 和 `AtomicAtomic`，提高 store buffer、coherence invalidation
和 false-sharing writer path 的命中率。它只改变域内采样顺序，不会启用未配置 scenario。

可选 `CrossHartFenceConfig` 从一个 hart 保留原始 typed `fence`/`fence.tso` target，在其前后放置
data/flag store；另一个 hart 保留原始 typed word load，并在它之前执行带本地 countdown 的 flag poll。
plan 记录两个原始 opcode、两个 slot、data/flag 地址、helper registers 和 poll budget。observer 即使
永远看不到 flag 也会在预算耗尽后执行原 load，不会卡住程序。

可选 `CrossHartTranslationFenceConfig` 以一个 family 覆盖 `sfence.vma`、两个 `hfence.*`、
`sinval.vma`、两个 `hinval.*`、`sfence.w.inval` 和 `sfence.inval.ir` 八种 typed target。每个 target
与另一 hart 的 typed XLEN-wide store 配对；store 写入 page-aligned、PTE-shaped metadata，双方 request/
ack poll 都有本地 countdown。operand-bearing target 自动覆盖 global、address-only、ASID/VMID-only 和
address+identifier 四种 scope，x0/nonzero register 编码与具体 helper/value 全部写入 plan。
SINVAL/HINVAL target 会被 `sfence.w.inval ... sfence.inval.ir` 正确包围；当其中任一 ordering instruction
本身是原 target 时，另外两条只作为 companion 出现在其 pre/post capsule，不替换 target。
当前唯一允许的 execution context 明确名为 `MachineModeInactivePteMetadata`：metadata 不安装进
SATP/VSATP/HGATP，所以这层只证明八种 target 在 peer PTE-shaped write 压力下可执行、可 continuation、可
退出，绝不冒充 active translation、remote TLB shootdown 或旧/新 mapping 结果 oracle。配置 target/scope/
scenario denominator 必须整除 pair count，任何项都不能被随机遗漏；exact S/H/Svinval capability 缺失时
结构化失败，不降级成 `sfence.vma`。

可选 `CrossHartActiveSatpConfig` 是独立的 active Sv32/Sv39 层，不能与上面的 inactive metadata 结果
混写。它均匀覆盖 `sfence.vma`、`sinval.vma`、`sfence.w.inval`、`sfence.inval.ir` 四种原始 typed
target；两个 operand-bearing target 进一步覆盖 global、VA-only、ASID-only、VA+ASID scope。invalidator
保存 `mstatus/mtvec/medeleg/mepc/mcause/mtval/satp`，构造 root identity leaf 与另一条 alias leaf path，
以配置域中的 ASID 安装 active Sv32/Sv39 SATP，先在 S-mode 通过 alias 读取 old physical page，再回到 M-mode
发布 request。typed scenario 现在包括 `ValidToValidRemap`、`ValidToInvalid`、`InvalidToValid`，以及
`ReadableExecutableToExecuteOnly`/`ExecuteOnlyToReadableExecutable` 两个 valid-leaf permission
transition：peer 用
带本地 countdown 的原始 RV32 `sw`/RV64 `sd` 写入新的 leaf PTE、执行 `fence rw,rw` 并发布 acknowledge；
invalidator 也只有限轮询，随后执行原 invalidation target，再次进入 S-mode 读取 alias，最后恢复全部 CSR
state。valid→invalid 的第二次 load、invalid→valid 的第一次 load 明确期望 load page fault 并由私有 trap
回到同一有限 continuation；其他 load 明确期望退役。Svinval companion 仍按规范 bracket 原 target；私有
M-mode trap 对 4-byte target/helper fault 做精确 `mepc+4`，因此不支持的 target 也不会形成重复陷阱死循环。
plan 保存两个 slot/opcode、Sv32/Sv39/ASID、全部 page-table/page/handshake label、old/new data、初始/替换
PTE flags、两端 physical-page label、是否只改变 permission、两次 load 的 typed retire/page-fault policy、
record-only 观测寄存器、scope registers、两侧 poll budget/helper、Svinval bracket 与 restore policy。old/new
load 复用同一个 record-only GPR，trace 分别记录两次写入；它不会进入普通跨实现相等比较。配置必须显式
声明 M-CSR、S-mode、writable-shared-page-table、identity-mapped-program contracts，并使用 RV32 4 MiB
或 RV64 1 GiB root-index alias；缺少 exact Zicsr/S/Svinval 或地址合同会结构化失败，不自动补能力或改变
布局。默认 `remote_shootdown_ipi=None` 时，invalidation 指令仍由发生观测的本 hart 在有限 peer-ack poll
后执行，所以 record 明确保存 `local_invalidation_only=true`、`remote_shootdown=false`。只有调用者另外
提供下面的显式 IPI 平台合同，才切换到 remote-shootdown capsule；VS/G-stage target 也不会仅凭 target 名称
被自动升级成远端 shootdown。

同一个 typed active-translation family 现在还提供必须显式选择的
`CrossHartActiveSatpTarget::VS_STAGE_ALL`，覆盖原始 `hfence.vvma` 与 `hinval.vvma`，不会改变兼容用的
四项 `ALL` host-SATP denominator。VS-stage capsule 保存并恢复 host SATP 以及
`hstatus/vsatp/hgatp/vsstatus/sepc/mtval2/mtinst`，让 host SATP 与 HGATP 临时处于 Bare，并明确清零
guest MXR 后安装 active Sv32/Sv39
VSATP，经 HS-mode `sret` 真正进入 VS-mode执行两次 alias load；peer PTE store、valid↔invalid policy、
scope、Svinval bracket 和有限 continuation 与 host-stage adapter 共用。plan 另外保存
`translation_stage=VsStage`、`virtualized_execution=true`、`hgatp_bare_during_observation=true`，所以不会
把 VS-stage observation 误写成 G-stage/two-stage 结果。exact H 缺失时整个请求结构化失败，不替换成
`sfence.vma`。为了完整恢复 VS trap state，CSR typed model 也补入 Unified DB 已标为 writable 的
`mtinst`；全 catalog 数字 read probe denominator 保持不变。

显式 `G_STAGE_ALL = [HfenceGvma, HinvalGvma]` 进一步建立 active Sv32x4/Sv39x4 HGATP。该 adapter 使用
16 KiB 对齐的 x4 root table，VSATP 保持 Bare，经相同 HS→VS entry 让 guest load 真正通过 G-stage；
HFENCE/HINVAL.GVMA 的地址 operand按规范保存为 `GPA >> 2`，配置域中的 VMID 与四种 zero/nonzero scope 进入 plan。
valid↔invalid 的 fault policy 是独立的 `LoadGuestPageFaultAndResume`，不与普通 load page fault 混淆。
record 还保存 `root_page_table_bytes=16384`、`guest_physical_address_operand_shift=2`、Sv32x4/Sv39x4、VMID、
`vsatp_bare_during_observation=true`；RV32 synthetic GPA 的额外两位固定为零，但 x4 root alignment 和布局不
降级成 Sv32。

two-stage translation 由两个不会混入单级 denominator 的显式 target domain 组成：
`TWO_STAGE_VS_ALL` 更新 VS-stage leaf 并执行原始 HFENCE/HINVAL.VVMA，`TWO_STAGE_G_ALL` 更新 G-stage
leaf 并执行原始 HFENCE/HINVAL.GVMA。两者都同时安装 active Sv32/Sv39 VSATP 与 active Sv32x4/Sv39x4
HGATP。每条 record 保存 primary target stage、`two_stage_translation=true`、两级 mode、两份 root label/
size、实际 ASID/VMID 以及两级均非 Bare 的状态。two-stage VS target 让 G-stage identity superpage覆盖
guest code、VS page-table walk 和 leaf 输出 GPA；two-stage G target另外让 VS-stage identity superpage把
alias VA 映射到同一 GPA。G-stage executable/data PTE 始终设置 PTE.U，G target address仍严格使用
`GPA >> 2`。peer 只更新被 target invalidation 的 primary leaf，另一 stage保持稳定；因此普通 page fault
与 guest-page fault 的 typed policy仍按故障发生阶段分开。所有 wait 保持本地 countdown，target、trap
continuation、CSR restore、record-only observation 和 local-only/no-remote-shootdown 边界不变。

permission transition不靠 invalid PTE，也不同时改 physical target：readable+executable leaf使用
`0xcb`（G-stage加 PTE.U 后为 `0xdb`），execute-only leaf使用 `0xc9`（G-stage为 `0xd9`），global轴再独立
增加 PTE.G。两次 PTE都指向同一个 old physical page，因此 fault/retire变化只来自 leaf R permission；
host path通过精确 MSTATUS值保证 MXR=0，虚拟化 path另外保存、清零并恢复 VSSTATUS，避免 ambient MXR把
execute-only data load变成可读。permission downgrade期望第二次 load fault，upgrade期望第一次 fault；
identifier-specific global mapping仍允许 stale old permission，所以对应第二次 load使用 retire-or-fault
typed policy。这个 allowed outcome只影响结果分类，不删除原 target、peer store、marker或最终退出。

ASID 与 VMID 现在分别由 `asid_values`、`vmid_values` 提供非空、无重复的显式 domain；旧持久化配置仍经
serde得到 `[1]`，不会因升级自动改变测试分母。只有实际使用对应 translation stage 的 target才参与该
domain denominator：host/VS使用 ASID，G-stage使用 VMID，two-stage同时使用两者。RV32严格接受 9-bit
ASID与 7-bit VMID，RV64严格接受 16-bit ASID与 14-bit VMID；超范围值在修改 program前结构化失败，不做
clamp、modulo或替换。生成器将实际 identifier写进 SATP/VSATP/HGATP和原始 typed invalidation target的
operand helper，并在 record中保存 width、实际 ASID/VMID及 target identifier。identifier-specific scope
仍使用 nonzero GPR；当显式 identifier值为 0 时，这与使用 `x0` operand不同，record用
`target_identifier_zero_value_uses_nonzero_register=true` 保留该边界。typed回归在 RV32/RV64覆盖
zero、one、maximum三类边界，并验证每个相关 value均匀出现、无关 stage不伪造 identifier，以及越界失败
保持 program transactionally unchanged。

`IdentifierReuseRootReassociation` 是独立且不能与上述 in-place leaf transition 混合的 active-translation
scenario。它为被测 stage 分配彼此不同且正确对齐的 root A/root B；RV64 还分别分配两份 middle table，两条
root path各自使用独立 leaf table，但都解析同一个 alias VA。root A先以显式 ASID/VMID K 激活并完成第一次
load；peer随后保留唯一原始 typed `sw`/`sd`，只向 root B 的 leaf写入指向 new physical page 的 PTE并发布
acknowledge。观察 hart在有限 ack poll后将 SATP/VSATP/HGATP 的目标 stage切到 root B，仍写入同一个 K，随后
执行唯一原始 identifier-scoped SFENCE/HFENCE/SINVAL/HINVAL target，最后通过同一 alias完成第二次 load、
trap resume、CSR restore和 marker/exit continuation。root switch与原 target之间不会偷插一次 full
invalidation；SINVAL/HINVAL仅保留规范要求的 `sfence.w.inval`/`sfence.inval.ir` bracket。two-stage场景只
替换被 target命中的 primary root，另一 stage继续使用稳定 root。配置严格要求 scenario单独出现、全部 target
带 operands、`scopes=[Identifier]`、`pte_globalities=[NonGlobal]`、`remote_shootdown_ipi=None`；这保证 root/
non-leaf change使用 `x0` address operand，identifier值即使为 0 也由非零 GPR承载，并且不会把 hart-local
identifier recycle误写成 IPI remote shootdown。record显式保存 root B/middle/leaf labels、recycled
identifier、root大小、同 alias、不同 root及 root switch先于原 target等机器可检查事实。
由于 peer acknowledge wait刻意有有限上限，root B的第二次 load policy明确记录为“正常退役或对应 stage的
load page fault/load guest-page fault后恢复”；预算耗尽不能被错误标成缺失 target，也不能让程序无限等待。

`CrossHartActiveSatpConfig::remote_shootdown_ipi` 为同一个 active-translation family 增加真正的
machine-software-interrupt 通知路径。生成器不猜 CLINT/ACLINT：调用者必须明确给出 MSIP MMIO base、每 hart
stride、assert value=1、MMIO 可写，以及进入 capsule 前 `mie.MSIE=0`。writer 仍先用带 countdown 的 request
poll，保留唯一原始 typed `sw`/`sd` PTE store，执行 `fence rw,rw`，且只有实际看见 request 才写目标 hart 的
MSIP。invalidator 先清 stale MSIP，安装 4-byte-aligned M-mode handler，打开 MSIE/MIE，再发布 request并做
有限 delivery poll。handler 只清 MSIP、写一个私有 delivery flag，然后立即 `mret`；原始 invalidation
target 会在 outer interrupt 已经返回后的普通 M-mode continuation 中执行，因此 target 自己若发生
illegal-instruction trap，不会覆盖外层 interrupt 的 `mepc/mstatus` 返回状态。delivery path与 budget
耗尽路径汇合到同一个 `target_execute` label，不复制 target；timeout 只触发 bounded direct fallback。
target 后发布 completion acknowledge、再次关闭 MSIE/MIE并清 MSIP；writer 对 completion也只做有限
countdown poll，随后双方各自继续，不把退出绑定在另一个 hart 必须应答。invalidator继续第二次 active load、
trap resume、CSR restore 和后续 marker。record 保存实际 per-hart MMIO 地址、assert value、handler/ack/
writer-completion-wait label、delivery/completion 两个 poll budget、`remote_shootdown=true`、
`local_invalidation_only=false` 与 `remote_ipi_bounded_direct_fallback=true`。RV32 的
最终 MMIO 地址若超出 32-bit address width会在修改 program 前结构化失败；无效 stride/value/writability/
initial-state 合同同样不做 clamp 或替换。typed 回归已覆盖 RV32/RV64 的四种 scope、唯一 target、handler、
finite countdown、conditional writer IPI 和事务性失败。

active leaf 的 PTE.G 现在也是独立的 typed 轴：`pte_globalities` 必须是非空、无重复且能整除 pair count 的
显式 domain，旧配置经 serde只得到 `[NonGlobal]`，不会因为升级自动混入 global mapping。
`CrossHartActivePteGlobality::{NonGlobal,Global}` 分别给 leaf flags增加 `0` 或 `0x20`；host/VS leaf 因而是
`0xc7/0xe7`，G-stage leaf是 `0xd7/0xf7`，invalid PTE保持 0。record分别保存初始/替换 leaf是否 global、
invalidation scope是否带 identifier operand（operand GPR非零但其值可以为零），以及第二次 load是否允许沿用
stale global translation。
按照 SFENCE/HFENCE/SINVAL 的 scope合同，identifier-specific target不处理 global mapping；因此
global valid→invalid 与 `Identifier/AddressAndIdentifier` 配对时，第二次 load的 typed policy是“旧 mapping
正常退役或发生相应 load/guest-page fault并恢复”，而不是强行要求 fault。所有其他 fault transition继续使用
严格 policy。该 allowed-outcome只扩大观测结果，不会删除 target、改变 scope或跳过 marker；typed 回归已在
RV32/RV64 host、VS、G和 two-stage path覆盖 G bit、两种 globality计数及 identifier-exclusion metadata。

可选 `CrossHartZawrsConfig` 现在一次覆盖四个 WRS.STO 执行域，而不是只靠“先 LR、peer 延迟后写”这一种
时间碰运气的形状：`ShortTimeoutExternalStore` 保留原有压力；`NoReservationShortTimeout` 明确不建立
reservation；`ReservationAlreadyInvalidated` 用一次 SC.W 明确消费 reservation；
`ExternalStoreAfterReady` 在 victim 建立 LR.W 后发布 ready，writer 用本地 countdown 轮询后执行原始
typed store，再发布 acknowledge，victim 也只做有限 acknowledge poll。plan 会保存 reservation 状态、
ready/ack 地址、两侧四个 helper register、writer width、delay/poll budget 和 continuation policy。
WRS.STO 允许 spurious return，所以即使 ready 场景中 target 返回，也只证明程序继续运行，不能反推一定是
peer store 唤醒。只有实际建立 reservation 的三个场景要求 exact Zalrsc；无 reservation 场景只要求 exact
Zawrs。`wrs.nto` 继续使用 supervisor-TW trap capsule，因为缺席 writer 时不能为它构造普遍的有限等待
保证。

LR/SC family 也新增了四个按 family 驱动的轴：RV64 的 `LR.W/SC.W + SD/AMO.D` 与
`LR.D/SC.D + SW/AMO.W` overlapping mixed-width pressure；peer 只干扰一次后停止、victim 做有限 retry；
以及 peer 完全不写 reservation set、只完成有限 handshake 的 control case。机器可读 record 分开保存
victim/writer width、干扰次数、writer 是否在 retry 前停止、victim retry budget、request/ack/done labels、
两侧 helper registers 和 `CrossHartScPolicy`。所有 SC status 都是 record-only 执行证据；本阶段不把一次
Spike scheduling 下的成功/失败值升级成 RVWMO oracle。RV32 请求 mixed-width 场景会在修改 program 前
结构化拒绝，不会静默退化成同宽访问。

仅仅把两个相关 target 放在各自 stream 的相似 slot，并不能保证它们在真实执行时间上接近：trap、cache
miss、不同长度的 capsule 都会让 hart 逐渐漂移。因此计划会从真实 memory-coupled pair 中随机抽取一部分，
在不改 target opcode、operand、地址 topology 和原有 setup 的前提下，把有界 rendezvous 插到原 setup
之前。helper register 必须来自普通可比较 GPR 域且与该 target 的完整 typed register footprint 不相交；
找不到四个 helper 时返回结构化错误，不借用 record-only CSR 结果寄存器，也不覆盖 target 输入。

rendezvous 使用 `fence rw,rw` 保证本 hart 的 ready publication 位于后续 peer observation 之前。按照
RISC-V FENCE 规则，这只是对本 hart memory R/W 的排序，并不是“两个 target 必然同周期执行”的保证；
它提高交互概率，但报告不会把它当成同步时序 oracle。生成计划记录 pair index、两个最终 slot、poll
budget 和两侧四个 helper register，便于 replay 时完整复现。

`interaction_slot_ratio` 现在按所有 hart 中可执行 fixed-width 访存 slot 的总量计算，再沿配置的连通
interaction graph 分配 pair，不再把大量纯 ALU 指令计入一个无法完成的“共享地址目标”。
`shared_address_ratio` 表示共享 byte footprint 的比例，即 `SameAddress + PartialOverlap`；
`independent_block_len_range` 和 `interaction_block_len_range` 都会真正影响生成：前者决定同地址与
非同地址 pair 数，后两者让 interaction/independent sequence 以随机长度 block 交替排列。旧代码只把
两个 block-range 字段抄进 metrics，但完全没有用于生成。

配置严格校验：比例必须在 `[0,1]`；block/poll 范围必须非空且为正；请求共享 byte pair 却没有
`SameAddress/PartialOverlap` topology、请求非共享 pair 却没有非共享 topology、typed scenario 域
为空或重复、FENCE/Zawrs/CMO/vector-memory/stack-frame protocol 数为零或场景域为空/重复、hotspot 少于三个 hart、hotspot 参与 hart 域
超过实际程序、hotspot epoch 域超出 `1..=1024`、或窄地址窗口无法实现选定 topology
时都会返回结构化生成错误。生成器不会换 topology、扩大地址范围、删除 target 或自动加扩展。

### 规范依据和终止性边界

本设计按 RISC-V v20260120/当前 Unified DB 的以下规则划界：

- A/Zaamo 的 `aq` 只约束后续同 address-domain 访问，`rl` 只约束先前访问；跨 memory/I/O domain
  仍需 `FENCE`。因此生成报告记录 ordering 与 address domain，不能把一次 `aqrl` target 当成全系统
  barrier。
- Zalrsc 允许 SC 偶发失败；只有满足不超过 16 条、LR/SC 之间无额外 load/store/FENCE/SYSTEM 等条件，
  且目标区域具有 LR/SC eventuality property 的 constrained loop 才有规定的 forward-progress
  保证。即使如此，多个 hart 不断向同一 reservation set 写入时也不保证任何一个 hart 退出。因此
  exit-only fuzz capsule 使用**有限重试**，不能把“直到 SC 成功”为唯一退出条件。
- 任意 SC（成功或失败）都会清除本 hart reservation；另一个 hart 对 reservation set 的 store 会使
  SC 必须失败。但不同地址是否属于 reservation set 是平台属性。只有显式选择 ExactAccess、
  naturally-aligned 64B 或 128B strategy 后，生成器才可构造相应 profile-shaped scenario。
- `wrs.sto` 有实现定义的短 timeout；`wrs.nto` 可以因 store、interrupt 或实现选择而返回，但本身没有
  普遍有限等待保证。两者都允许 spurious return，也都不能放入 constrained LR/SC loop。因此
  当前跨 hart external-writer family 只使用 WRS.STO；WRS.NTO 使用 supervisor-TW trap capsule，不能
  仅依赖另一个 hart 的 writer 来承诺退出。
- FENCE、acquire/release 和 RVWMO 规定的是允许的全局观察关系，不承诺 Spike 必须在有限次随机运行
  中表现出每一种弱序结果。本项目的开发期 Spike 判据仍只是 target/marker/最终退出；不能据此宣称
  Spike 的内存模型结果等同于规范 oracle。
- Zicbom 的 clean/flush/inval 是否可执行以及地址范围权限属于执行环境合同，Zicboz 还受相应 state-enable
  和环境配置约束。CMO 作用于包含有效地址的 cache block，但 cache block 大小不是 ISA 固定的 64 bytes。
  因此跨 hart CMO family 必须取得显式 `cache_block_size_bytes`，也不会从一次 peer load 的结果反推 cache
  一致性或 Spike 是否实现了规范要求。
- vector memory 的实际访问集合取决于 VL、VTYPE、vstart、mask、segment field、stride/index 和 VLEN。
  因此专用 adapter 只在自己能构造一个明确 active anchor 时建立跨 hart 关系；它不把整个可能地址包络
  都假称为实际访问，也不改原 target 的 vm 位来绕过 masked execution。
- SFENCE.VMA 只排序并失效当前 hart 的 translation state；修改页表后，真正的远端 shootdown 还需要
  writer data fence、通知远端 hart、远端本地 invalidation 和 completion acknowledgement。现在的显式
  IPI capsule覆盖这一条有限控制流链，但只把 handler/target/marker/退出当作开发期执行证据，不把一次
  Spike 调度下的 translation value宣称为规范正确性 oracle。Svinval 将写
  ordering、一个或多个 invalidation、后续隐式读 ordering 拆成 `sfence.w.inval` / `sinval|hinval` /
  `sfence.inval.ir`，因此不能把三者当成彼此独立且等价的 flush。inactive-metadata family 仍不声称覆盖
  通知机制或 active page-table observation；active mapping和 IPI transport分别要求显式
  SATP/VSATP/HGATP、ASID/VMID、privilege及 platform-MMIO 合同，PMP/PBMT和完整 fault attribution仍是后续轴。

对应官方章节：

- https://docs.riscv.org/reference/isa/v20260120/unpriv/a-st-ext.html
- https://docs.riscv.org/reference/isa/v20260120/unpriv/rvwmo.html
- https://docs.riscv.org/reference/isa/v20260120/unpriv/zawrs.html
- https://docs.riscv.org/reference/isa/v20260120/unpriv/zalasr.html
- https://docs.riscv.org/reference/isa/v20260120/unpriv/cmo.html
- https://docs.riscv.org/reference/isa/v20260120/unpriv/v-st-ext.html

`riscv_fuzz_test` 的合理剩余职责是：把计划中的 shared/private object 映射到模板，安装 trap、marker、
唯一退出 owner 和 instruction-limit，调用 GNU assembler，再用 Spike 检查每 hart 的 target/marker 与
最终退出。它不应再次决定随机 pair、改 target operand、重新解释 reservation set 或复制一套多 hart
生成策略。

## 范围和冻结基线

本轮验证冻结在 Unified DB `main@2182be2a1f1f9eb91d100e9848089084ce91e24f`：

- catalog instruction records：1356；
- extensions：167；
- RV32/RV64 展开 variants：2574；
- 显式地址访存 records：568；
- 带 typed concurrency metadata 的 records：601。

这里的 601 不等于“601 条原子指令”。它包括普通 load/store、原子、栅栏、cache-block、等待、NTL 和
隐式访存控制流。扩展属性、CSR 行为和平台设备必须使用独立 denominator，不能因为没有新 opcode
就从验证范围中消失。

GNU 不支持或 Spike 以 illegal-instruction trap 处理的指令仍保留在 catalog 分母中。GNU 不支持时
记录 `ASSEMBLER_UNSUPPORTED`；Spike 不支持但 GNU 可汇编时记录 capability/exception 结果，并继续
验证 trap continuation、唯一 marker 和最终正常退出。不能改用 `.insn`、替换 opcode 或自动补扩展。

## 本次重新核对发现并修正的遗漏

这次不是只按 mnemonic 搜索，而是同时检查了 1356 条 instruction records、167 条 extension records、
每个 `definedBy` 分支、RV32/RV64 ownership、隐式访存和无 opcode property。发现了两类真实遗漏：

1. `ntl.p1/pall/s1/all` 与四条 `c.ntl.*` 共 8 条 instruction records 原先没有 typed concurrency
   class；现在统一标为 `NonTemporalHint`。它们的目标是“紧邻的下一条显式访存指令”，所以专用 adapter
   已把 hint 与 target 建成不可拆散的两个 typed slot capsule，而不是把 NTL 当作独立 cache operation。
   为保持相邻性，memory target 的 `BaseAddress` setup 由前一个 hint slot 持有；machine-readable shared
   mapping 也明确指向这个 setup owner，而不是假装空的 memory prelude 仍能独立解析地址。
2. Unified DB 用 `(XLEN=64 && Zca) || Zclsd` 表示 `c.ld/c.sd/c.sdsp`。旧 parser 只收集显式
   `xlen: 64`，漏掉了由 RV32-only `Zclsd` extension metadata 携带的分支。现在 `definedBy` 的
   `allOf/anyOf/oneOf` 会按交集/并集计算 XLEN，恢复这 3 个 RV32 variants。连同原本已保留的
   `c.ldsp`，Zclsd 的四条压缩 pair 指令已齐全；总 variant denominator 从 2571 修正为 2574。

另外确认了两项不是 opcode 遗漏，而是必须加入 property denominator 的遗漏：`Zama16b` 和
`Ziccamoc`。前者保证不跨自然对齐 16-byte granule 的 misaligned load/store/AMO 具有原子性；后者
要求 cacheable+coherent main-memory PMA 提供 AMOCASQ 级支持。

## 已核对的相关指令清单

### 直接原子和同步指令

| 类别 | records | catalog 范围 |
| --- | ---: | --- |
| 普通 atomic RMW | 144 | Zaamo 的 W/D 与 Zabha 的 B/H，覆盖 swap/add/xor/and/or/min/max/minu/maxu 及 relaxed/aq/rl/aqrl |
| compare-and-swap | 20 | Zacas 的 W/D/Q 12 条，加 Zabha+Zacas 的 B/H 8 条 |
| load-reserved | 8 | `lr.w/d` 及 aq/rl/aqrl |
| store-conditional | 8 | `sc.w/d` 及 aq/rl/aqrl |
| 独立 acquire load | 8 | Zalasr 的 `lb/lh/lw/ld.{aq,aqrl}`；D 仅 RV64 |
| 独立 release store | 8 | Zalasr 的 `sb/sh/sw/sd.{rl,aqrl}`；D 仅 RV64 |
| reservation wait | 2 | `wrs.nto`、`wrs.sto` |
| shadow-stack atomic | 2 | RV32 `ssamoswap.w`、RV64 `ssamoswap.d`，aq/rl 是 typed operand |

AMOCAS.B/H 的精确请求集合必须同时包含 `Zabha + Zaamo + Zacas`。RV32 AMOCAS.D 的 compare/result
与 replacement 都是偶数起始的双寄存器，RV64 AMOCAS.D 是普通单寄存器；RV64 AMOCAS.Q 是偶数
起始双寄存器。失败的 AMOCAS 保留所请求的 acquire 语义，但没有 release 语义。

### 所有会参与共享内存行为的普通访存

显式地址的 568 条访存现在全部有 typed concurrency 分类。其中，非原子的普通访存为：

| 类别 | records | 覆盖内容 |
| --- | ---: | --- |
| PlainLoad | 208 | I/C 标量整数、F/D/Q/Zfh 浮点、H 的 HLV/HLVX、全部 vector load |
| PlainStore | 155 | I/C 标量整数、F/D/Q/Zfh 浮点、H 的 HSV、全部 vector store |

这两类不能只按 `lw/sw` 建模。至少要保留 access width/动态 vector footprint、地址空间、对齐、
fault-only-first、ordered/unordered indexed、segment、stride、mask、tail、`vstart` 和 hypervisor
两阶段翻译上下文。普通 vector memory operation 不是一个跨所有 lane 的原子事务；当前 frozen
catalog 也没有标准 vector AMO opcode，不能虚构 vector-atomic oracle。

RV32 的 64-bit pair load/store 复用已有 mnemonic，而不是新增另一套名字：

- `ld/sd`：RV32 要求 exact set 中显式存在 `Zilsd`，data/result 是偶数起始的双寄存器；
- `c.ld/c.sd/c.ldsp/c.sdsp`：RV32 要求 `Zclsd + Zilsd`，同样使用双寄存器；
- 同名 RV64 variants 仍是普通单寄存器 64-bit load/store，不得被 pair 规则污染。

这 6 条 records 已保留 per-XLEN register span。runner 必须同时检查低/高 32-bit lane、pair 与地址
寄存器的可行 alias，以及 64-bit memory footprint；不能只观察低 word 后宣称 pair load/store 通过。

### 容易被括号地址语法扫描遗漏的隐式访存

下列 10 条指令没有普通 `offset(base)` 语法，但会读写内存，现已单独分类：

- `cm.push`：多寄存器 stack-frame store；
- `cm.pop`、`cm.popret`、`cm.popretz`：多寄存器 stack-frame load，其中后两条还改变控制流；
- `sspush.x1/x5`、`sspopchk.x1/x5`：隐式 shadow-stack store/load；
- `cm.jt`、`cm.jalt`：通过 `jvt` 读取 XLEN 宽 jump-table entry 后跳转。

这些 family 不能假装成单一固定宽度 `lw/sw`。执行 adapter 必须显式准备 SP/SSP/JVT、逐项 footprint、
异常策略和 continuation；`cm.popret*`、`cm.jt/jalt` 还必须同时满足控制流 capsule 合同。

### 栅栏、地址翻译、缓存和等待

- memory fence：`fence`、`fence.tso`；
- instruction-fetch fence：`fence.i`；
- translation fence/invalidation：`sfence.vma`、`hfence.vvma`、`hfence.gvma`、`sinval.vma`、
  `hinval.vvma`、`hinval.gvma`、`sfence.w.inval`、`sfence.inval.ir`；
- cache-block operation：`cbo.clean`、`cbo.flush`、`cbo.inval`、`cbo.zero`；
- prefetch hint：`prefetch.i/r/w`；
- non-temporal hint：`ntl.p1/pall/s1/all` 与 `c.ntl.p1/pall/s1/all`；
- wait/hint：`wfi`、`pause`、`wrs.nto/sto`。

`fence.tso` 是 I 中的指令，不依赖 Ztso；Ztso 本身没有新 opcode。`fence` 的 pred/succ 中 I/O 与
memory 的 R/W bit 必须作为 typed 测试维度，不能只测试 `fence rw,rw`。translation fence 的地址、
ASID/VMID、全局/局部 scope 也必须保留，不能把八条指令压成一个无 operand 的“TLB flush”。

NTL 是可忽略的性能 hint，不允许把“cache 一定未分配”作为 ISA oracle。可验证的是：原始 hint 与其
紧邻 target 均被保留、target 的架构结果/异常不变、marker/exit 可达。target 域要覆盖普通 scalar、
FP、vector、HLV/HSV、LR/SC、AMO、Zicboz 和 prefetch；Zicbom 的 clean/flush/inval 明确不受 NTL
影响。hint 与 target 之间插入 interrupt 时，恢复点仍是 target，不能错误地把 hint 施加到 trap
handler 的第一条访存。

### 没有新增 opcode、但必须单独验证的属性和平台合同

以下扩展不能放进 instruction denominator 后假装已经覆盖：

- `Za64rs`、`Za128rs`：reservation-set 的连续、自然对齐和最大范围；
- `Ziccrse`：受约束 LR/SC loop 的 forward progress；
- `Ziccamoa`：cacheable+coherent main memory 对 A 中 AMOArithmetic 的支持；
- `Ziccamoc`：cacheable+coherent main memory 的 AMOCASQ 级 PMA 支持；
- `Zama16b`：不跨自然对齐 16-byte granule 的 misaligned load/store/AMO 原子性；
- `Zicclsm`：普通 scalar/vector misaligned load/store；不包含 AMO 和其他 specialized access；
- `Zic64b`：64-byte cache-block property；
- `Ziccif`：自然对齐、power-of-two、至多 `min(ILEN, XLEN)` 的 instruction fetch atomicity；
- `Ziccid`：I/D coherence and consistency contract；
- `Ztso`：全局内存模型属性；
- `Smaia/Ssaia`、`Sstc`：IPI/timer/interrupt 场景所需的 CSR 与平台能力。

IPI 不是一条 CPU opcode；它由 AIA/CLINT 等平台接口触发。IMSIC/APLIC、PMA、cache-block size、
reservation-set strategy、可用 privilege mode 和页表模式都必须进入 configuration serialization。

地址翻译 property 也要独立列项：`Svade/Svadu` 的 PTE A/D 行为、`Svvptc` 的 invalid-to-valid
eventual visibility、`Svnapot`、`Svpbmt`、`Svrsw60t59b`、`Ssccptr` 以及 H 的 VS/G 两阶段组合。
`Ssccptr` 要求 cacheable+coherent main memory 支持硬件 page-table reads，不能用一次普通 load 成功来
代替。`Svadu` 硬件更新 PTE 本身是带全局内存顺序约束的原子更新，不能只检查最终 A/D bit；需要检查它位于触发访问
之前，并让 FENCE/aq/rl 场景验证远端 hart 所见的排序。

完整 extension keyword 复核还找到了几个边界项：`Smpmpmt`/`Svpbmt` 会改变 effective memory type，
`Ssube` 会改变 U-mode data byte order，二者都要进入 memory configuration；`Ssqosid` 是共享 cache/
bandwidth 的 QoS 标识，适合做 contention stress 维度，但不是 Spike 功能结果 oracle；development 状态的
`Svukte` 以及 `Zkt/Zvkt` 的 address/data-independent timing 属于 timing/security audit，不得借一次 Spike
正常退出宣称通过。它们在报告中使用独立 scope/status，不能混入 1356-opcode functional PASS 计数。

## 再次复核后的补充：不能遗漏的边界、平台和 harness 语义

对 frozen Unified DB 的标准 instruction 和 extension metadata 做第二轮交叉核对后，没有发现第 611 条
应加入 opcode memory/concurrency inventory 的标准 record；601 条 typed metadata、568 条显式访存和 10 条
隐式访存的分母保持不变。这个结论**不**表示多 hart 验证已经完整。其余风险集中在下面六个不能从单条
opcode 名称推导出的维度，必须成为 scenario schema 的必填字段和独立完成条件。

### 1. 物理对象与 PMA 域是 oracle 的前提

每个地址都必须显式标注 `virtual_address`、`physical_address`、PMA 类型、cacheability、coherency、
permission 和与其他地址的 alias relation。随机地址不能只是在同一 RAM 数组中加偏移。至少有以下域：

| 域 | 可用于 | 禁止的错误假设 |
| --- | --- | --- |
| cacheable coherent main memory | AMO/LRSC/Zalasr、RVWMO litmus、Ziccid | 不可把它当作 I/O fence 覆盖 |
| cacheable but non-coherent / explicitly unsupported memory | capability-negative、CBO/平台 contract | 不可把 AMO 成功当作其被 `Ziccamoa/c` 保证 |
| MMIO input/output region | `fence` 的 I/O predecessor/successor、IPI/timer/device writer | 不可用普通 RAM load/store 冒充有副作用的 I/O |
| executable code region | `fence.i`、Ziccif、self-modifying/remote code update | 不可与 tohost、trap vector 或结果区共用 cache line/page |
| page-table / translation metadata region | SFENCE/HFENCE/SINVAL、Svadu/Svade | 不可与测试数据、marker 或 stack 共用 |

`fence` 的 I/O 位只有面对真实或受控模拟的 device transaction 才有可判定含义；单纯在 RAM 上运行
`fence iorw,iorw` 只验证了解码和线性退出。PMA 缺失时的状态应为 `MISSING_PLATFORM_CONTRACT`，不是
functional PASS。DMA/device writer 也必须作为一个明确的可选 agent：其 reservation invalidation、cache
coherency 和 completion ordering 由平台 contract 决定，不能由两个 CPU hart 的结果替代。

### 2. 原子性有 alignment、overlap 和 address-translation 三个不同域

单 hart/double hart AMO adapter 必须分开生成并报告：

- natural-aligned same-size access：A/Zabha/Zacas 的主功能与 linearization 域；
- same-size non-overlap、same cache-line false sharing、different-line control：用于排除 harness 假共享；
- mixed-size overlap、subword byte-lane overlap 和 partial overlap：只用明确的 allowed-outcome 集合，
  不把任意一个整数结果误判为 torn failure；
- misaligned but contained-in-one-16-byte-granule：仅当 `Zama16b` 的 platform contract 选择时进入
  atomic guarantee 域；
- cross-granule misalignment、unmapped/permission/PMP fault：显式 exception domain，检查 cause、tval、
  exact resume 和 marker，而不是把它并入 AMO PASS；
- same physical object through two virtual aliases：仅在已配置地址转换时测试，分别覆盖 valid alias、
  remap and stale-TLB、ASID/VMID/global mapping。LR/SC reservation 和 AMO linearization都以实际
  physical overlap/平台定义的 reservation set 为准，不能根据虚拟地址字符串判断。

RV64 `.w` 的 register writeback sign extension、RV32 AMOCAS.D 和 RV64 AMOCAS.Q 的 pair span，仍须
和 raw memory bit-vector 分开比较。对 AMOCAS 要额外记录 compare/replacement/source 在目标提交前的
快照：`rd` 与 source alias 合法时，oracle 使用旧 source 值，不能使用 target 写回后的 `rd`。

### 3. 跨 hart启动、trap、退出本身必须不污染被测执行

多 hart capsule 必须有明确的 harness memory layout：每 hart 私有 stack、trap frame、marker、result
slot 和 scratch reservation-cleanup word；共享启动门、被测对象、tohost/exit ownership 以及 page tables
必须独立对齐并与彼此隔离。需要记录以下事实：

- 每个 hart 的 boot PC、stack、`mscratch/sscratch`、trap vector、privilege 和 enabled extension set；
- 启动 barrier 使用的读写/AMO/fence 不与 litmus 地址形成同一 address、cache line 或 page；
- trap handler 保存/恢复的所有可见寄存器、`*epc/*cause/*tval`，以及从 target 到 continuation 的精确
  PC；handler 内的访存不得意外成为 NTL 的紧邻 target；
- 只有指定 owner 在所有 hart 抵达终点并写入 completion slot 后才写 `tohost=1`；任何 hart 提前退出、
  重复写 tohost、或以 host timeout 代替 WFI/Zawrs completion 都是 harness failure；
- target、marker、final exit 都按 hart 编号和 stable trace ID 匹配。即使一个 hart 触发预期 illegal
  instruction 或 page fault，也必须验证它恢复且不阻塞其他 hart 的终止。

这也是为何 Spike 的多 hart运行只能证明 capsule 的执行性、trap resume、marker 和退出；它不能替代
独立 memory-model oracle，也不能从单一调度推出 forward-progress 或公平性。

### 4. RVWMO oracle 必须是声明式 allowed-outcome oracle，而非观察到一次 Spike 顺序

litmus adapter 应从模板参数自动生成每 hart instruction stream、dependency、fence/order、对象映射和
allowed/forbidden tuple。它需要以实现版本化的 RISC-V axiomatic model（例如可复现的 herd/rmem model
或等价的内部 checked model）计算 forbidden set；模型版本、配置和完整 outcome set 写进 artifact。
Spike 只负责运行和捕获 observed tuple。若环境没有该模型工具，scenario 必须报告
`MODEL_OR_PLATFORM_UNAVAILABLE`，不得把“没有看到坏结果”写成 PASS。

除 MP/SB/LB/IRIW 之外，模板集合还要包含：

- Rfi/FR、RSW、CoRR/CoRW/CoWR/CoWW、store-buffer forwarding 和 same-address PPO；
- address/data/control dependency，并在 control dependency 场景明确是否包含满足规范所需的 instruction
  dependency/fence；
- release sequence/publication、acquire observation、AMO/LRSC/Zalasr mixed synchronization，以及
  failure-AMOCAS 只有 acquire、无 release 的反例；
- mixed-size byte-lane、unaligned exception、atomic-vs-plain observation；
- 3/4-hart cumulative WRC/RWC/IRIW，和 Ztso property 与 `fence.tso` 的差异；
- I/O ordering 仅在上面的 MMIO domain 可用时实例化，instruction/data/translation cache effects 不与
  RVWMO data-memory outcome 混成一个 oracle。

采样策略不能把“每种 outcome 都在 Spike 上出现”作为通过条件：很多弱允许结果在特定实现或调度上不会
出现。禁止结果一次出现即失败；要求结果只有在规范明确要求 progress/visibility 且 platform contract
存在时才可设为必达。

### 5. cache、translation、interrupt 与 CSR 是有状态 family，不是单条随机指令

以下矩阵补上先前计划中容易遗漏的状态转换。每项先恢复已知基线，再运行 target capsule，再对另一 hart
的观察和最终状态做判定；不能让随机 CSR 写入破坏 test harness 后仍解释为 DUT 错误。

| family | 必须覆盖的状态轴 | 主要误判风险 |
| --- | --- | --- |
| CBO / prefetch / NTL | block interior/edge、clean/dirty、same/different hart、permission/`*envcfg`、NTL 紧邻 next-memory、interrupt between hint and target | 将 hint/cache placement 当成架构必达结果；把 CBO 的物理地址语义当普通 VA load/store |
| `fence.i` / Ziccif / Ziccid | local self-modifying code、remote writer/remote executor、portable remote fence protocol、aligned instruction size、faulting/torn encoding recovery | 要求远端 I-cache 自动同步，或把 Ziccid 当 `fence.i` 的替代 |
| SFENCE/HFENCE/SINVAL | VA/ASID/VMID = zero/nonzero、global/non-global PTE、VS/G-stage、invalid-to-valid、valid-to-invalid、page-size/NAPOT、scope and ordering pairs | 将 single-hart TLB flush 成功视为远端 shootdown 或 two-stage correctness |
| Svade/Svadu/Svvptc/PTE writer | A/D initial bits、hardware update vs fault、PTE write ordering、concurrent map/unmap、PMP/PBMT/memory type | 只看最终 A/D bit，遗漏 update-before-access 与 remote observer ordering |
| WFI/IPI/timer/AIA | enabled/disabled pending interrupt、delegation、stateen/envcfg gating、spurious WFI resume、hart start/stop, timer race | 把 host timeout、Spike scheduling或 device delivery 当 ISA outcome |
| CSR-backed control state | per-hart vs shared/external owner、WARL/WLRL/WPRI/read-only、restore-before-exit、write/readback/effective value | 随机写 `misa`、`mstatus`、`*tvec`、`satp` 等破坏控制流后继续归因 target |

CSR generator 因而要增加 `CsrScope`（hart-local、shared platform、external-device）、`RestorePolicy` 和
`ControlFlowRisk`。高风险 CSR 只能在显式 privilege/state capsule 内选择；普通 catalog random run 保持
只读或 save/restore 白名单。`misa` 的 extension enable、`xstatus` 的 endian/virtualization/interrupt bits、
`*tvec/*epc`、`satp/vsatp/hgatp`、PMP、`jvt`、SSP、`*scratch` 和 tohost 映射都不能由通用 CSR 随机策略
无约束写入。

### 6. 向量、隐式 memory 和 security/timing 的独立边界

310 条 vector memory records 要按 element/segment 分解事件：mask/tail、`vstart` restart、fault-only-first
的 partial completion、unit/strided/indexed、ordered/unordered indexed、negative/zero stride、LMUL/EMUL、
SEW/EEW、segment field count 和 vector register group overlap。两个 hart 对同一 vector footprint 竞争时，
oracle 只允许逐 element/字节的规范结果；不得把一次 vector load/store 误建模成单一 atomic transaction。

`cm.push/pop/popret/popretz` 还需要 stack-frame overlap、SP adjustment、saved-register list、fault-mid-frame
和 return continuation；`sspush/sspopchk/ssamoswap` 需要 SSP bounds/permissions、shadow-stack mismatch and
trap; `cm.jt/cm.jalt` 需要 JVT alignment/entry width/translation, link register and continuation。它们共享
memory/concurrency inventory，但各自仍是 single-purpose family adapter。

最后，`Zkt/Zvkt` 的 data/address-independent timing、Ssqosid bandwidth contention、debug halt/resume、
NMI 和 power-management observability 只能报告为 `NONFUNCTIONAL_NOT_MEASURED` 或 platform-specific timing
result。禁止用 Spike 的 instruction count 或 wall clock 证明 constant-time、QoS 或 power behavior。

### 不直接作为 target、但属于多 hart harness 的指令

以下 instruction records 不能混进 atomic denominator，但必须有定向 capsule：

- 6 条 Zicsr：`csrrw/csrrs/csrrc` 及 immediate forms，用于配置 interrupt、translation、CBO、
  envcfg/stateen/delegation；
- trap/return：`ecall`、`ebreak`、`mret`、`sret`、`mnret`、`dret`；
- H 的 `hlv/hlvx/hsv` 已作为显式访存计数，但还要分别测试 VS-stage/G-stage fault attribution；
- `wfi` 的退出依赖平台 interrupt source，不能把 host timeout 当作 WFI 语义 oracle。

相关 CSR state 至少包括 `mstatus/sstatus/vsstatus`、`mie/mip/sie/sip/vsie/vsip/hie/hip/hvip`、
`medeleg/mideleg/hedeleg/hideleg`、`mtvec/stvec/vstvec`、`mepc/sepc/vsepc`、`satp/vsatp/hgatp`、
`menvcfg/senvcfg/henvcfg` 及 RV32 high halves、`mstateen/hstateen/sstateen`、PMP、AIA select/data、
`stimecmp/vstimecmp`、`jvt` 和 shadow-stack pointer。每次 scenario 只写白名单字段，并保存 before/write/
readback/effective 四态；WARL coercion 不能当作随机失败。

trap capsule 还要记录 `Sstvecv/Sstvala`、`Smdbltrp/Ssdbltrp`、`Smrnmi` 等 capability 对入口和 fault
metadata 的影响。这些仍是 property/CSR contract，不是另一批 memory opcode；`mret/sret/mnret/dret`
只有在对应 mode 和保存状态已显式准备时才允许进入随机 target 域。

## 自动生成和 oracle 设计

### 1. 单 hart atomic transition

对每条 GNU 可汇编 atomic record，按 typed profile 自动展开：

- operation、B/H/W/D/Q width、relaxed/aq/rl/aqrl；
- signed/unsigned boundary、wraparound、long carry、alternating/sparse/high-entropy；
- RV64 `.w` 的无关高 32 位噪声；
- CAS match、low-bit mismatch、high-bit mismatch；
- `rd=x0`、data=`x0`、address/data/result alias 和合法 pair alias；
- 同地址自然对齐、cache-line 内部和边缘附近的合法位置。

每个 target 记录 initial memory、typed source、observed old value、expected final memory、observed final
memory、result extension rule、register span、seed、trace ID 和 marker。operation/scenario 不兼容或寄存器
范围无解时返回结构化错误，不换场景、不扩大范围。

地址和值不只做均匀随机。共享对象布局要系统覆盖 same address、same 16-byte granule、跨 16-byte
granule、same cache line different word、cache-line split、same page、page split、不同页同 cache set
候选和不同 cache line control。writer value 使用 hart-specific tag、byte-lane sentinel、ABA、0/all-ones、
signed boundary、carry chain、alternating/sparse 和 seeded entropy，使 torn/mixed-size/错误旧值可以从
完整 tuple 中直接定位。

### 2. 双 hart 原子线性化

两个 hart 对同一对象各执行一个 target。oracle 分别计算完整的两种串行顺序：

```text
(old_h0, old_h1, final_memory) for h0 -> h1
(old_h0, old_h1, final_memory) for h1 -> h0
```

实际 tuple 必须整体匹配其中一个顺序，不能把三个字段分别从两个顺序中挑选。随后复用同一 adapter
覆盖：

- 所有 RMW operation 与 B/H/W/D/Q width；
- CAS exactly-one-winner、both-fail 和不同 compare 值；
- AMOADD ticket uniqueness；
- lock acquire/release 与 bounded retry；
- hart role swap、schedule seed、延迟扰动；
- same address、same cache line different object、different cache line；
- mixed-size overlap/non-overlap，明确区分规范保证、实现属性和故意异常域；
- atomic 对普通 load/store 的 torn-value 检查。

hart 拓扑至少有 2-hart 核心域和 3/4-hart cumulative/IRIW 域。schedule 扰动使用 bounded delay、role
swap、启动次序和 iteration seed；启动 barrier、结果槽、marker、tohost 与 target cache line/page 全部
隔离，避免 harness 自己制造 false sharing 或额外排序。报告既保存 generation seed，也保存 schedule
seed 和每 hart delay plan。

Spike 用于证明程序能运行到每个 marker 并正常退出；多 hart 合法性由 allowed-outcome/linearization
oracle 判定，不要求跨 hart trace 与某个固定 Spike 调度逐事件相等。

### 3. LR/SC 与 Zawrs

必须覆盖：

- constrained loop eventual success；
- 无先前 LR 的 SC 必败；
- LR/SC address 不同、width 不同必败；
- 本 hart intervening SC 必败；
- 另一 hart 对 reservation set 的 store、AMO、成功 SC 使 victim SC 失败；
- exact-access、64B、128B reservation strategy 下，同地址和已知 set 内不同地址；
- 外部干扰停止后 constrained loop 恢复 progress；
- trap/interrupt/debug/translation 改变造成 reservation 丢失时采用允许结果集合；
- `wrs.nto/sto` 无 reservation、spurious resume、外部 writer 唤醒和 bounded termination。

SC failure 只要求非零，不固定为 1。WRS 允许 spurious resume，不把“由哪一个事件唤醒”当成唯一
oracle。任何可能永久等待的场景都需要 bounded capsule 和 instruction limit。

### 4. 内存顺序 litmus

family runner 至少生成 MP、SB、LB、CoRR、CoRW、CoWR、CoWW、WRC、RWC、IRIW、Dekker，以及
RMW/CAS 参与的 publication 场景。还要覆盖 address/data/control dependency、same-address PPO、
mixed-size overlapping bytes、3-hart cumulative ordering 和 atomic-vs-plain observer。每个场景分别比较：

- relaxed RVWMO；
- AMO/LRSC/Zalasr 的 aq、rl、aqrl；
- `fence` 的 I/O/R/W predecessor/successor 组合；
- `fence.tso`；
- Ztso property mode。

报告保存完整 allowed/forbidden outcome set、观测次数和 schedule seed。没有采到某个 weak-but-allowed
outcome 不等于证明它不可能；观察到 forbidden outcome 才是确定失败。barrier、启动握手和结果收集
必须与被测 litmus 地址隔离，避免 harness 自己把 target 过度排序。

### 5. cache、取指和地址翻译

- CBO：block interior/edge、same/different block、权限/环境配置、dirty/clean 状态、另一 hart 观察者；
- `fence.i`：本 hart self-modifying code；远端 hart 修改代码时显式区分 portable remote fence protocol、
  `Ziccif` 和 `Ziccid` property；
- translation：address/ASID/VMID scope、global mapping、两阶段翻译、PTE A/D、Svinval 成对序列；
- translation property：Svade/Svadu、Svvptc invalid-to-valid、Svnapot、Svpbmt 与 concurrent PTE
  writer/table-walker；
- interrupt：IPI 唤醒 WFI、timer、delegation/stateen gating，要求 marker 和最终 exit；
- instruction-fetch atomicity：替换自然对齐指令字时不得观察 torn encoding，非法指令仍走可恢复 trap。

## 报告和完成条件

除全 catalog 的 1356-record 报告外，新增独立的 `concurrency_scenarios` 和 `platform_properties` 数组。
每个 scenario 至少保存：

- instruction/family/property、RV32/RV64、exact extension set、privilege/platform contract；
- operation、width、ordering、address relation、value scenario、register relation；
- hart count、role assignment、schedule seed、generation seed；
- initial state、allowed outcomes、observed outcome；
- typed instruction serialization、assembly、ELF、Spike command/log/trace；
- 每 hart target PC、target commit/exception、continuation marker、normal exit；
- assembler/Spike capability、最终枚举状态和 artifact path。

完成时强制检查：

1. 1356 条 catalog records 仍全部有且仅有一个最终状态，`silently_omitted=0`；
2. 568 条显式访存全部有 typed concurrency 分类；
3. 上述 10 条隐式访存全部进入 family report；
4. 8 条 NTL instructions 全部有 hint+target capsule，且 NTL 不被误当作强制 cache 行为；
5. RV32 `ld/sd/c.ld/c.sd/c.ldsp/c.sdsp` 全部保留 pair span 和 exact Zilsd/Zclsd set；
6. 198 条直接原子/同步 records 和 2 条 shadow-stack atomic records 全部进入 atomic inventory；
7. `Zama16b`、`Ziccamoc` 等 instructionless properties 各有独立
   PASS/UNSUPPORTED/MISSING_CONTRACT/FAILED 状态；
8. 每个双 hart case 的两个 target、两个 marker 和两个 hart final exit 都被验证；
9. GNU unsupported 和 Spike illegal-instruction 不从分母删除；
10. 所有正常退出证据只来自 Spike；
11. 首个失败可单独重放，缩减不删除 target、不换 opcode、不改 extension set。

## 实施顺序

1. 固化 601 条 typed metadata、2574 variants 和上述 instruction/property inventory；
2. 先重跑全 catalog baseline，证明新增 3 个 Zclsd variants 及 8 条 NTL 不被静默遗漏；
3. 把 typed atomic profile 接入现有 catalog runner，生成单 hart transition baseline；
4. 按 family 接入双 hart linearization、CAS、ticket、LR/SC、Zawrs；
5. 接入 aq/rl、FENCE、fence.tso、Ztso litmus；
6. 接入 NTL、CBO、instruction-fetch、translation、IPI/WFI property scenarios；
7. 每完成一个 family 全量重跑，按最大失败类别修复；
8. 最后更新 frozen baseline、运行 workspace tests 和 Spike 回归，再拆分提交并推送两个主线。

## 第三轮完整性复核：剩余项、边界和实施次序

这轮复核以冻结 catalog 的每条 instruction、所有 167 个 extension 以及 instructionless property 为输入，
而不是只搜索 `amo`/`load`/`store` mnemonic。结论是：没有发现应当加入 1356 条 opcode 分母、却尚未进入
568 条显式或 10 条隐式访存 inventory 的第 579 条 memory instruction。此前最容易漏掉的
`c.ld/c.sd/c.ldsp/c.sdsp` RV32 pair variants、8 条 NTL 和 shadow-stack/jump-table 隐式访存已经在前两轮
补入。下面的项目不是可以忽略的“没有新 mnemonic”，而是下一阶段必须落实为 scenario、configuration
或独立 property denominator 的剩余范围。

### A. 不应被普通随机流吞掉的相关 instruction/state family

| 范围 | catalog 目标或状态 | 需要补的验证合同 |
| --- | --- | --- |
| CFI landing pad | `lpad`（Zicfilp） | 既测合法/非法 indirect landing，也测 `x7` landing-pad label、`*envcfg.LPE` gate、异常后的精确 continuation；它不是普通无副作用 NOP。 |
| shadow stack 状态 | `ssrdp`、`sspush.*`、`sspopchk.*`、`ssamoswap.*`（Zicfiss） | 除内存 footprint 外，还要记录 SSP/SSP bounds、`*envcfg.SSE` gate、不同 hart 的私有 shadow stack，及 mismatch/fault 不污染另一个 hart 的完成协议。`ssrdp` 虽无普通地址 operand，仍必须验证读取的是当前 hart 的 SSP state。 |
| may-be-operation | 40 条 `mop.r.*`/`mop.rr.*` 与 8 条 `c.mop.*` | 以 implementation-defined may-be-operation capsule 保存原 opcode、所有寄存器前后值、trap/marker/exit；不能在测试中假设它一定是 NOP、也不能把它改写成 NOP。若实现声明附加行为，应使用该实现的 capability contract 做单独 oracle。 |
| debug/NMI/control-transfer state | `dret`、`mnret`、`mret`、`sret`、`ecall`、`ebreak`、`wfi`、`sctrclr` | 这些目标只能出现在准备好 debug/NMI/trap frame 的 state capsule。尤其 debug entry、NMI、single-step 和 trigger 都可能清除 reservation、改变进度或插入异步事件；不能在 LR/SC failure 中将其当作普通另一 hart store。`sctrclr` 的 Smctr/indirect-CSR 依赖是 GNU gap，但仍是 control-transfer-recording property 而非可删除 opcode。 |
| floating/vector architectural state | FP `fflags/frm/fcsr`、V `vl/vtype/vstart/vxsat/vxrm` 及 vector memory | 每 hart 保存/恢复 state；vector fault/restart 以 element 顺序和 `vstart` 为准。FP/vector register 或 CSR 的同名编号跨 hart 不表示共享状态，只有共享 memory object 才进入 concurrency oracle。 |
| H/privileged memory access | `hlv*`、`hlvx*`、`hsv*`、`sfence.*`、`hfence.*`、`hinval.*`、`sinval.*` | 每个 scenario 明确有效 privilege、VU/VS/HS context、stage-1/stage-2 mapping、ASID/VMID 和 fault attribution。不能将 HLV/HSV 当作普通 S-mode load/store，也不能将一次本 hart invalidation 当作 remote shootdown。 |

`Zicfiss` 的 memory target、`lpad` 的 CFI target、return/trap target 和 `mop*` target 都保留在 1356
catalog 自动执行报告中；上表只规定其额外的多 hart/状态语义报告，绝不为此缩小 catalog 分母。

### B. 必须显式序列化的 gate、有效属性和数据解释

通用 CSR 随机化已有 typed access/value/restore 信息，但多 hart state adapter 还必须把下面字段从“可选
上下文”提升为 replay artifact 的必填配置。没有安全、可恢复的初始化路径时，scenario 的状态是
`MISSING_PLATFORM_CONTRACT` 或 `MODEL_OR_PLATFORM_UNAVAILABLE`，不是 `PASS`。

- `fence`/`fence.tso`：保存 `fm` 与全部 I/O/R/W predecessor/successor bits，并在非 M mode 保存
  `menvcfg/senvcfg/henvcfg.FIOM` 的 effective promotion。冻结 DB 正确把 `fence.tso` 列在 `I`；Ztso 是
  全局内存模型 property，二者不可合并为同一个 extension gate。
- CBO/CFI/shadow-stack：保存 `CBIE/CBCFE/CBZE`、`LPE`、`SSE` 等 `*envcfg` effective 值以及 delegation/
  stateen gate。CBO address 按 physical block 判定，不能用 VA 相同代替 block identity。
- WFI/interrupt：保存 `mstatus.TW`、虚拟化/委派相关 wait gate、enable/pending bit、interrupt source 和
  delivery owner。异步 timer/IPI/AIA/IMSIC/APLIC 是 platform agent；host timeout 不是 wakeup oracle。
- address translation 与访问属性：除 `satp/vsatp/hgatp` 外保存 `MPRV`、`SUM`、`MXR`、PMP、PBMT、
  `Smpmpmt`、page permission 和 effective data byte order。`Ssube`/相关 endian state 会改变 B/H AMO、
  mixed-size byte-lane sentinel 与 ordinary load/store 的字节解释；oracle 因此比较 address-ordered raw
  bytes，再按 target privilege 的 effective endianness 解码寄存器结果。
- counter/trace/debug state：`Zicntr/Zihpm`、Smctr/Ssctr、Sscofpmf、trigger/debug stop 只能作为干扰或
  observability configuration，不能把 cycle/time 值、Spike instruction count 或 wall clock 当作 cross-hart
  ordering/constant-time proof。

### C. 双 hart barrier engine 的必要接口，而不是“多放几条 fence”

现有真实 Spike barrier regression 已证明 complete serial tuple 的可执行性，但它只是 `amoadd.w` 与
`amoswap.w` 的代表 capsule。下一步必须把它提炼为 typed reusable engine，禁止把固定 raw assembly
字符串复制到每个 opcode。其 API 至少区分：

```text
HartSetup -> PreTarget -> TypedTarget -> PublishDone -> PostBarrierObserver -> Marker -> Park
```

每 hart 的 `PostBarrierObserver` 必须发生在所有参与 hart 发布 `done` 之后；默认 Spike wrapper 的 testcase
尾部 wait 发生得太晚，不能拿 target 后立即的 `lw` 当 full-final-memory 观察。engine 必须另外提供：

1. per-hart target/observer/marker PC 与 trace ID；
2. release publication + acquire observation 的明确 fence/order，且 barrier object 与 target 不同 cache line
   和 page；
3. per-hart private stack/trap frame/result slot，sole-owner `tohost` 写入前等待全部 completion；
4. trap-on-target 仍发布 completion 的恢复路径，避免一个 expected illegal/fault hart 让另一 hart 永久等待；
5. typed target serialization、exact extension set、assembly/ELF/Spike log、schedule seed 和最小 replay
   capsule。

这不仅适用于 AMO/CAS；LR/SC、Zawrs、translation fault、NTL interrupt-between-hint-and-target、WFI/IPI
和 vector partial-fault scenario 都要复用同一 lifecycle，避免各 family 自己发明不兼容的退出协议。

### D. 原子/内存模型的遗漏维度应按 domain 分开完成

以下不是可由一次自然对齐同地址 AMO PASS 推导出的覆盖，报告需为每个 domain 单独计数：

1. **AMO/CAS linearization**：先完成所有 GNU 可汇编 Zaamo/Zabha/Zacas target 的 same-size natural-aligned
   two-hart tuple；随后是 CAS one-winner/both-fail、ticket、role swap、B/H byte-lane、RV32 AMOCAS.D/RV64
   AMOCAS.Q pair span、RV64 `.w` sign extension 和 legal alias。
2. **overlap/alignment**：same-line different object 是 harness control，不等于 overlapping object；mixed-size/
   partial-byte overlap 只有显式 allowed-outcome model 才能判定；`Zama16b` contained-in-16-byte-granule 是
   独立 platform guarantee；cross-granule、PMP/permission/unmapped 则是 exception/resume domain。
3. **reservation/liveness**：LR/SC 需区分 exact-address、已声明的 64/128-byte reservation domain、trap/debug/
   translation invalidation、SC result 非零即可失败、interference-stops 后 constrained-loop progress；Zawrs
   允许 spurious wakeup。缺少 `Za64rs/Za128rs/Ziccrse` 平台合同不得伪造 forward-progress PASS。
4. **ordering**：用版本化 RVWMO axiomatic allowed/forbidden-outcome oracle 覆盖 MP/SB/LB/IRIW 之外的
   Rfi/FR、RSW、CoRR/CoRW/CoWR/CoWW、dependency、same-address PPO、publication、failed-CAS-no-release、
   AMO/LRSC/Zalasr mixed、mixed-size 和 3/4-hart cumulative tests。一个 Spike schedule 只产生 sample，
   不能证明所有 allowed outcome，更不能替代 model。
5. **non-CPU writer**：DMA、MMIO、IPI/timer 和 remote I-cache updater 只能以已声明 device/platform agent
   接入。CPU-hart store 不能冒充 MMIO side effect；未提供 agent 时报告缺 contract，而非把 RAM litmus 标为
   I/O/fence.i/remote-coherence PASS。

### E. 报告结构和优先级的最终补充

catalog `CatalogAuditStatus` 仍只描述一个 instruction attempt 的 GNU/Spike/marker/exit 终态。多 hart 和
property 报告另设互斥状态，例如 `PASS`、`CAPABILITY_UNSUPPORTED`、`MISSING_PLATFORM_CONTRACT`、
`MODEL_OR_PLATFORM_UNAVAILABLE`、`EXPECTED_EXCEPTION_OBSERVED`、`FORBIDDEN_OUTCOME`、
`HARNESS_PROTOCOL_FAILED`、`NONFUNCTIONAL_NOT_MEASURED`；不得把模型/平台缺失伪装成 catalog
`SPIKE_UNSUPPORTED`，也不得纳入 functional PASS。

按投入产出和基础依赖，实施顺序固定为：

1. 将已验证的 two-hart barrier capsule 抽成 typed engine，并输出 scenario JSON/Markdown/failure artifact；
2. 覆盖全部 AMO/CAS natural-aligned same-size tuple，再按 failure report 扩展 CAS/ticket/pair/alias；
3. 补 LR/SC/Zawrs 的 reservation/progress domains；
4. 引入版本化 RVWMO model 后做 fence/aq/rl/Zalasr/Ztso litmus；
5. 在明确 platform contract 下做 CBO/NTL/fence.i/translation/interrupt；
6. 最后报告 timing/QoS/debug/power 的非功能范围，绝不把 Spike 的快速结束误写成这些属性已经验证。

## P0 implementation status (2026-08-06)

The first infrastructure slice of this plan is now implemented and is shared by
the generator and the Spike harness:

- `MultihartMemoryLayoutContract` and `MultihartMemoryObject` make PMA,
  cacheability/coherency, ownership, permissions, aliasing, VA/PA declaration,
  page size and cache-block size explicit.  An absent physical address is
  preserved as `None`; the generator never assumes identity mapping.
- `MultihartLifecyclePlan` is a reusable finite
  `boot -> pre-target -> target -> publish-done -> post-barrier -> marker ->
  park` contract.  It validates hart ownership, unique stable labels and a
  nonzero countdown before a provider renders assembly.
- `MultihartSequencePlan` now carries the memory contract, typed hotspot
  objects, lifecycle metadata and a transactional
  `validate_execution_contracts()` check.  Legacy JSON remains readable via
  serde defaults.
- `MultihartScenarioReport` provides machine-readable JSON, Markdown output,
  stable IDs, mutually-exclusive final statuses and invariant checks for
  `catalog_total`, `reported_total`, `silently_omitted` and status totals.
- The Spike plugin exposes `build_asm_with_lifecycle()`.  It rejects a
  mismatched lifecycle before rendering and only replaces the finite countdown;
  target streams, trap resume, per-hart markers and the single `tohost=1`
  owner are untouched.

This slice does not claim PMA, RVWMO, cache-coherence, IPI delivery or timing
correctness.  Those remain explicit platform/model domains in the subsequent
family adapters.  A missing contract is therefore reportable rather than
silently converted into a functional PASS.

## 2026-08-07：进一步增加的有界多 hart 压力族

在不改变已有 pair/hotspot 分母、不把 Spike 交错当成模型 oracle 的前提下，
`main@0110ffcc442b0047b3fa16cb5ea333a923e0be65` 将 typed litmus schema 更新为
`rvwmo-litmus-schema-v4`，增加四个由 instruction-crates 生成、由 fuzz harness 只负责装配和
Spike 终止性检查的场景：

1. **AmoSwapContention**：两个 hart 对同一自然对齐 word 执行 `AMOSWAP.W.AQRL`，随后各自只做一次
   load readback。它专门覆盖 AMOSWAP 的旧值返回和写入路径，不再让 AMOADD/AMOCAS 代表所有 AMO。
2. **AmoLogicalContention**：四个 hart 使用四个不同的普通 AMO opcode
   (`AMOAND.W`、`AMOOR.W`、`AMOXOR.W`、`AMOMAXU.W`) 对同一 word 做一次 RMW，再 readback。目标
   opcode 必须全部保留，不能把失败或能力缺口替换成 AMOADD。
3. **SeqlockSnapshot**：writer 的 sequence/data/sequence 与 reader 的 sequence/data/sequence
   形成有限发布/快照形状。reader 不重试、不等待奇偶值，所有观察值只记录；这样可以增加 store-buffer、
   fence 和读写重叠压力而不把退出性绑定到某一次交错。
4. **AbaCasContention**：一个 writer 产生同地址 A→B→A，第二个 hart 执行原始 `AMOCAS.W.AQRL`，
   第三个 hart 做一次 readback。CAS 成功、失败以及观察值都不是 completion 条件，三个 hart 都独立
   进入 marker/退出。

每个新族都满足同一终止性合同：

- instruction-crates 返回 canonical typed opcode、hart 数和精确 `I`/`Zaamo`/`Zacas` 扩展集合；
- harness 不推断或补齐依赖，不修改寄存器/地址，不把非零 CAS/SC 结果当作成功条件；
- 每个 stream 的 target 数固定且不含无界 branch/jump/wait；外层 ready/done/marker 仍使用有界倒计时；
- Spike 只验证目标退休、marker 到达和 sole-owner `tohost=1`，`Zalasr`/`Ztso` 能力差距保留为明确状态。

对这四个族的 8 个 RV32/RV64 scenario 已使用 Spike 实测：8/8 PASS，58 个全量 v4 litmus scenario
整体为 54 PASS、2 `ASSEMBLER_UNSUPPORTED`（Zalasr）、2 `SPIKE_UNSUPPORTED`（Ztso），无 timeout、
marker 丢失或 normal-exit failure。该结果是执行/退出证据，不是 RVWMO、cache coherence 或原子
linearization 的正确性证明。

## 2026-08-08：dependency、ticket 和 mixed-size 的有界扩展

`main@ce994107fada7fb1b1633116383465b421f2b304` 将 typed litmus schema 更新为
`rvwmo-litmus-schema-v5`，继续由 instruction-crates 负责生成、由 fuzz harness 负责装配和 Spike
终止性验证，新增五个 family：

1. **TicketHandoff**：三个 hart 各分配一次 ticket；一个 hart 一次发布 serving word，两个 hart 只做
   一次读取。没有“等自己的 ticket”循环，避免 ticket lock 把整个测试的退出绑定到交错结果。
2. **MixedSizeAtomicContention**：同址 `AMOADD.W.AQRL` 与 `AMOADD.H.AQRL`，exact set 为
   `I + Zaamo + Zabha + Zicsr`。缺 Zabha 时报告 capability gap，禁止把 halfword target 换成普通
   store 或 word AMO。
3. **AddressDependency**：`load -> andi(value, 0) -> add(base, offset) -> load`。中间地址计算
   仍真实消费前一次 load 的值，但 offset 被严格压为零，因而不会把随机值变成窗口外访问或 fault；
   plan 记录 `Data` 与 `Address` 两种 dependency edge。
4. **ControlDependency**：load 的结果控制 `beq/bne`。branch 的 `. + 8` 只跳过一个没有 target
   label 的 NOP，taken/not-taken 都到达下一个 typed store；branch 不能跳入其他 hart 的 stream、
   marker、timeout 或 `tohost` 路径。plan 单独记录 `Control` dependency edge。
5. **LrScMultiWriter**：一个 victim hart 执行有限 LR/SC，两个 peer 各只写一次（一个 plain store、
   一个 AMO）。SC status 只写入 record-only 结果域，不作为 peer 或 victim 的完成条件。

这五类场景把原计划中“ticket、mixed-size、address/data/control dependency、三 hart reservation
writer”从文字设计提升为可执行 typed generator。它们仍遵循统一生命周期：target 不包含无界等待，
所有外层 poll/retry 有 countdown，缺席 peer 沿有限 fallback 继续，所有 hart 都有独立 marker/exit。

v5 的 34 families × RV32/RV64 共 68 个场景已在 Spike 实跑：64 个 PASS、2 个 Zalasr assembler gap、
2 个 Ztso Spike gap；68/68 marker 到达、0 timeout、0 marker 丢失、0 normal-exit failure。新增五族的
10 个场景全部 PASS。Spike 结果只证明执行和退出，不是 RVWMO、reservation-set 或 mixed-size
linearization correctness oracle。

## 2026-08-08：增加层次化 TreeReduction family

`main@0ae3ab58065facb82a748970ce61adcaeb38c783` 将 schema 更新为
`rvwmo-litmus-schema-v6`，增加四 hart `TreeReduction`：两个 leaf hart 各写一个共享 word，parent
hart 有限地读取两个 word、执行一次加法并重发布到第一个 word，root hart 只读取两个 word 一次。

该 family 专门补充 ring/fan-in/fan-out 之外的层次化数据路径，能够把 leaf→parent→root 的 cache
line、store buffer 和不同 hart 进度差异暴露出来。它没有隐含同步假设：parent 不等待两个 leaf，root
不等待 parent，观察值只记录；所有 target、marker 和 sole-owner exit 仍由统一 bounded lifecycle
负责。由于 parent 的 `add` 和两次 load 都属于 typed target，fuzz harness 不会自行拼接或删除这条
层次路径。

## 2026-08-07：store-forwarding 与 AMO min/max family

`main@7b2b235ebd1b3f3a4dd127effe60aba47391f920` 将 typed litmus schema 更新为
`rvwmo-litmus-schema-v7`，新增两个有界 family。它们不是把已有 AMOADD 样本简单复制一遍，而是
补充两个此前没有独立计数的高价值执行路径：

1. **StoreForwarding**：hart 0 对同一对象执行 `sw -> lw -> sw`，让第二条 load 真实消费本 hart
   刚刚写入的地址；hart 1 对另一个对象执行一次 load，再对第一个对象执行一次 store。转发值和
   对端观察值只记录，不作为完成条件，两个 stream 都直接进入统一 marker/exit。
2. **AmoMinMaxContention**：四个 hart 对同一自然对齐 word 分别执行
   `AMOMIN.W.AQRL`、`AMOMAX.W.AQRL`、`AMOMINU.W.AQRL`、`AMOMAXU.W.AQRL`，随后各自只做一次
   readback。signed/unsigned min/max 的 opcode、结果和比较路径都保留在 typed plan 中，不能在
   assembler 或 Spike 不支持时替换为 AMOADD 或 AMOMAXU。

两族都使用精确 `I + Zicsr` 或 `I + Zaamo + Zicsr` 扩展集合，不在 target 内生成 branch、wait 或
retry loop。RV32/RV64 四个 scenario 均使用同一 bounded lifecycle，通过 GNU assembler 并在 Spike
上达到全部 target、全部 marker 和 sole-owner `tohost=1`：

```text
planned == reported:          74 == 74
silently_omitted:              0
target markers:               74 / 74
normal_exit:                  70
PASS:                         70
ASSEMBLER_UNSUPPORTED:         2  (Zalasr)
SPIKE_UNSUPPORTED:             2  (Ztso)
TIMEOUT_OR_HANG:               0
MARKER_NOT_REACHED:            0
NORMAL_EXIT_FAILED:            0
```

新增的 `StoreForwarding` RV32/RV64 和 `AmoMinMaxContention` RV32/RV64 四个 scenario 全部为
`PASS`。这份证据仍然只说明 typed target 能够退休、marker 可达且 Spike 正常退出；不把某次
interleaving 当作 store-forwarding、AMO linearization 或 RVWMO 正确性的完整证明。

## 2026-08-07：显式 reservation-set alias family

schema v8 继续把 reservation-set 相关的地址关系从普通同地址竞争中分离出来，新增
`LrScReservationAlias` 三 hart family：

- hart 0：`lr.w.aq`、`sc.w.rl`、readback，SC status 只进入 record-only 域；
- hart 1：对第二个自然对齐 word 做一次 plain store；
- hart 2：对第二个自然对齐 word 做一次 `amoadd.w.aqrl`；
- 两个 word 在 typed plan 中明确标为 `SameCacheLine`，renderer 将其放在同一自然对齐 cache-line
  中，但不把第二个对象改成第一个对象，也不假设所有实现的 reservation granule 相同。

该 family 的 exact extension set 为 `I + Zaamo + Zalrsc + Zicsr`。它不要求 SC 必须成功，也不把
某个 peer 必须先写入作为退出条件；无论 reservation granule 或 interleaving 如何变化，所有 target、
marker 和 sole-owner exit 仍沿统一有界 lifecycle 完成。地址拓扑现在作为
`MultihartLitmusPlan.address_topology` 和 scenario JSON 的 typed 字段保存，不能由 fuzz harness
根据 assembly 文本猜测或静默换成 `SameAddress`。

## 2026-08-07：显式 CAS failure domain

schema v9 增加 `CasBothFail`：两个 hart 都对零初始化的共享 word 发出
`amocas.w.aqrl`，但两个 expected value 分别为非零的独立输入，因此失败路径是真实目标，而不是
依靠某一次随机交错“碰巧失败”。CAS 返回的 old value 只记录在 result-only 区域，两个 hart 都直接
进入 marker 和 sole-owner exit；不会因为 CAS 没有 winner 而等待、重试或改变 opcode。

该 family 保留 exact `I + Zaamo + Zacas + Zicsr`，assembler/Spike capability gap 仍然保持在
scenario 分母中。这样 CAS domain 至少区分了 single-winner、ABA、以及 both-fail 三种不同的
执行路径，同时仍然共享统一的有限生命周期。
