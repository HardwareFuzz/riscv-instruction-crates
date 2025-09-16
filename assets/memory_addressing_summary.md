# RISC-V 指令中的基址/偏移占位符汇总

生成自 `assets/riscv_instructions.json`（2025-08-12）

本文仅关注具备“基址 (base) 与/或 偏移 (offset)”语法的指令格式；其它不涉及地址计算的指令不在此列。

---

## 占位符术语

- 基址（base）占位符：`{xs1}`、`{rs1}`、`sp`（字面量）
- 偏移（offset）占位符：`{imm}`（有符号）、`{uimm}`（无符号）、`{offset}`（命名等价于有符号偏移）
- 仅基址：格式为 `({xs1})` 或固定常量 `0({xs1})`，无随机偏移占位符

备注：个别非内存指令（如 `jalr`）也使用“基址+偏移”的格式，但并不访问内存，这里仍保留以体现占位符使用情况。

---

## 标准整数 Load/Store（基址+偏移）

- Load（偏移占位符为 `{imm}` 或 `{offset}`）：
  - `lb {xd}, {imm}({xs1})`
  - `lbu {xd}, {imm}({xs1})`
  - `lh {xd}, {imm}({xs1})`
  - `lhu {xd}, {imm}({xs1})`
  - `lw {xd}, {imm}({xs1})`
  - `lwu {xd}, {imm}({xs1})`
  - `ld {xd}, {imm}({xs1})`
  - `ld {rd}, {offset}({rs1})`（使用 `{rs1}` 作为基址，占位符名为 `{offset}`）

- Store（偏移占位符为 `{imm}` 或 `{offset}`）：
  - `sb {xs2}, {imm}({xs1})`
  - `sh {xs2}, {imm}({xs1})`
  - `sw {xs2}, {imm}({xs1})`
  - `sd {xs2}, {imm}({xs1})`
  - `sd {xs2}, {offset}({xs1})`（占位符名为 `{offset}`）

- 其它使用同样语法但非内存访问：
  - `jalr {xd}, {imm}({xs1})`

基址占位符：主要为 `{xs1}`，个别为 `{rs1}`；偏移占位符：`{imm}` 或 `{offset}`。

---

## 浮点 Load/Store（基址+偏移）

- Load：
  - `flq {fd}, {imm}({xs1})`
  - `flw {fd}, {imm}({xs1})`
  - `flh {fd}, {imm}({xs1})`
  - `fld {fd}, {imm}({xs1})`

- Store：
  - `fsq {fs2}, {imm}({xs1})`
  - `fsw {fs2}, {imm}({xs1})`
  - `fsh {fs2}, {imm}({xs1})`
  - `fsd {fs2}, {imm}({xs1})`

基址占位符：`{xs1}`；偏移占位符：`{imm}`。

---

## 压缩指令 C（寄存器基址，基址+偏移）

- 整数/存储：
  - `c.lw {xd}, {uimm}({xs1})`
  - `c.ld {xd}, {uimm}({xs1})`
  - `c.sw {xs2}, {uimm}({xs1})`
  - `c.sd {xs2}, {uimm}({xs1})`
  - `c.lbu {xd}, {uimm}({xs1})`
  - `c.sb {xs2}, {uimm}({xs1})`

- 浮点：
  - `c.flw {fd}, {uimm}({xs1})`
  - `c.fsw {fs2}, {uimm}({xs1})`
  - `c.fld {fd}, {uimm}({xs1})`
  - `c.fsd {fs2}, {uimm}({xs1})`

基址占位符：`{xs1}`；偏移占位符：`{uimm}`。

---

## 压缩指令 C（栈指针基址，基址+偏移）

- 整数/存储：
  - `c.lwsp {xd}, {uimm}(sp)`
  - `c.ldsp {xd}, {uimm}(sp)`
  - `c.swsp {xs2}, {uimm}(sp)`
  - `c.sdsp {xs2}, {uimm}(sp)`

- 浮点：
  - `c.flwsp {fd}, {uimm}(sp)`
  - `c.fswsp {fs2}, {uimm}(sp)`
  - `c.fldsp {fd}, {uimm}(sp)`
  - `c.fsdsp {fs2}, {uimm}(sp)`

基址：`sp`（字面量）；偏移占位符：`{uimm}`。

---

## 仅基址或固定常量偏移（无偏移占位符）

这些格式没有可配置的偏移占位符，常见为 `({xs1})` 或固定 `0({xs1})`：

- 原子/内存序变体（A 扩展样式）：
  - `lb.aq {xd}, ({xs1})`, `lh.aq {xd}, ({xs1})`, `lw.aq {xd}, ({xs1})`, `ld.aq {xd}, ({xs1})`
  - `sb.rl {xs2}, ({xs1})`, `sh.rl {xs2}, ({xs1})`, `sw.rl {xs2}, ({xs1})`, `sd.rl {xs2}, ({xs1})`

- Hypervisor 访存（固定 0 偏移）：
  - `hlv.d {xd}, 0({xs1})`, `hlv.h {xd}, 0({xs1})`, `hlv.w {xd}, 0({xs1})`, `hlvx.wu {xd}, 0({xs1})`,
    `hlv.bu {xd}, 0({xs1})`, `hlv.b {xd}, 0({xs1})`, `hlv.hu {xd}, 0({xs1})`, `hlv.wu {xd}, 0({xs1})`, `hlvx.hu {xd}, 0({xs1})`
  - `hsv.b {xs2}, 0({xs1})`, `hsv.h {xs2}, 0({xs1})`, `hsv.w {xs2}, 0({xs1})`, `hsv.d {xs2}, 0({xs1})`

- 缓存块操作：
  - `cbo.zero ({xs1})`, `cbo.clean ({xs1})`, `cbo.flush ({xs1})`, `cbo.inval ({xs1})`

- 向量访存（Unit-stride/重排/寄存器重访等，无立即偏移占位符）：
  - Unit/Mask：`vlm.v {vd}, ({xs1})`, `vsm.v {vs3}, ({xs1})`
  - 重排加载：`vl1re8.v/16.v/32.v/64.v {vd}, ({xs1})`, `vl2re8.v/16.v/32.v/64.v {vd}, ({xs1})`, `vl4re8.v/16.v/32.v/64.v {vd}, ({xs1})`, `vl8re8.v/16.v/32.v/64.v {vd}, ({xs1})`
  - 寄存器重访存储（固定 0 偏移）：`vs1r.v/2r.v/4r.v/8r.v {vs3}, 0({xs1})`

基址占位符：`{xs1}`；偏移：无占位符（或恒为 0）。

---

## 速查映射（按占位符）

- 基址占位符 -> 相关指令示例：
  - `{xs1}`：绝大多数基址型格式（整数/浮点/压缩/向量/原子/Hypervisor/缓存）
  - `{rs1}`：少量（如 `ld {rd}, {offset}({rs1})` 变体）
  - `sp`：压缩 SP 变体（`c.*sp` 系列）

- 偏移占位符 -> 相关指令示例：
  - `{imm}`：标准整数/浮点的基址+偏移格式（`lb`/`lw`/`ld`/`sb`/`sw`/`sd` 等），以及 `jalr`
  - `{uimm}`：压缩 `c.*`（含寄存器基址与 `sp` 基址）
  - `{offset}`：个别命名（如 `ld {rd}, {offset}({rs1})`, `sd {xs2}, {offset}({xs1})`）

---

## 说明

- 本清单基于 JSON 中 `assembly_syntax.Format` 字段正则搜索与核对，覆盖“{imm|uimm|offset}({xs1|rs1})”与“{uimm}(sp)”以及“({xs1})/0({xs1})”形式。
- 若后续需要将“偏移”的随机范围独立可配置，可据此仅针对含 `{imm}`/`{uimm}`/`{offset}` 的偏移占位符进行处理；“仅基址/固定 0 偏移”的指令则不参与偏移随机化。
