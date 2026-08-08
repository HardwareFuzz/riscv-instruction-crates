# riscv-unified-db 数据源

本仓库当前生成资源固定使用以下上游版本：

- 仓库：`https://github.com/riscv-software-src/riscv-unified-db.git`
- 分支：`main`
- commit：`79922bb4fdf987be018cd3279a0bef1052ca67ad`
- 上游提交时间：`2026-08-07T20:45:54+00:00`
- 上游提交标题：`chore(deps): update actions/setup-java action to v5.7.0 (#2443)`
- 生成 catalog：`1377` 条指令、`170` 个扩展、`587` 条访存指令、`396` 条 CSR

相对历史 `2182be2` 基线，当前资源同步了 Unified DB 后续的指令、扩展归属、依赖和 CSR 元数据；其中
`Zvabd 0.7.0` 的 `vabd.vv/vabdu.vv/vabs.v/vwabda.vv/vwabdau.vv` 五条指令以及
`Zvabd -> Zve32x` 依赖都已进入 checked-in 模型。GNU assembler 或 Spike 暂时不支持某条冻结指令时，
执行审计会保留它并报告明确的 capability 状态，不会从 catalog 分母中删除。

本次从 `e909b6c9` 前移到 `79922bb4` 的上游差异仅涉及 Unified DB 自身的 CI/依赖配置；重新生成后
指令、扩展关系与 CSR 内容均未发生语义变化，catalog 分母继续保持 1377/170/587/396。生成资源的
`source.commit` 已更新，以便精确记录实际使用的上游 HEAD。

`2182be2` 以及更早的 `f86f4e5` 报告仍保留在仓库中作为历史审计记录；它们的 1356/167 分母不能
冒充当前 1377/170 catalog。由于本次上游增量没有改变生成语义，最近一次兼容的完整 Spike 结果仍见
fuzz 仓库的 `docs/catalog-audit-latest-e909b6c9.md`；新的 source identity 会在 fuzz 仓库同步后写入
下一份报告。

机器可读的同一份来源信息位于
[`assets/riscv_extensions.json`](../assets/riscv_extensions.json) 的 `source` 字段中。
parser 每次生成扩展模型时都会从 Unified DB Git checkout 读取 remote、当前分支和
HEAD commit；如果输入不是可追踪 commit 的 Git checkout，生成会直接失败，避免出现
“资源已更新但不知道来自哪个上游版本”的情况。

刷新方式：

```bash
git -C assets/riscv-unified-db fetch origin main
git -C assets/riscv-unified-db switch main
git -C assets/riscv-unified-db pull --ff-only origin main
CARGO_INCREMENTAL=0 cargo run -p riscv-instruction-parser -- assets/riscv-unified-db
CARGO_INCREMENTAL=0 cargo test --workspace --all-targets
```

`assets/riscv-unified-db/` 是本地上游 checkout，不进入本仓库版本控制；需要提交的是生成
后的 `assets/riscv_instructions.json`、`assets/riscv_extensions.json`、`assets/riscv_csrs.json` 和详细报告。
