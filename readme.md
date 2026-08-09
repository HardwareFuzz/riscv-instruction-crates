# RISC-V Instruction Crates

基于 RISC-V Unified Database 自动生成的强类型 Rust 指令模型，覆盖 RV32/RV64 指令构造、汇编文本往返、约束随机生成、执行序列、扩展依赖、运行时操作数反射和多 hart 场景规划。

本仓库已经全面使用 Cargo/rustdoc 维护技术文档。除本入口文件外，不再维护独立 Markdown 手册；类型、函数、示例、设计约束和模块关系均以源码中的 rustdoc 为准。

## 查看完整文档

在仓库根目录运行：

```bash
cargo doc --workspace --no-deps --open
```

该命令会生成并打开六个 crate 的完整文档：

- `riscv-instruction`：面向用户的生成指令 API、批量生成、扩展校验、catalog audit 和多 hart 规划。
- `riscv-instruction-types`：寄存器、立即数、CSR、配置、伪指令、序列和运行时合同。
- `riscv-instruction-schema`：parser 与 codegen 共用的规范化语义模型。
- `riscv-instruction-parser`：Unified DB YAML 到可复现 JSON 资产的解析和修复流程。
- `riscv-instruction-macros`：指令结构、枚举和 trait 实现的过程宏生成逻辑。
- `riscv-instruction-scanner`：catalog 导出、mnemonic 查询和项目扫描工具。

配置使用请从 `riscv_instruction_types::config` 模块和 `RandomConfig` 类型页开始；批量生成流程查看 `riscv_instruction::GenerationPlan`，多 hart 流程查看 `riscv_instruction::multihart`。

只查看主库：

```bash
cargo doc -p riscv-instruction --no-deps --open
```

## 安装

```toml
[dependencies]
riscv-instruction = { git = "https://github.com/canxin121/riscv-instruction-crates" }
```

当前公共模型按 ISA base 完全分离，顶层为 `RiscvInstruction::RV32`、`RiscvInstruction::RV64` 和 `RiscvInstruction::Pseudo`；不存在 merged/shared 指令视图。

可运行示例：

```bash
cargo run -p riscv-instruction --example separated_basics
cargo run -p riscv-instruction --example separated_plan_generation
cargo run -p riscv-instruction --example serialization_demo
```

## 刷新 Unified DB 数据

将上游 checkout 放在 `assets/riscv-unified-db` 后运行：

```bash
cargo run -p riscv-instruction-parser -- assets/riscv-unified-db assets
```

需要提交的生成资产是：

- `assets/riscv_instructions.json`
- `assets/riscv_extensions.json`
- `assets/riscv_csrs.json`

来源仓库、分支和精确 commit 保存在生成 JSON 的 `source` 字段中。

## 验证

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo test --workspace --all-targets
RUSTDOCFLAGS="-D rustdoc::broken_intra_doc_links" cargo doc --workspace --no-deps
cargo test --workspace --doc
```

GNU assembler 专项测试默认标记为 ignored；具体入口、能力边界和执行合同请查看生成后的 `riscv-instruction` rustdoc。
