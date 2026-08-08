# RISC-V 控制流随机生成与可结束执行审计

本文固定普通 ISA 控制流指令的当前覆盖分母、执行策略和剩余缺口。本文的定向用例用于验证
control-flow family adapter；当前 1377 条指令的全量生成、GNU 汇编、Spike target/marker/exit 证明由
`riscv_fuzz_test` 的 `riscv-catalog-audit` 自动命令独立给出。

## 数据来源与分母

- Unified DB 仓库：`https://github.com/riscv-software-src/riscv-unified-db.git`
- 分支：`main`
- commit：`79922bb4fdf987be018cd3279a0bef1052ca67ad`
- checked-in 指令文件：`assets/riscv_instructions.json`（当前 1377 条）
- 带 `semantics.control_flow` 的记录：18 条

18 条记录按架构形式拆分如下：

| 分类 | 指令 | 数量 |
| --- | --- | ---: |
| 标准条件分支 | `beq/bne/blt/bge/bltu/bgeu` | 6 |
| 压缩条件分支 | `c.beqz/c.bnez` | 2 |
| 直接跳转 | `jal/c.j/c.jal` | 3 |
| 间接跳转 | `jalr/c.jr/c.jalr` | 3 |
| Zcmp 栈返回 | `cm.popret/cm.popretz` | 2 |
| Zcmt 表跳转 | `cm.jt/cm.jalt` | 2 |

`mret/sret/mnret/dret` 和 `wfi/wrs.nto` 不在上述 18 条 metadata 分母中，但同样会改变
控制流或阻碍前进，因此在 fuzz harness 中有独立执行合同和 Spike 回归。

## 审计发现：旧的“线性化”没有真正覆盖重定向

旧随机模型把标准 branch/JAL 固定为 `. + 4`，把压缩 branch/jump 固定为 `. + 2`。
这些目标正好等于顺序下一条 PC；无论条件分支 taken 还是 not-taken，观察到的下一 PC 都相同。
JALR、Zcmp return、Zcmt table jump 和特权返回的 continuation label 也紧邻主指令。

这种做法能够避免程序跑飞，但不能证明 CPU 真的执行了非平凡 PC redirect，也压制了以下 bug：

- branch condition 判断反转或比较符号错误；
- redirect target 加法、对齐或低位清零错误；
- taken path 错误地按 fallthrough 执行；
- JAL/JALR link-address 与 redirect 同时更新时的实现错误；
- compressed PC 增量与 32-bit PC 增量混淆。

## 当前直接控制流胶囊

所有随机生成的直接 PC-relative 指令都必须从显式 continuation topology 域中选择。条件分支以及
`SkipFallthroughSentinel` 直接跳转场景会跳过一个真实的 32-bit fallthrough sentinel，之后重新汇入
顺序主程序；`CallAndReturn` 场景进入单层本地 callee，并通过跳转指令写出的真实 link 返回；
`NestedCallAndReturn` 则用同一个 link 完成 outer call、inner call 覆盖、scratch 恢复和两级返回。
生成器不再接受把目标设为顺序下一条的旧中性 offset。

标准 32-bit branch 和 `SkipFallthroughSentinel` JAL 使用：

```asm
.option push
.option norvc
<branch-or-jal> ..., . + 8
nop                         # 强制为 32-bit fallthrough sentinel
.option pop
<next logical instruction>
```

压缩 branch 和 `SkipFallthroughSentinel` jump 使用：

```asm
.option push
.option rvc
<compressed-control-flow> ..., . + 6
.option norvc
nop                         # 强制为 32-bit fallthrough sentinel
.option pop
<next logical instruction>
```

因此：

- taken branch 和所有 unconditional jump 必须跳过 `nop`；
- not-taken branch 必须执行 `nop`；
- 两条路径都在 `nop` 后面的同一逻辑位置继续；
- `.option push/pop` 保证胶囊不会污染后续汇编器状态；
- 16-bit 与 32-bit 主指令使用不同 offset，不能相互混淆。

手工 decode 后再请求建立序列时，如果 direct control-flow immediate 仍是旧的 `. + 4` 或
`. + 2`，生成器返回错误，而不是静默把它当成有效控制流覆盖。

此外，catalog metadata 现在暴露每条真实指令的 16/32-bit 编码宽度。`riscv_fuzz_test` 的 request
renderer 使用局部 `.option rvc/norvc` 保持 typed instruction 的实际 opcode 宽度，防止启用 C 后
assembler 把标准 `ebreak/addi` 等静默替换为压缩 alias；pseudo/directive 仍服从 capsule 自己的
assembler option 作用域。

### 直接跳转 link 策略

`ControlFlowExecutionConfig.direct_jump_link_scenarios` 显式控制 `jal/c.j/c.jal` 的 link destination：

| 场景 | link destination |
| --- | --- |
| `DiscardLink` | `x0` |
| `ReturnAddressLink` | `x1` |
| `LowestAlternateLink` | 配置范围中最低的 `x2..x31` |
| `HighestAlternateLink` | 配置范围中最高的 `x2..x31` |
| `RandomAlternateLink` | seed 可复现地从配置范围的 `x2..x31` 采样 |

`jal` 的 `xd` 是可写 operand，支持五个场景；`c.j` 的 link 固定为 `x0`，只兼容 discard；RV32
`c.jal` 的 link 固定为 `x1`，只兼容 return-address。可写 `xd` 必须落在调用者配置的整数寄存器范围，
fixed compressed link 则保留架构定义。场景域为空、重复、与 opcode 不兼容或范围内无解都会返回错误，
不会扩大范围或改用另一条跳转。

静态矩阵覆盖 RV32 的 7 个与 RV64 的 6 个合法“opcode × 场景”组合，共 13 个 sequence；除固定
`x0/x1` 外，还精确验证配置范围 `x5..x10` 的最低、最高和随机 alternate link。Spike-only 动态矩阵
保留同样 13 条原始 target 和 13 个唯一 marker，逐条检查 JAL=`PC+4`、C.JAL=`PC+2`、discard 不改变
`x0`、fallthrough sentinel 为零、无异常并正常退出。

### 直接跳转 continuation 拓扑

`ControlFlowExecutionConfig.direct_jump_control_flow_scenarios` 是独立于 link destination 的显式非空域：

| 场景 | 执行拓扑 |
| --- | --- |
| `SkipFallthroughSentinel` | 跳过真实 sentinel 后直接汇入 continuation |
| `CallAndReturn` | 进入本地 callee，由 `JR link` 返回到 return site，再由 `J` 汇入 continuation |
| `NestedCallAndReturn` | outer callee 保存 link，inner call 覆盖同一 link，inner return 后恢复，再完成 outer return |

标准 JAL call/return 胶囊是：

```asm
.option push
.option norvc
jal link, . + 8             # link = PC + 4
j continuation             # return site
callee:
jr link                     # 消费上面的真实 link
continuation:
.option pop
```

RV32 C.JAL 使用同一关系，但 link 固定为 `x1`，主指令为 16-bit，callee 位于 `PC+6`，return site
位于 `PC+2`。return-site `J` 和 callee `JR` 固定以 32-bit 编码，避免 RVC 重写破坏精确偏移。

两层 nested call/return 胶囊是：

```asm
.option push
.option norvc               # RV32 C.JAL 变体在主指令处改用 .option rvc
jal outer_link, . + 8       # C.JAL 时为 c.jal . + 6，outer_link 固定 x1
.option norvc               # C.JAL 后立即恢复 32-bit helper 编码
j continuation              # outer return site
outer_callee:
mv scratch, outer_link      # 保存 outer return address
jal outer_link, . + 12      # 覆盖同一个 link，写入 inner return address
inner_return_site:
mv outer_link, scratch      # 恢复 outer return address
jr outer_link               # outer return
inner_callee:
jr outer_link               # inner return
continuation:
.option pop
```

标准 JAL 的关键 PC 依次为 outer call `P`、outer return site `P+4`、save `P+8`、inner JAL `P+12`、
restore `P+16`、outer JR `P+20`、inner JR `P+24`；RV32 C.JAL 对应 `P/P+2/P+6/P+10/P+14/P+18/P+22`。
inner JAL 固定使用 `+12`，所以执行顺序是
`outer call → save → inner call → inner JR → restore → outer JR → return-site J → continuation`。
除了 outer C.JAL 本身，所有 helper 都固定为 32-bit，offset 不受 assembler alias 改写影响。

`jal` 支持三个 topology；RV32 `c.jal` 也支持三个；没有 link 的 `c.j` 只支持
`SkipFallthroughSentinel`。`CallAndReturn` 与 link 场景联合求可实现域，必须得到非零 link；
`NestedCallAndReturn` 还要求调用者配置范围内存在非零 `scratch != link`。link 与 scratch 的联合
可实现性在 topology 采样前计算，不能先选 nested topology 再随机失败。因此 discard link、无 link 的
`c.j`、只有 link 而没有 scratch 的单寄存器范围、空域、重复项或其他无解组合都直接返回错误，
不改 opcode、不换场景、不扩大寄存器范围。

静态回归覆盖 RV32 的 `JAL × 4` 个非零 link 场景和固定 `C.JAL x1`，以及 RV64 的
`JAL × 4`，共 9 个合法 sequence。Spike-only 动态回归逐项证明主跳转只执行一次，link 精确等于
JAL 的 `PC+4` 或 C.JAL 的 `PC+2`，实际顺序为
`JAL/C.JAL → callee JALR(JR) → return-site J → marker`，所有 marker 无异常且两个 XLEN 均正常退出。
这是单层 call/return dependency chain。

Nested topology 使用相同的 RV32 5 项、RV64 4 项静态矩阵，共 9 个合法 sequence；逐项检查 outer
原始 opcode、非零 link、配置范围内 distinct scratch、inner `JAL same-link,+12`、save/restore 顺序、
两次 `JR same-link`、continuation 引用和 round-trip。负例覆盖 discard、`c.j`、只有 link 无 scratch
以及重复 topology。Spike-only 动态矩阵同样覆盖 9 个实例，逐次证明 outer link 为 `PC+4/PC+2`、
save 写入 scratch、inner JAL 把同一 link 覆盖为 `inner PC+4`、inner JR 回到 restore、restore 恢复
outer link、outer JR 回到 return site、marker 完整、无异常且 RV32/RV64 正常退出。这个证据固定为
两层寄存器保存拓扑；尚不代表任意嵌套深度、ABI stack frame 或 return-address spill/reload。

## 条件分支结果策略

`RandomConfig.control_flow_execution_config.conditional_branch_taken_probability` 显式控制
taken/not-taken 比例，必须是有限的 `[0, 1]` 值。另一个显式非空域
`conditional_branch_operand_scenarios` 控制 source 数值关系：

| 场景 | XLEN-wide source 关系 |
| --- | --- |
| `SmallConstants` | `0/1/-1`，保留原来的小值基础场景 |
| `SignedExtremes` | `INT_MIN/INT_MAX`，覆盖符号位相反和 signed 极值 |
| `UnsignedExtremes` | `0/UINT_MAX`，signed 与 unsigned 顺序相反 |
| `AlternatingBits` | `0xaaaa.../0x5555...`，覆盖密集交替位与相反最高位 |
| `RandomHighEntropy` | seed 可复现的 XLEN-wide 随机值，保持高熵同时精确排列结果 |

对 `beq/bne`，生成器根据 requested outcome 选择相等或不相等 pair；对
`blt/bge/bltu/bgeu`，按 signed/unsigned 比较解释同一 bit pattern，并在需要时交换 pair；对
`c.beqz/c.bnez`，zero 一侧固定为零，非零一侧来自所选场景。场景选择发生在 target 执行胶囊构造
阶段，不会把不满足 outcome 的值当成普通随机 fallback。场景域为空或存在重复项时返回错误。

标准双源分支要求配置范围内至少有两个不同的可写整数寄存器；压缩分支要求至少有一个
`x8..x15` 可写寄存器。缺少寄存器资源时直接返回生成错误，不把 `x0` 当成可写寄存器，
也不自动扩大调用者配置的寄存器范围。

静态回归逐一构造 RV32/RV64 × 5 场景 × taken/not-taken × 8 条条件分支，共 160 个精确组合，
按当前 XLEN 重新计算 signed/unsigned architectural result，并固定四个 directed 场景的真实 bit
fingerprint。空域、重复域和不可用寄存器均有负例。

### 条件分支 target shape

`conditional_branch_control_flow_scenarios` 把目标方向与 operand 数值关系分开：

- `ForwardOutcome`：使用前述 `+8/+6` capsule，并由 taken probability 选择 taken/not-taken；
- `BackwardRedirectOnce`：强制构造满足当前 opcode 的 taken operand，把原始 branch immediate 改为
  `-4`，从主指令 PC 跳到 `PC-4` 的 backward trampoline，再由 trampoline 前跳到共同 continuation；
- `BackwardLoopCounted`：强制构造 taken operand，把原始 branch immediate 改为 `-12`，通过独立、
  不与 branch source alias 的显式 counter 重复执行原始 branch，再由 counter helper 退出；
- `BackwardLoopOperandExit`：前 N-1 次执行 taken 原始 branch，最后修改原始 source relationship，
  由同一个原始 opcode 的 not-taken 结果直接结束循环。

普通 `RandomConfig` 默认只启用 `ForwardOutcome` 与 `BackwardRedirectOnce`。两者都是无环的局部
reconvergence capsule；两个 loop topology 继续保留给显式 directed sweep，但不会混入默认长随机程序。

backward capsule 先在 `.option norvc` 下放置两个固定 32-bit trampoline jump，因此标准和压缩 branch
都能精确使用 `-4`。压缩主指令只在自己的局部作用域重新打开 RVC。正确路径不会执行主指令后的
fallthrough sentinel；如果 CPU 错误地把 branch 当作 not-taken，仍会汇入 continuation，但 trace 会
暴露 sentinel。空 target-shape 域或重复项直接报错，不回退到 forward。

静态矩阵覆盖 RV32/RV64 × 8 个条件 branch opcode 的 16 条 negative-offset sequence，检查 typed
offset mutation、两条 trampoline jump、三个 label 的引用关系、sentinel 和 round-trip。Spike-only
回归进一步逐条证明原始 branch 的下一条已执行指令位于 `branch PC-4`、该指令确为 backward
trampoline `j`，随后 16 个 marker 全部执行、sentinel 为零、无异常且正常退出。这个场景是一次真实
backward redirect，与下面的多次迭代 loop 是两个独立场景。

### 显式计数的多次 backward loop

`BackwardLoopCounted` 使用
`conditional_branch_loop_iteration_count_range` 选择 inclusive iteration count。合法范围必须完全位于
`2..=256`；低于 2、反向范围或超过上限都直接报错，不截断或重采样到另一个场景。标准双源 branch
除两个 source 外还需要第三个配置内非零 counter；压缩 branch 也需要一个与 `x8..x15` source 不同的
配置内 counter。无独立寄存器时返回错误，不 alias source，也不扩大调用者寄存器范围。

固定布局为：

```asm
.option push
.option norvc
li counter, N
j main
back:
addi counter, counter, -1
bnez counter, main
j continuation
main:
<original branch> ..., . + -12
nop                         # 原始 branch 错误 not-taken 才会执行
continuation:
.option pop
```

`back` 到 `main` 之间的 `ADDI/BNE/J` 固定为三个 32-bit helper，因此标准和压缩原始 branch 都精确使用
`-12`。压缩 branch 只在主指令自己的局部范围打开 RVC。原始 branch 执行 N 次且每次都应 taken；第 N
次到达 `back` 后 counter 从 1 减为 0，helper `BNEZ` not-taken，随后 `J` 跳过原始 branch 与 sentinel，
进入 continuation。`conditional_branch_taken_probability` 不覆盖这个显式 topology。

静态矩阵覆盖 RV32/RV64 × 8 个条件 branch opcode 的 16 条 sequence，以 N=4 检查原始 opcode、typed
`-12` offset、counter/source 分离、counter 初始化、decrement、helper label/jump 引用、sentinel 和
round-trip；负例覆盖非法 count range 以及标准/压缩 branch 没有独立 counter 的配置。

Spike-only 动态矩阵给每个 XLEN 的 8 条 branch 依次配置 2、3、4、5 次并重复一轮，所以每个 XLEN
共有 28 次、两个 XLEN 共 56 次原始 negative-offset branch retirement。回归从同一次运行保存的原始
Spike commit log 逐次证明 `branch PC → PC-12 ADDI → PC-8 BNEZ`，counter 精确按 N-1 到 0 递减；
非末次回到原始 branch，末次进入 `PC-4 J` 和唯一 marker。16 个 loop 均为零 sentinel、无异常并正常
退出。框架的汇总输出按静态 PC 合并重复 retirement，因此动态次数必须以原始 Spike commit log 为准，
不能把一个汇总 row 错当成一次执行。

### 由原始 branch operand 结束的 loop

`BackwardLoopOperandExit` 复用同一显式 iteration range，但 counter 初始化为 `N-1`。固定结构是：

```asm
.option push
.option norvc
li counter, N-1
j main
back:
addi counter, counter, -1
bnez counter, main
<mutate original branch source relation to not-taken>
main:
<original branch> ..., . + -12/-16
j continuation             # 只有最终 not-taken 才执行
nop                        # exit J 错误时才执行
continuation:
.option pop
```

前 N-1 次原始 branch 都 taken 并跳到 `back`。counter 非零时 helper `BNEZ` 直接回到 main，不修改
原始 source；counter 变为 0 时才执行一次关系变异，然后再次执行原始 branch。最终循环退出必须来自
原始 branch 自身 not-taken，而不是 helper 绕过原始指令。

对五种既有 operand scenario，标准分支保留所选初始 taken bit pattern；压缩零比较仍服从其固定的
zero/nonzero 关系。最终使用以下精确转换：

| 原始 opcode | 最终 not-taken 转换 |
| --- | --- |
| `BEQ/C.BEQZ` | `xs1 += 1`，从 equal/zero 变成 unequal/nonzero |
| `BNE` | `xs1 = xs2` |
| `BLT/BLTU` | `xs1 = xs2`，从 less 变成 equal |
| `BGE/BGEU` | 通常先令 `xs1 = xs2`，再令 `xs2 += 1`；上界特例改为 `xs1 -= 1` |
| `C.BNEZ` | `xs1 = x0` |

变异 helper 全部固定为 32-bit，因此一条 helper 时原始 branch offset 为 `-12`，两条 helper 时为
`-16`。生成时还会按当前 XLEN 重新计算最终关系；如果构造结果仍 taken，会直接返回内部合同错误，
不会发出可能不终止的 sequence。counter 继续要求与 branch source 分离，缺寄存器或非法 iteration
range 直接报错。

静态矩阵覆盖 `2 XLEN × 5 operand scenarios × 8 opcodes = 80` 个 sequence，逐项验证初始关系 taken、
最终关系 not-taken、变异 helper、counter/source 分离、`-12/-16` typed offset、exit jump、sentinel 和
round-trip。Spike-only 动态矩阵覆盖两个 XLEN 的 16 个 loop，迭代次数同样为每 XLEN
`2/3/4/5/2/3/4/5`，共 56 次原始 branch retirement；五种 operand scenario 在每个 XLEN 的 opcode
集合中轮换。原始 Spike commit log 逐项证明前 N-1 次 branch 后下一 PC 是 backward helper，最后一次
branch 后下一 PC 是顺序 exit `J`，再到唯一 marker；所有 loop 均为零 sentinel、无异常并正常退出。

## 当前间接、返回和表跳转胶囊

所有通过寄存器、保存的返回地址、CSR 或 JVT 取得目标的指令采用同一条可观察不变量：

```asm
<prepare exact continuation address>
<original PC-changing instruction>
nop                         # 错误 fallthrough 才会执行
<continuation-label>:
<restore state if required>
<next logical instruction>
```

适用范围包括：

- `jalr/c.jr/c.jalr`：catalog 分别记录可写/fixed link destination 与 target operand，目标寄存器装入
  continuation label，并按显式关系策略分配 target/link；
- `cm.popret/cm.popretz`：构造对齐栈帧，把 continuation 地址写入真实 saved-`ra` slot；
- `cm.jt/cm.jalt`：在显式 writable-JVT 合同下安装所选表项，跳转后恢复 JVT；
- `mret/sret/mnret`：保存相关 CSR，构造目标 privilege/RNMI 状态，返回后恢复；
- `dret`：只在显式 external Debug controller 合同下进入 Debug Mode 并从 `dpc` 返回。

目标 label 放在 sentinel 之后，所以正确实现不会执行 sentinel；即使错误实现 fall through，程序仍会
继续到同一 continuation，而 Spike 回归会通过 sentinel trace 把错误路径识别出来。

### 间接跳转 target/link 关系

`ControlFlowExecutionConfig.indirect_jump_register_scenarios` 是一个显式非空场景域：

| 场景 | 寄存器关系 | 可用 opcode |
| --- | --- | --- |
| `DiscardLinkDistinctTarget` | link=`x0`，target 非零且不同 | `jalr/c.jr` |
| `ReturnAddressLinkDistinctTarget` | link=`x1`，target 非零且不同 | `jalr/c.jalr` |
| `AlternateLinkDistinctTarget` | link 为配置范围内非零且非 `x1` 的寄存器，target 与其不同 | `jalr` |
| `LinkAliasesTarget` | 同一个非零寄存器同时作为旧 target source 和 link destination | `jalr/c.jalr` |

`jalr` 的 `xd/xs1` 都是可写 operand；`c.jr` 的 link 固定为 `x0`；`c.jalr` 的 link 固定为
`x1`。生成器先按 opcode 和调用者给出的整数寄存器范围求场景的精确可实现域，再从可实现场景中
采样。如果配置场景为空、有重复项、全部与 opcode 不兼容，或目标/link 关系在寄存器范围内无解，
生成直接返回错误；不会扩大寄存器范围、改 opcode 或换成未配置的关系。

alias 场景保留真实 `rd == rs1`：跳转必须读取写回前的旧 target 地址，而执行后同一寄存器必须变成
architectural link。静态矩阵覆盖 RV32/RV64 各 7 个合法“opcode × 场景”组合，共 14 个 sequence，
并检查真实 target/link 编号、label load、fallthrough sentinel、continuation label 和 asm round-trip。
负例覆盖空域、重复域、opcode 不兼容和寄存器范围无解。

### 普通间接跳转的封闭局部 topology

`indirect_jump_control_flow_scenarios` 把 target/link 寄存器关系与执行结果分开：

| 场景 | 行为 |
| --- | --- |
| `LocalContinuation` | 把本地可执行 label 装入 target，正常重定向并跳过 sentinel |
| `LocalBackwardTrampoline` | target 指向原始指令之前的本地 trampoline；trampoline 只执行一次并前跳到唯一 continuation，不形成环 |
| `LocalContinuationWithClearedLowBit` | 在本地 label 地址上加一，再由 JALR/C.JR/C.JALR 的架构 bit-zero clearing 精确落回该 label，不触发异常 |

这三个 normal topology 都不访问 trap CSR、不安装 handler，也不依赖异常跳过。它们与
`InstructionFetchFaultConfig.scenarios` 互斥；默认 normal random domain 同时覆盖三个本地 topology。

### 显式 intentional instruction-fetch fault

`InstructionAccessFaultAndResume` 已移到独立的
`InstructionFetchFaultConfig.scenarios`。要运行它，调用者必须清空 normal
`indirect_jump_control_flow_scenarios`，再显式选择 fault scenario；normal 与 fault 两个域同时非空会在
配置校验阶段失败。

fault topology 不从普通 memory range 猜测“可能不可执行”的地址。调用者必须显式提供
`InstructionFetchFaultConfig`：M-mode/Zicsr trap-state 访问能力、偶数且适合当前 XLEN 的
`inaccessible_target_address`。私有胶囊从普通可比较整数域临时租用 7 个非零寄存器，自动排除
record-only 结果区和目标的 live operands。缺任一合同、奇数 JALR target、RV32 地址溢出、临时寄存器不足、空或重复 fault scenario
域都直接报错；不会清掉 bit 0 后假装使用了原地址，不会扩大寄存器范围，也不会回退 local topology。

胶囊在执行原始 JALR/C.JR/C.JALR 前原子关闭 MIE，保存 `mstatus/mtvec/mepc/mcause/mtval`，安装
4-byte 对齐的私有 direct-mode `mtvec`，然后把认证 target 装入原始 target register。私有 handler
只接受 `mcause=1` 的 instruction access fault；预期异常把 `mepc` 写成显式 continuation 后 `mret`。
包括 instruction page fault 在内的其他 cause 会先恢复原 `mtvec`，再跳到原同步异常 handler base，
而不是被本胶囊误吞。continuation 依次恢复五个 trap-state CSR，最后恢复完整 `mstatus`。

主指令后的真实 sentinel 与 forward `J continuation` 只为检测“CPU 没有产生应有 fault”的错误路径；
正确 fault path 由 handler 直接到 continuation，不执行它们。静态矩阵对 RV32/RV64 各 7 个合法
register relationship，共 14 个 sequence，检查原始 opcode、target=显式地址、7 个作用域租用寄存器、私有
handler cause 分流、`mtvec` 对齐、CSR 保存/恢复、sentinel、compressed option scope 和 round-trip。

## 当前真实执行证据

正常结束与退出证明只使用 Spike。`riscv_fuzz_test` 的回归覆盖：

- RV32/RV64 六种标准条件分支，分别强制 taken 和 not-taken；
- RV32/RV64 两种压缩条件分支，分别强制 taken 和 not-taken；
- 上述 8 条条件分支的 5 种 operand scenario 全部在两个 XLEN 下执行，共 160 个原始 branch target；
- RV32/RV64 的 8 条条件分支各执行一次 `-4` backward redirect，共 16 条负偏移 target；
- RV32/RV64 的 8 条条件分支各执行一个 2..5 次的显式 counted backward loop，共 16 个 loop、56 次
  原始 `-12` branch retirement；
- RV32/RV64 的 8 条条件分支各执行一个 operand-exit loop，共 16 个 loop、56 次原始 branch
  retirement，并证明每条 branch 最后一次从 taken 转为 not-taken；
- `jal/c.j/c.jal`、`jalr/c.jr/c.jalr`；
- 直接跳转 link 矩阵在 RV32 执行 7 个、RV64 执行 6 个合法场景，精确验证 `PC+4/PC+2` link；
- 直接跳转 call/return 矩阵在 RV32 执行 5 个、RV64 执行 4 个合法场景，证明 9 条 link 都被真实
  callee return 消费，并经 return-site jump 到达唯一 marker；
- RV32/RV64 各 7 个合法间接跳转场景：14 条原始 target 和 14 个唯一 continuation marker 均执行；
- 所有非 discard link 在 Spike commit trace 中精确等于 JALR 的 `PC+4` 或 C.JALR 的 `PC+2`；
- target/link alias 场景既到达旧 target 指向的 continuation，又在跳转后写回精确 link；
- instruction-access-fault topology 在两个 XLEN 各执行 7 个合法间接跳转实例；原始 opcode 全部退休，
  非 discard link 仍精确写入 `PC+4/PC+2`，原始 Spike log 精确出现 14 个
  `trap_instruction_access_fault` 且 EPC 等于 14 个显式偶数 target，所有 continuation marker 执行，
  sentinel 为零并正常退出；
- `cm.popret/cm.popretz`；
- `cm.jt/cm.jalt`；
- RV32/RV64 的 `mret/sret/mnret/dret` 及受控 wait 胶囊；
- 每批原始 PC-changing 指令、后续唯一 marker 和最终正常退出；
- taken/unconditional/return/table-jump 路径不执行 fallthrough sentinel；
- not-taken 条件分支精确执行八个 sentinel。
- 五种场景的 not-taken 批次在每个 XLEN 精确执行 40 个 sentinel，taken 批次不执行 sentinel。
- 间接跳转场景的 fallthrough sentinel 执行数为 0，且两个 XLEN 都正常退出。

对应测试入口是：

```text
spike_conditional_branch_operand_scenarios_preserve_outcomes_and_normal_exit
spike_backward_branch_redirects_execute_negative_offsets_and_normal_exit
spike_counted_backward_branch_loops_execute_exact_iterations_and_normal_exit
spike_operand_exit_backward_loops_transition_branches_and_normal_exit
spike_direct_jump_link_scenarios_preserve_links_redirects_and_normal_exit
spike_direct_jump_call_and_return_consumes_links_and_reaches_normal_exit
spike_indirect_jump_register_scenarios_preserve_links_redirects_and_normal_exit
spike_indirect_instruction_access_faults_resume_at_explicit_continuations
spike_nontrivial_direct_and_indirect_control_flow_reconverges_on_rv32_and_rv64
spike_zcmp_stack_returns_reach_the_following_instruction
spike_zcmt_table_jumps_reach_their_local_continuations
spike_privileged_returns_and_bounded_waits_reach_following_instructions
spike_rv32_mnret_and_bounded_waits_reach_following_instructions
spike_dret_executes_in_debug_mode_and_reaches_following_instructions
```

## 尚未完成的控制流与异常工作

本批证明了上述有限控制流胶囊，但总体控制流/异常目标仍未完成：

- 还缺嵌套 loop、跨多条原始 branch 的复杂退出条件、任意深度 call chain，以及 ABI stack frame
  形式的 return-address spill/reload；当前已有单层和固定两层寄存器保存拓扑，但不能外推为这些场景；
- `riscv_fuzz_test` 的 Spike handler 已在 illegal-instruction `mtval=0` 时回读 faulting halfword，
  并按 16/32/48/64/80+ 前缀计算精确边界，同时保存 `t0..t6`；
- JALR/C.JR/C.JALR 的 M-mode instruction access fault 已由生成端私有 handler 和显式 continuation
  恢复；instruction page fault、S/HS/VS translation context、direct branch/jump 选择不可取指 target，
  以及普通全局 handler 没有 capsule metadata 时仍不能依赖 `mepc += 2` 猜测恢复；
- trap handler 对 execute-only text、浮点/向量状态和嵌套 trap 的保存策略仍需单独审计；
- CLIC/AIA/Hypervisor/VS-level trap 和 delegation 路径尚无全量 capsule；
- 需要把“合法无异常执行”和“故意异常后精确恢复”分成不同 scenario 与验收证据。

因此，本文件不能作为整个随机生成目标已经完成的声明。
