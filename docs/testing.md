# 测试分层与运行入口

`riscv-instruction-crates` 的测试不是单一的“随机生成通过”断言，而是按语义所有权分层。每一层只验证
它自己能够可靠证明的合同；程序是否执行、是否 trap-resume、是否到达 marker、是否最终退出，仍由
`riscv_fuzz_test` 中的 Spike catalog audit 证明。

## 默认 workspace 回归

```bash
CARGO_INCREMENTAL=0 cargo fmt --all -- --check
CARGO_INCREMENTAL=0 cargo check --workspace --all-targets
CARGO_INCREMENTAL=0 cargo test --workspace --all-targets
```

默认测试包含 schema、Unified DB parser、macro codegen、runtime typed value/CSR model、instruction
family sequence contract、catalog invariant、ASM/JSON round-trip，以及 scanner 的 catalog/lookup/scan/verdict
fixture 回归。

外部 GNU assembler 测试显式标记为 `ignored`，因此不会把本机工具链能力差异混进普通单元测试。

## GNU assembler smoke

下面的命令验证 bundled 或 `RISCV_AS` 指定的 GNU assembler 能够组装一组 I/CSR/F/D 的 typed sequence：

```bash
CARGO_INCREMENTAL=0 cargo test -p riscv-instruction --lib \
  gnu_assembler_smoke_assembles_representative_typed_sequences -- --ignored --nocapture
```

所有输入和临时 object 都位于唯一的 `target/gnu-assembly-audit/<run-id>/`。成功时只删除该次自己创建的
目录；失败时完整保留目录，绝不清理工作区的 `error_logs/`、`test_*.S` 或 `output_*.o`。

## 完整 GNU extension-bucket diagnostic

```bash
CARGO_INCREMENTAL=0 cargo test -p riscv-instruction --lib \
  test_all_separated_instructions -- --ignored --nocapture
```

它使用固定 root seed `0x474e555f41534d31`，并按 `RV32_<extension>` 或 `RV64_<extension>` 派生稳定 seed。
该入口保留为手工或 GitHub Actions `workflow_dispatch` 的诊断，而不是主 CI gate，原因是它按 primary
extension bucket 组装，不是 per-instruction catalog runner：当 Unified DB 的 primary-extension 归属与 GNU
实际要求的 companion extension 不一致时，它会明确报告失败，而不会把 `unrecognized opcode` 猜成工具链
缺口并静默跳过。

全量 GNU/Spike 的权威状态仍以 `riscv_fuzz_test` 的 `riscv-catalog-audit` 为准：该 runner 对当前 1377 条
catalog record 保持完整分母、逐 instruction 分类 `ASSEMBLER_UNSUPPORTED`/`SPIKE_UNSUPPORTED`，并保存 typed
sequence、exact ISA、GNU/Spike command 和 replay artifact。

## Frozen Unified DB regeneration

CI 使用当前冻结的 Unified DB commit：

```text
79922bb4fdf987be018cd3279a0bef1052ca67ad
```

重新生成到隔离目录，并逐文件比较：

```text
assets/riscv_instructions.json
assets/riscv_extensions.json
assets/riscv_csrs.json
assets/riscv_detailed_extension_report.md
```

详细报告的生成时间行会在比较前归一化；其余内容必须逐字一致。这防止 CI 因为浅克隆 upstream 最新
`main` 而无意改变冻结 catalog 的分母或 source identity，同时不会把预期的 wall-clock timestamp 当作
catalog 漂移。
