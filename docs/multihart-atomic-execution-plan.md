# 多 hart、原子与内存顺序自动验证计划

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
   class；现在统一标为 `NonTemporalHint`。它们的目标是“紧邻的下一条显式访存指令”，所以 adapter
   必须把 hint 与 target 作为不可拆散的两指令 capsule，而不是把 NTL 当作独立 cache operation。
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
