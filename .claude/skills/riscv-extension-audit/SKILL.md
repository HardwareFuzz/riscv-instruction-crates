---
name: riscv-extension-audit
description: Audit a project (any folder) for RISC-V extension and instruction support. Use when the user asks "which RISC-V extensions does <project> use/support", "what instructions does this firmware/kernel/core use", "produce a supported-extensions CSV for <repo>", or otherwise wants to map a target codebase — software OR hardware (RTL) — onto the RISC-V extension/instruction taxonomy. Drives the `riscv-scan` binary in this workspace.
---

# RISC-V Extension Audit

This skill drives `riscv-scan` (in `riscv-instruction-scanner/`) to produce CSV evidence about a target project, then guides you through merging it into a final per-extension support verdict.

## When to use

The user wants to know, for some folder `<TARGET>`:

- **Software targets**: firmware, kernel, runtime, intrinsics library, JIT, emulator. Evidence lives in `.s/.S/.asm` files, Rust `asm!` blocks, C `__asm__` blocks, intrinsic calls, and `-march=` flags.
- **Hardware targets**: RTL cores like BOOM/Rocket/CVA6, written in Chisel/Scala or Verilog/SystemVerilog. Evidence lives in **decode tables** (`MNEMONIC -> List(...)` / `case MNEMONIC:` / `localparam INST_MNEMONIC = ...`) and parameter files (`useZbb = true`, `usingFPU = true`).
- The end product is a hierarchical `supported.csv` mapping each catalog extension to a verdict.

Do **not** invoke for generic "what is RISC-V" questions, or when the target is not a folder on disk.

## Inputs and outputs at a glance

```
                ┌──────────────────────────┐
                │ riscv-scan catalog       │  full taxonomy (1.3k instr, 68 ext)
                │ → catalog/extensions.csv │
                │ → catalog/instructions.csv
                └──────────────────────────┘
                                 │
   ┌──────────────┐              ▼              ┌────────────────────────────┐
   │ <TARGET>/... │ ─► riscv-scan scan ──►      │ found/instructions_found    │
   │              │     [--include-hdl]         │ found/extensions_found.csv  │
   └──────────────┘                             │ found/march_flags.csv       │
                                                └────────────────────────────┘
                                 │
                                 ▼
              riscv-scan lookup (resolve unknown mnemonics)
                                 │
                                 ▼
                       you (the model) merge ──► supported.csv
```

## Workflow

Always run steps 1 → 2 → 3 → 4 in order. Step 1 establishes the taxonomy the user wants the verdict expressed in.

### 1. Build (once per session) and export the catalog

```bash
cargo build -p riscv-instruction-scanner --release
./target/release/riscv-scan catalog --out <WORKDIR>/catalog
```

`catalog/extensions.csv` columns: `extension, instruction_count, supports_rv32, supports_rv64, required_extensions`.
`catalog/instructions.csv` columns: `name, extension, isa_bases, required_extensions_rv32, required_extensions_rv64, operand_count, operands, assembly_syntax, has_memory_access, touches_fp, touches_vector, branches, jumps, csr_access`.

### 2. Scan the target

**First decide the project kind** by looking at the file mix (`ls`, `find ... -name '*.scala' -o -name '*.v' -o -name '*.sv' | head`):

- **Pure software** (kernel, firmware, JIT, libc-style): omit `--include-hdl`.
- **HDL / RTL core / mixed Chisel project**: pass `--include-hdl`.
- **Mixed (e.g. Chipyard with both BOOM RTL and test C/asm)**: pass `--include-hdl` — software paths are still scanned the same way.

```bash
./target/release/riscv-scan scan --target <TARGET> --out <WORKDIR>/found [--include-hdl] \
    [--exclude 'vendor/**'] [--exclude 'riscv-tests/**']
```

`--exclude` accepts a glob pattern (gitignore-style, relative to `<TARGET>`). Repeat the flag for multiple patterns. Use it to strip vendored copies, test suites, or sibling submodules that pollute the hit counts before running; see the "Path contamination" pitfall section below.

Outputs:

- `found/instructions_found.csv` — `instruction, extension, isa_bases, evidence_kind, asm_occurrences, hdl_occurrences, sample_files`. `evidence_kind` is `asm`, `hdl`, or `asm;hdl`.
- `found/extensions_found.csv` — same idea aggregated by extension; adds `isa_bases` (union of ISA bases across matched instructions), `distinct_instructions`, `core_hits`, `tests_hits`, `vendor_hits`.
- `found/march_flags.csv` — every `-march=...` string, with `g` already expanded to `i;m;a;f;d;zicsr;zifencei`.
- `found/path_class_summary.csv` — per-`PathClass` breakdown. Columns: `path_class, files_scanned, asm_occurrences, hdl_occurrences, top_extensions`. Classes: `Core`, `Tests`, `Vendor`, `Examples`, `Docs`, `Software`, `Other`. `top_extensions` lists the top-5 extensions as `EXT(count)` pairs. A `stderr` WARNING is printed when `Tests + Vendor` hits exceed `Core` hits — that is your cue to re-run with targeted `--exclude` patterns.

What `--include-hdl` matches in `.scala/.v/.sv/.svh/.vhd/.vhdl/.chisel`:

- `MNEMONIC -> List(...)` and `MNEMONIC => ...` (rocket-chip / BOOM Chisel decode tables).
- `` `define INST_MNEMONIC `` and `localparam MNEMONIC ...` (Verilog/SV).
- `pkg::OPNAME` and `PREFIX_OPNAME` — **enum-style decoders** used by CVA6 (`ariane_pkg::ADD`, `ariane_pkg::SH1ADD`) and ibex (`ALU_CLZ`, `ALU_BEXT`). These cores never write mnemonic strings in their decode tables; they use an internal op-enum. This pattern catches them.
- `"mnemonic"` — **lowercase string literals** in HDL tracer/logging code. ibex's `ibex_tracer.sv` calls `decode_r_insn("bclr")`, `decode_cr_insn("c.add")` etc. This pattern catches compressed instructions and B-extension ops that only appear as string labels in the tracer.
- `def C_ADD = BitPat(...)` — **Scala constant definitions** in rocket-chip / BOOM `Instructions.scala`. Covers compressed and other instructions that the decode table references by constant name rather than string literal.
- Underscore form is auto-mapped to dotted form: `AMOMAXU_W → amomaxu.w`, `FCVT_LU_S → fcvt.lu.s`, `SH3ADD_UW → sh3add.uw`. So you do not have to translate manually.
- `PREFIX_OPNAME` tokens also try suffix-after-first-underscore: `ALU_BCLR → bclr`, `ALU_SH1ADD → sh1add`. Handles cores whose internal ALU/MD enum constants prefix the instruction name with a function unit identifier.
- **HDL/Makefile parameter flags**: `COMPRESSED_ISA=1`, `COMPRESSED=yes`, `RVC=1`, `ENABLE_COMPRESSED=yes` → declares `C/Zca/Zcd/Zcf`; `AMO_SUPPORT=1`, `AMO_ENABLED=yes`, `WITH_AMO=1`, `ENABLE_AMO=yes` → declares `Zaamo/Zalrsc`; `ENABLE_COUNTERS=1` → declares `Zicsr`. Also scanned in Makefiles, shell scripts, and build files (even without `--include-hdl`).

Scala files are additionally scanned for (regardless of `--include-hdl`):
- **ISA strings**: `"rv64imafdcvh"`, `"rv64gc_zba_zbb"` — parsed like `-march=` strings, all extensions folded into `march_flags.csv` as `scala-isa:Ext1_Ext2_...`.
- **Extension name lists**: `Seq("zca", "zcb", "zimop", "zihintntl")` — each string matched against the catalog's extension name index.

Skipped directories: `.git`, `target`, `node_modules`, `.direnv`, `.bloop`, `.metals`, `build`, `.idea*`. Files >4 MiB are skipped. If a real target keeps relevant code under one of those, scan a more specific subpath.

### 3. Resolve unknown mnemonics with `lookup`

When you grep the target manually and find a mnemonic you don't recognise (or you want to confirm what extension a name belongs to), use `lookup` instead of grepping the CSVs by hand:

```bash
./target/release/riscv-scan lookup --names "FCVT_LU_S,sh3add.uw,vsetvli"
echo "csrrw\nfence.tso\nvle32.v" | ./target/release/riscv-scan lookup --stdin
./target/release/riscv-scan lookup --file mnemonics.txt --out resolved.csv
```

Output columns: `input, normalized, found, extension, isa_bases, operands, assembly_syntax`. `found=false` rows are mnemonics not in the catalog — usually pseudo-instructions, vendor-custom ops, or typos.

### 4. Build the verdict CSV

Use `riscv-scan verdict` to generate `supported.csv` directly from scan output — no manual CSV editing needed.

```bash
# Initial generation
./target/release/riscv-scan verdict --scan <WORKDIR>/found

# Refine with --set for extensions needing manual status or notes
./target/release/riscv-scan verdict --scan <WORKDIR>/found \
    --set 'B=used:parameter-gated via RV32B in ibex_pkg.sv, check ibex_configs.yaml' \
    --set 'F=declared:only in software/skiptrap test binary, not core RTL'
```

`--set` format: `EXTENSION=STATUS` or `EXTENSION=STATUS:NOTES`. STATUS ∈ `used | declared | intrinsics-only | unused`.

Re-running `verdict` without `--set` **always refreshes** scan-derived columns (instructions, files, evidence_kind) while **preserving** manually set status and notes from previous runs. Safe to re-run after every `riscv-scan scan` update.

The output `supported.csv` columns:

```
extension, support_status, isa_bases, evidence_kind, distinct_instructions, sample_files, notes
```

- `support_status` ∈ `used` | `declared` | `intrinsics-only` | `unused`.
  - `used` — at least one instruction occurrence (asm OR hdl).
  - `declared` — only `-march` / `target_feature` / parameter-flag evidence.
  - `intrinsics-only` — intrinsic calls but no raw mnemonics.
  - `unused` — extension explicitly disabled or absent.
- `isa_bases` — `;`-joined set of `RV32` / `RV64` (union across all instructions seen for that extension). An extension appearing as `RV32;RV64` means instructions from both word-widths were found; `RV64` alone means only 64-bit variants were hit (e.g. `addw`, `clzw`). Blank for `declared`-only extensions (no instructions were matched).
- `evidence_kind` — `;`-joined subset of `{asm, hdl, intrinsic, march, target_feature, parameter}`.
- `distinct_instructions` — `;`-joined catalog names seen in the scan.
- `sample_files` — up to 5 representative paths.
- `notes` — free text; survives re-runs; use for pseudo-instruction mappings, intrinsic prefixes, parameter gating notes.

For extensions that are `declared` (only in `-march`) or need notes about parameter gating, intrinsics, or configuration flags — add them with `--set` rather than editing the CSV manually.

Even with `--include-hdl` the scanner does NOT automatically handle pseudo-instructions (`ret`, `li`, `mv`, `csrr`, `j`, `nop`, `beqz`, …), C/C++ intrinsics (`__riscv_vadd_*`), build-system gating (`-march`, feature flags), or conditional `if (usingX)` instantiation in HDL. Use `notes` to record these findings from targeted code reading.

### 5. Present results

Print, in order:
1. One-paragraph summary (architecture base, top extensions, anything surprising — e.g. "Zfh absent" or "Hypervisor explicitly disabled").
2. The `supported.csv` table inline (or a path to it if large).
3. Any caveats: files skipped (>4 MiB), `RustCode` assembly that the parser left untouched, dynamic codegen, configuration-gated extensions.

## Pseudo-instruction cheat-sheet

These never appear in the catalog (they expand to canonical instructions). Map them yourself when you encounter them:

| Pseudo | Canonical | Extension |
|---|---|---|
| `nop` | `addi x0, x0, 0` | I |
| `mv rd, rs` | `addi rd, rs, 0` | I |
| `not rd, rs` | `xori rd, rs, -1` | I |
| `neg rd, rs` | `sub rd, x0, rs` | I |
| `seqz/snez/sltz/sgtz` | `sltiu/sltu/slt/slt` | I |
| `li rd, imm` | `addi` or `lui`+`addi(w)` | I |
| `la rd, sym` | `auipc`+`addi` | I |
| `j label` | `jal x0, label` | I |
| `jr rs` / `ret` | `jalr x0, rs, 0` (`rs=ra` for ret) | I |
| `call sym` | `auipc`+`jalr` | I |
| `beqz/bnez/blez/bgez/bltz/bgtz` | `beq/bne/bge/bge/blt/blt` against `x0` | I |
| `csrr rd, csr` | `csrrs rd, csr, x0` | Zicsr |
| `csrw csr, rs` | `csrrw x0, csr, rs` | Zicsr |
| `csrs/csrc/csrwi/csrsi/csrci` | corresponding `csrrX(i)` with `x0` | Zicsr |
| `fence.tso` | `fence` with predefined succ/pred | I |
| `c.nop`, `c.mv`, `c.li`, `c.jr` | RVC compressed forms | Zca / C |

## Common pitfalls

### Path contamination — vendored code inflates or falsifies results

RTL repos almost always contain vendored test suites, submodule copies, or adjacent sister cores. Without `--exclude` these pollute `extensions_found.csv` with extensions the core-under-test never actually implements.

**How to detect contamination:** Check `path_class_summary.csv` after the first scan. If `Tests + Vendor` hits are larger than `Core` hits, the scanner itself will print a `WARNING` to stderr. Open the CSV and look for the culprit class; then add `--exclude` patterns and re-scan.

**Known problem repos and recommended exclusions:**

| Repo | Contamination source | False positives | Fix |
|---|---|---|---|
| **ibex** | Vendored `vendor/` tree (riscv-arch-tests, riscv-isa-sim, eembc) | Zknh, Zbkb, Zksh, Zknd — K-ext from arch-test suite | `--exclude 'vendor/**' --exclude 'dv/**'` |
| **CVA6** | `verif/core-v-verif/cv32e40x/` inside the verif tree — a different RV32 core's test suite, contributes ~99 % of all hits | RV32-only ops from cv32e40x tests | `--exclude 'verif/**'` (or scan `core/` directly) |
| **XiangShan** | Five vendored rocket-chip copies under different utility subdirs | Counts are 5× inflated for all rocket-chip-supported extensions | `--exclude 'rocket-chip/**' --exclude 'utility/src/**'` |

Rule of thumb: always inspect `path_class_summary.csv` before trusting `extensions_found.csv`.

### Interpreting `path_class_summary.csv`

```
path_class,files_scanned,asm_occurrences,hdl_occurrences,top_extensions
Core,312,0,2841,I(1402);M(512);Zbb(312);Zba(198);B(101)
Vendor,88,940,0,I(420);Zknh(198);Zbkb(112);...
Tests,214,1102,0,I(880);Zicsr(222);...
Examples,17,63,0,I(53);M(6);...
```

- **Core dominates** (`asm_occurrences + hdl_occurrences` from `Core` > 60 % of total) → results are generally trustworthy.
- **Vendor or Tests dominate** → re-scan with `--exclude` before drawing conclusions.
- A healthy signal: `Core` ≥ 50 %, `Vendor + Tests` ≤ 30 %.
- `top_extensions` shows the top-5 extensions by hit count for that class — use it to quickly identify which extensions are being driven by Tests/Vendor noise.
- The scanner prints `WARNING: Non-core paths (Tests+Vendor) account for N hits vs M Core hits.` to stderr when the ratio is unfavorable. Treat it as a mandatory re-scan trigger.

---

- **HDL projects without `--include-hdl` look empty.** A pure-Chisel core (BOOM, Rocket) will show ~0 hits without the flag because all evidence is in `MNEMONIC -> List(...)` decode rows. Always pass `--include-hdl` for cores.
- **Enum-style decoders (CVA6/ibex) require `--include-hdl` too.** CVA6 uses `ariane_pkg::ADD`, `ariane_pkg::SH1ADD`; ibex uses `ALU_CLZ`, `ALU_BEXT`. The scanner matches these via the `pkg::OPNAME` / `PREFIX_OPNAME` pattern. Without `--include-hdl` you get 0 HDL hits from these cores. **Note:** because enum names can clash with non-instruction identifiers, HDL hit counts for these cores may include some false positives — cross-check against the parameter file to confirm which extensions are actually wired in.
- **`useZba/Zbb/Zbs` style flags can flip between releases.** BOOM v4's `BoomCoreParams` enables them; v3 does not. The HDL scan still reports the mnemonics from both `v3/` and `v4/` directories — read the parameter file to attribute correctly.
- **C extension may under-report in HDL scans.** Cores often dispatch RVC through an expander (`RVCExpander`) that converts to the parent 32-bit instruction before the decode table sees it. So `c.*` mnemonics may not appear in `extensions_found.csv` even when C is supported. The scanner now detects compressed instructions via Scala `def C_ADD = BitPat(...)` constants (covers rocket-chip / BOOM), Scala ISA strings (`"rv64gc"`), and HDL parameters (`COMPRESSED_ISA=1`, `COMPRESSED=yes`). If none of these patterns fire, confirm C support via `useCompressed` / `usingCompressed` parameters or grep for `RVCExpander`, then annotate with `--set 'C=declared:RVCExpander found, param-gated'`.
- **`csrr`/`csrw` are pseudos**, not absent extensions. Map them to Zicsr.
- **`ret`, `j`, `mv`, `li`, `nop`** are all extension `I` even though they're not in the catalog by literal name.
- **Compressed pseudos** (`c.nop`, `c.mv`) belong to `Zca`/`C`.
- **`RV32E`/`RV64E`** are not in the catalog (the catalog uses `I`).
- **`-march=rv64gc`** is `g`+`c` — `g` already expands to `i;m;a;f;d;zicsr;zifencei` in `march_flags.csv`. Just join with `c`.
- A target may declare `-march=rv64gc` but actually only use a subset; report both `declared` and `used` separately.
- The HDL scan only matches identifiers that look like instruction names. **Vendor-custom mnemonics** (e.g. SiFive's `cflush.d.l1`) won't be in the catalog and will appear nowhere — note them as caveats in the verdict.

## Worked example: BOOM (Chipyard Chisel core)

```bash
./target/release/riscv-scan scan \
    --target /path/to/chipyard/generators/boom \
    --out /tmp/boom-found --include-hdl
# scanned 210 files (116 HDL), 471 instruction occurrences
```

Without `--include-hdl` you'd get ~13 hits (just `crt.S`). With it you get full per-extension lists pulled from `src/main/scala/v4/exu/decode.scala`. Read `src/main/scala/v4/common/parameters.scala` for the `useZba/useZbb/useZbs/useVM/useHypervisor` gates and `usingFPU`. Note the v3 vs v4 split: v3 hard-codes `useZba=false` while v4 defaults `true`.

## Worked example: ibex (lowRISC RV32IMC core)

ibex is a compact RV32IMC core. Its repo bundles a `vendor/` tree (upstream riscv-tests, riscv-arch-tests, RISCOF, GDB scripts) that contains RV64 and K-extension assembly. ibex's own RTL uses `ALU_CLZ` / `ALU_BEXT` enum names in the decoder — the scanner picks these up via the `pkg::OPNAME` / `PREFIX_OPNAME` pattern.

```bash
# First scan — no exclusions
./target/release/riscv-scan scan \
    --target /path/to/ibex \
    --out /tmp/ibex-raw --include-hdl
# scanned 11496 files (636 HDL), 6407 instruction occurrences
# WARNING: Non-core paths (Tests+Vendor) account for 6325 hits vs 1 Core hits.
```

`/tmp/ibex-raw/path_class_summary.csv`:

```
path_class,files_scanned,asm_occurrences,hdl_occurrences,top_extensions
Core,263,0,1,I(1)
Tests,2299,11,0,I(9);Sm(2)
Vendor,3098,6314,0,I(3099);Zknh(1428);Zbkb(418);Zksh(390);Zknd(208)
Examples,58,44,0,I(40);M(3);Sm(1)
Software,2,37,0,I(27);F(5);Sm(2);Zaamo(2);Zca(1)
Other,5726,0,0,
```

`extensions_found.csv` incorrectly lists `Zknh`, `Zbkb`, `Zknd` — all from vendored riscv-arch-tests, not ibex itself.

```bash
# Re-scan with exclusions
./target/release/riscv-scan scan \
    --target /path/to/ibex \
    --out /tmp/ibex-clean --include-hdl \
    --exclude 'vendor/**' --exclude 'dv/**'
# scanned 8123 files (59 HDL), 672 instruction occurrences
```

`/tmp/ibex-clean/path_class_summary.csv`:

```
path_class,files_scanned,asm_occurrences,hdl_occurrences,top_extensions
Core,263,0,521,I(244);B(60);Zbb(60);Zbs(47);M(36)
Tests,1988,0,0,
Vendor,36,0,0,
Examples,58,44,0,I(40);M(3);Sm(1)
Software,2,37,0,I(27);F(5);Sm(2);Zaamo(2);Zca(1)
```

Clean `extensions_found.csv` now shows ibex's full configurable profile — 18 extensions across `I (40 distinct)`, `M`, `Sm`, `Zicsr`, `Sdext`, `B` (andn/clmul/orn/rev8/rol/ror/rori/xnor), `Zbb` (clz/cpop/max/sext.b…), `Zba`, `Zbs` (bclr/bext/binv/bset…), `Zbkb`, `Zca` (25 compressed), `Zcb`, `Zcmp`, `Zbc`, `Zifencei`. All B/Zb/Z-ext hits come from `rtl/ibex_decoder.sv` (ALU_BCLR enum) and `rtl/ibex_tracer.sv` (string literals like `"bclr"`).

The B-extension and Zb* sub-extensions are all **parameter-gated** via `RV32B` in `ibex_pkg.sv`. The scanner reports them all as `hdl`-evidence hits; read `ibex_configs.yaml` or the `ibex_pkg.sv` typedef to confirm which variant (`RV32BNone`, `RV32BBalanced`, `RV32BOTEarlGrey`, `RV32BFull`) is active in the target build.

## Worked example: CVA6 (ETH Zürich 6-stage core)

CVA6 is a 64/32-bit application-class core. Its decoder uses `ariane_pkg::ADD`, `ariane_pkg::SH1ADD`, `ariane_pkg::AES64DS` etc. — an internal op-enum, not raw mnemonic strings. The scanner picks these up via the `pkg::OPNAME` pattern added in `--include-hdl`. The repo's `verif/` tree contains a vendored `core-v-verif/cv32e40x/` subdirectory (a separate RV32 core's test suite) that overwhelms hit counts without exclusions.

```bash
# First scan — no exclusions
./target/release/riscv-scan scan \
    --target /path/to/cva6 \
    --out /tmp/cva6-raw --include-hdl
# scanned 20341 files (3136 HDL), 390219 instruction occurrences
# WARNING: Non-core paths (Tests+Vendor) account for 389759 hits vs 6 Core hits.
```

`/tmp/cva6-raw/path_class_summary.csv`:

```
path_class,files_scanned,asm_occurrences,hdl_occurrences,top_extensions
Core,1696,0,6,I(4);Zbkb(2)
Tests,12182,389751,8,I(186019);Zicsr(99566);Zca(66394);M(35334);C(1676)
Vendor,672,0,0,
Docs,1085,372,0,Zvl32b(184);I(148);F(40)
Other,4700,82,0,I(76);Sm(4);Sdext(2)
```

The `Tests` class is dominated by `verif/core-v-verif/cv32e40x/**` — a different RV32 core's test suite. Core HDL hits are only 6 because the scanner did not have the `pkg::OPNAME` pattern before this upgrade; with the current binary those become ~1000+ (see core-only scan below).

```bash
# Re-scan excluding the verif tree
./target/release/riscv-scan scan \
    --target /path/to/cva6 \
    --out /tmp/cva6-clean --include-hdl \
    --exclude 'verif/**'
# scanned 12747 files (2117 HDL), 460 instruction occurrences (after upgrade)
```

Or scan the core directory directly for the cleanest read:

```bash
./target/release/riscv-scan scan \
    --target /path/to/cva6/core \
    --out /tmp/cva6-core --include-hdl
# scanned 540 files (318 HDL), 1345 instruction occurrences
```

`/tmp/cva6-core/path_class_summary.csv`:

```
path_class,files_scanned,asm_occurrences,hdl_occurrences,top_extensions
Core,271,0,224,I(202);M(18);Zbb(4)
Vendor,37,0,30,I(24);Zbkb(5);M(1)
Other,146,0,1089,I(690);M(108);H(98);Zbb(94);B(47)
```

`extensions_found.csv` top rows: `I (52 distinct)`, `M (13)`, `H (15, Hypervisor)`, `Zbb (10)`, `B (12)`, `Zknh`, `Zicsr`, `Zbs`, `S`, `Zicbom`, `F`, `D`, `Zbkb`, `Sm`, `Zfhmin`, `Zknd`, `Zba`, `Zkne`, `Zicond`, `Zbkx`, `Zifencei`. Read `cva6/core/include/cva6_config_pkg.sv` for `CVA6ConfigFpuEn`, `CVA6ConfigAExtEn`, and `CVA6ConfigHExtEn` gating flags.

## Tools you have

- `riscv-scan catalog --out <DIR>`.
- `riscv-scan scan --target <DIR> --out <DIR> [--include-hdl] [--exclude 'GLOB'] [--exclude 'GLOB2']`.
  - Glob patterns are gitignore-style, relative to `<TARGET>`. Common examples:
    - `--exclude 'vendor/**'` — drop all vendored submodule code.
    - `--exclude 'riscv-tests/**'` — drop upstream riscv-tests tree.
    - `--exclude 'cv32e40x/**'` — drop a sibling core submodule.
    - `--exclude '*/generated/**'` — drop auto-generated source.
- `riscv-scan verdict --scan <DIR> [--out <FILE>] [--set 'EXT=STATUS:NOTES'] ...`
  - `--scan <DIR>` — directory written by `riscv-scan scan --out` (must contain `extensions_found.csv`).
  - `--out <FILE>` — default: `<scan-dir>/supported.csv`.
  - `--set` — override/annotate one row; may be repeated. Re-runs preserve manual status and notes.
- `riscv-scan lookup --names ... | --file ... | --stdin [--out <FILE>]`.
- Read/Grep for confirming pseudo-instructions, intrinsic prefixes, parameter gating.
- `path_class_summary.csv` (in the `--out` directory after every scan) for contamination triage.
- `riscv-instruction-schema` Rust types if you need programmatic access — usually unnecessary, the CSVs are enough.
