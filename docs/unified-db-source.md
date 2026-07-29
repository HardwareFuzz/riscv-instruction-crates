# riscv-unified-db 数据源

本仓库当前生成资源固定使用以下上游版本：

- 仓库：`https://github.com/riscv-software-src/riscv-unified-db.git`
- 分支：`main`
- commit：`2182be2a1f1f9eb91d100e9848089084ce91e24f`
- 上游提交时间：`2026-07-29T03:39:58+00:00`
- 上游提交标题：`chore(deps): update dependency pytest to v9.1.1 (#2208)`
- 生成 catalog：`1356` 条指令、`167` 个扩展、`568` 条访存指令

相对上一基线，本次新增 `Zvabd 0.7.0` 及
`vabd.vv/vabdu.vv/vabs.v/vwabda.vv/vwabdau.vv` 五条指令。`Zvabd -> Zve32x` 已进入
checked-in 扩展依赖模型。GNU assembler 或 Spike 暂时不支持这些冻结指令时，执行审计会保留它们并
报告明确的 capability 状态，不会从 catalog 分母中删除。

2026-07-29 最终交付前再次 fetch `origin/main`，上游已前进到
`857074bcf25b1f49ccb6e51d6109fe3b8e19bbb2`。`2182be2..857074b` 只修改 `.default-gems` 和
`Gemfile.lock` 中的 Bundler 版本，没有修改 `spec/std/isa`、schema 或其他 parser 输入。因此本轮
1356 条执行报告继续固定在实际生成并完整验证过的 `2182be2`；`857074b` 作为已检查、无 catalog
增量的上游状态记录，不冒充本轮执行过的 source commit。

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
后的 `assets/riscv_instructions.json`、`assets/riscv_extensions.json` 和详细报告。
