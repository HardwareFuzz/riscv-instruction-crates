# riscv-unified-db 数据源

本仓库当前生成资源固定使用以下上游版本：

- 仓库：`https://github.com/riscv-software-src/riscv-unified-db.git`
- 分支：`main`
- commit：`76686afd04c590a4431a2cbe11175f099997070a`
- 上游提交时间：`2026-07-26T18:14:55+00:00`
- 上游提交标题：`fix(csr): correct wrong INH alias name in mhpmcounterN description (#2029)`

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
cargo run -p riscv-instruction-parser -- assets/riscv-unified-db
cargo test --workspace --all-targets
```

`assets/riscv-unified-db/` 是本地上游 checkout，不进入本仓库版本控制；需要提交的是生成
后的 `assets/riscv_instructions.json`、`assets/riscv_extensions.json` 和详细报告。
