# RISC-V Instruction Crates

[![License: AGPL-3.0-only](https://img.shields.io/badge/License-AGPL%20v3-blue.svg)](LICENSE)

基于 [RISC-V Unified Database](https://github.com/riscv-software-src/riscv-unified-db) 自动生成的强类型 Rust 指令模型库，也是 **RISCSmith (DAC 2026)** 论文的指令建模与构造核心组件。覆盖 RV32/RV64 指令构造、汇编文本往返、约束随机生成、执行序列规划、扩展依赖校验与多 hart 场景构造。

## Workspace 结构

| Crate | 说明 |
| --- | --- |
| `riscv-instruction` | 面向用户的顶层 API：指令模型（`RV32` / `RV64` / `Pseudo`）、批量生成（`GenerationPlan`）、扩展校验、catalog audit 与多 hart 规划 |
| `riscv-instruction-model` | 独立缓存的自动生成指令类型与扩展元数据（由 `riscv-instruction` 重导出） |
| `riscv-instruction-types` | 寄存器、立即数、CSR、随机配置（`RandomConfig`）、伪指令与执行序列类型 |
| `riscv-instruction-schema` | 解析器与代码生成共用的规范化语义模型 |
| `riscv-instruction-parser` | 将 RISC-V Unified DB YAML 解析并修复为可复现的 JSON 资产 |
| `riscv-instruction-macros` | 基于资产生成指令结构体、枚举与 trait 实现的过程宏 |
| `riscv-instruction-scanner` | Catalog CSV 导出、助记符查询与项目扫描工具（`riscv-scan`） |

## 快速开始

### 1. 作为依赖引入

在你的 `Cargo.toml` 中添加：

```toml
[dependencies]
riscv-instruction = { git = "https://github.com/HardwareFuzz/riscv-instruction-crates" }
```

### 2. 运行示例与查看完整 API 文档

```bash
# 运行内置示例
cargo run -p riscv-instruction --example separated_basics
cargo run -p riscv-instruction --example separated_plan_generation
cargo run -p riscv-instruction --example serialization_demo

# 生成并打开完整 rustdoc（详细 API 与设计约束均以 rustdoc 为准）
cargo doc --workspace --no-deps --open
```

### 3. 构建与测试

```bash
cargo build --workspace --locked
cargo test --workspace --all-targets
```

### 4. 刷新 Unified DB 资产（可选）

将上游 `riscv-unified-db` 检出到 `assets/riscv-unified-db` 后运行：

```bash
cargo run -p riscv-instruction-parser -- assets/riscv-unified-db assets
```

生成的资产位于 `assets/riscv_instructions.json`、`assets/riscv_extensions.json` 与 `assets/riscv_csrs.json`，上游来源与 commit 信息记录在各 JSON 的 `source` 字段中。

## 学术引用

如果你在学术研究中使用了本项目，请引用我们的 **DAC 2026** 论文（完整引用元数据见 [`CITATION.cff`](CITATION.cff)）：

```bibtex
@inproceedings{zhang2026riscsmith,
  title     = {RISCSmith: Finding RISC-V CPU Bugs via Rich Instruction Construction and On-the-fly Differential Analysis},
  author    = {Zhang, Xudong and Chen, Yuanliang and Yu, Zehong and Yan, Zhen and Ma, Fuchen and Shi, Dalong and Jiang, Yu},
  booktitle = {Proceedings of the 63rd ACM/IEEE Design Automation Conference (DAC '26)},
  pages     = {1--7},
  year      = {2026},
  month     = jul,
  doi       = {10.1145/3770743.3803916},
  url       = {https://dl.acm.org/doi/10.1145/3770743.3803916}
}
```

## 开源协议

本项目采用 **[GNU Affero General Public License v3.0 only (AGPL-3.0-only)](LICENSE)** 开源，版权归属及第三方数据署名见 [`NOTICE`](NOTICE)。如需商业闭源授权，请联系作者团队。
