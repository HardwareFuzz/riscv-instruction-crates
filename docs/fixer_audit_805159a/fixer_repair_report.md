# Fixer Repair Report

- Generated at: `2026-04-01 23:22:12`
- Input path: `/tmp/riscv-unified-db-805159a`
- Full JSON detail: `docs/fixer_audit_805159a/fixer_audit_report.json`

## Interpretation

- `generate_assembly_syntax` and `assign_operand_types` are derivation steps. They build final exported syntax and operand types for the crate, but they do not by themselves indicate broken upstream data.
- `reconcile_operand_names` plus every `fix_*` rule are treated as repair steps in this report. These are the steps that correct or normalize problematic instruction definitions before export.

## Repair Summary

- Total instructions parsed: `1151`
- Instructions touched by any fixer step: `1151`
- Instructions touched by repair steps: `273`
- Instructions touched by at least one hardcoded `fix_*` rule: `103`
- Instructions touched only by `reconcile_operand_names`: `170`
- Instructions touched only by derivation steps: `878`

## Repair Rule Summary

| Rule | Meaning | Changed Instructions | Fields Touched |
|------|---------|----------------------|----------------|
| `fix_add_uw_missing_operands` | Restore the missing operand list for `add.uw`. | 1 | operands |
| `fix_aes64ks1i_rnum_range` | Add the missing `rnum` range restriction for `aes64ks1i`. | 1 | operands |
| `fix_c_mop_n_instruction` | Add the missing odd-only restriction for `c.mop.n`. | 1 | operands |
| `fix_clui_instruction` | Apply the special `c.lui` immediate constraints and remove the generic operand placeholders. | 1 | operands, operands_part, syntax_operands |
| `fix_cm_instructions_reg_list_stack_adj` | Fuse `reg_list` and `stack_adj` into the composite saved-register operand used by `cm.push/pop*`. | 4 | operands, operands_part, syntax_operands |
| `fix_cm_mvsa01_instruction` | Replace the split saved-register pair operands with the composite `ne_r1s_r2s` operand. | 1 | operands, operands_part, syntax_operands |
| `fix_compressed_stack_adjustment_instructions` | Normalize compressed stack-adjust instruction syntax so the hardcoded `sp` base is represented correctly. | 2 | operands_part |
| `fix_fli_instruction_operands` | Replace the bogus register source operand in `fli.*` with the encoded FLI constant operand. | 4 | operands, operands_part, syntax_operands |
| `fix_floating_point_load_store_addressing` | Repair floating-point addressing syntax so the offset is rendered as `imm(base)`. | 1 | operands_part |
| `fix_floating_point_register_errors` | Replace integer-register placeholders with floating-point register operands where the unified DB uses the wrong register class. | 5 | operands, operands_part, syntax_operands |
| `fix_hypervisor_load_store_instructions` | Insert the missing `0(base)` memory addressing form for hypervisor load/store instructions. | 13 | operands_part |
| `fix_isabase_error_instructions` | Correct the ISA base and operand bit-width metadata for instructions that should be RV32-only or RV64-only. | 2 | isa_bases, operands |
| `fix_round_mode_removal` | Drop the exposed `rm` operand when the instruction uses a fixed or implicit rounding mode. | 12 | operands, operands_part, syntax_operands |
| `fix_sp_should_not_in_final_syntax_operands` | Remove hardcoded `sp` from the final syntax operand list so it is not exposed as a user-supplied operand. | 10 | syntax_operands |
| `fix_uimm_instead_of_imm` | Rename immediates that are semantically unsigned from `imm` to `uimm`. | 44 | operands, operands_part, syntax_operands |
| `fix_vector_register_errors_wrapper` | Repair vector instruction result operands that should be scalar integer registers. | 1 | operands, operands_part, syntax_operands |
| `fix_vector_v0_hardcoded_operands` | Remove hardcoded `v0` mask operands from the user-visible syntax operand list. | 14 | syntax_operands |
| `fix_vsetvli_operand_names` | Rename the encoded `vtypei` operand in `vsetvli` from the incorrect `xs1` placeholder. | 1 | operands |
| `reconcile_operand_names` | Rename operand identifiers so the parsed operand list matches the assembly placeholders. | 217 | operands |

## Repair Rule Details

### `fix_add_uw_missing_operands`

- Repair intent: Restore the missing operand list for `add.uw`.
- Affected instructions: `1`
- Fields touched: `operands`

Affected instruction names:

`add.uw`


Representative changes:

#### `add.uw`

- operands: [] -> [xd:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xs2:Integer Register bits{RV32=5,RV64=5}]

### `fix_aes64ks1i_rnum_range`

- Repair intent: Add the missing `rnum` range restriction for `aes64ks1i`.
- Affected instructions: `1`
- Fields touched: `operands`

Affected instruction names:

`aes64ks1i`


Representative changes:

#### `aes64ks1i`

- operands: [rnum:? bits{RV64=4}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [rnum:? bits{RV64=4} restr{range=0..10}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `fix_c_mop_n_instruction`

- Repair intent: Add the missing odd-only restriction for `c.mop.n`.
- Affected instructions: `1`
- Fields touched: `operands`

Affected instruction names:

`c.mop.n`


Representative changes:

#### `c.mop.n`

- operands: [n:? bits{RV32=3,RV64=3}] -> [n:? bits{RV32=3,RV64=3} restr{odd_only=true}]

### `fix_clui_instruction`

- Repair intent: Apply the special `c.lui` immediate constraints and remove the generic operand placeholders.
- Affected instructions: `1`
- Fields touched: `operands`, `operands_part`, `syntax_operands`

Affected instruction names:

`c.lui`


Representative changes:

#### `c.lui`

- operands: [imm:? bits{RV32=6,RV64=6} restr{multiple_of=4096}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0, 2]}] -> [imm:? bits{RV32=6,RV64=6} restr{range=-32..31,forbidden=[0]}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0, 2]}]
- operands_part: "xd, imm" -> ""
- syntax_operands: [imm, xd] -> []

Before operands part:
```text
xd, imm
```

After operands part:
```text

```

Before syntax operands: `imm, xd`
After syntax operands: ``

### `fix_cm_instructions_reg_list_stack_adj`

- Repair intent: Fuse `reg_list` and `stack_adj` into the composite saved-register operand used by `cm.push/pop*`.
- Affected instructions: `4`
- Fields touched: `operands`, `operands_part`, `syntax_operands`

Affected instruction names:

`cm.pop`, `cm.popret`, `cm.popretz`, `cm.push`


Representative changes:

#### `cm.pop`

- operands: [reg_list:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; stack_adj:? bits{RV32=2,RV64=2} restr{multiple_of=16}] -> [saved_reg_list_with_stack_adj:Saved Reg List With Stack Adj bits{RV32=6,RV64=6}]
- operands_part: "reg_list, stack_adj" -> ""
- syntax_operands: [reg_list, stack_adj] -> [saved_reg_list_with_stack_adj]

Before operands part:
```text
reg_list, stack_adj
```

After operands part:
```text

```

Before syntax operands: `reg_list, stack_adj`
After syntax operands: `saved_reg_list_with_stack_adj`

#### `cm.push`

- operands: [reg_list:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; stack_adj:? bits{RV32=2,RV64=2} restr{multiple_of=16}] -> [saved_reg_list_with_stack_adj:Saved Reg List With Stack Adj bits{RV32=6,RV64=6}]
- operands_part: "reg_list, -stack_adj" -> ""
- syntax_operands: [reg_list, stack_adj] -> [saved_reg_list_with_stack_adj]

Before operands part:
```text
reg_list, -stack_adj
```

After operands part:
```text

```

Before syntax operands: `reg_list, stack_adj`
After syntax operands: `saved_reg_list_with_stack_adj`

#### `cm.popretz`

- operands: [reg_list:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; stack_adj:? bits{RV32=2,RV64=2} restr{multiple_of=16}] -> [saved_reg_list_with_stack_adj:Saved Reg List With Stack Adj bits{RV32=6,RV64=6}]
- operands_part: "reg_list, stack_adj" -> ""
- syntax_operands: [reg_list, stack_adj] -> [saved_reg_list_with_stack_adj]

Before operands part:
```text
reg_list, stack_adj
```

After operands part:
```text

```

Before syntax operands: `reg_list, stack_adj`
After syntax operands: `saved_reg_list_with_stack_adj`

### `fix_cm_mvsa01_instruction`

- Repair intent: Replace the split saved-register pair operands with the composite `ne_r1s_r2s` operand.
- Affected instructions: `1`
- Fields touched: `operands`, `operands_part`, `syntax_operands`

Affected instruction names:

`cm.mvsa01`


Representative changes:

#### `cm.mvsa01`

- operands: [r1s:? bits{RV32=3,RV64=3}; r2s:? bits{RV32=3,RV64=3}] -> [ne_r1s_r2s:Not Equal Compressed Saved Integer Register Pair bits{RV32=6,RV64=6}]
- operands_part: "r1s, r2s" -> "ne_r1s_r2s"
- syntax_operands: [r1s, r2s] -> [ne_r1s_r2s]

Before operands part:
```text
r1s, r2s
```

After operands part:
```text
ne_r1s_r2s
```

Before syntax operands: `r1s, r2s`
After syntax operands: `ne_r1s_r2s`

### `fix_compressed_stack_adjustment_instructions`

- Repair intent: Normalize compressed stack-adjust instruction syntax so the hardcoded `sp` base is represented correctly.
- Affected instructions: `2`
- Fields touched: `operands_part`

Affected instruction names:

`c.addi16sp`, `c.addi4spn`


Representative changes:

#### `c.addi4spn`

- operands_part: "xd, uimm(sp)" -> "xd, sp, uimm"

Before operands part:
```text
xd, uimm(sp)
```

After operands part:
```text
xd, sp, uimm
```


#### `c.addi16sp`

- operands_part: "imm(sp)" -> "sp, imm"

Before operands part:
```text
imm(sp)
```

After operands part:
```text
sp, imm
```


### `fix_fli_instruction_operands`

- Repair intent: Replace the bogus register source operand in `fli.*` with the encoded FLI constant operand.
- Affected instructions: `4`
- Fields touched: `operands`, `operands_part`, `syntax_operands`

Affected instruction names:

`fli.d`, `fli.h`, `fli.q`, `fli.s`


Representative changes:

#### `fli.d`

- operands: [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, xs1" -> "fd, uimm"
- syntax_operands: [fd, xs1] -> [fd, uimm]

Before operands part:
```text
fd, xs1
```

After operands part:
```text
fd, uimm
```

Before syntax operands: `fd, xs1`
After syntax operands: `fd, uimm`

#### `fli.h`

- operands: [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, xs1" -> "fd, uimm"
- syntax_operands: [fd, xs1] -> [fd, uimm]

Before operands part:
```text
fd, xs1
```

After operands part:
```text
fd, uimm
```

Before syntax operands: `fd, xs1`
After syntax operands: `fd, uimm`

#### `fli.s`

- operands: [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, xs1" -> "fd, uimm"
- syntax_operands: [fd, xs1] -> [fd, uimm]

Before operands part:
```text
fd, xs1
```

After operands part:
```text
fd, uimm
```

Before syntax operands: `fd, xs1`
After syntax operands: `fd, uimm`

### `fix_floating_point_load_store_addressing`

- Repair intent: Repair floating-point addressing syntax so the offset is rendered as `imm(base)`.
- Affected instructions: `1`
- Fields touched: `operands_part`

Affected instruction names:

`flq`


Representative changes:

#### `flq`

- operands_part: "fd, xs1, imm" -> "fd, imm(xs1)"

Before operands part:
```text
fd, xs1, imm
```

After operands part:
```text
fd, imm(xs1)
```


### `fix_floating_point_register_errors`

- Repair intent: Replace integer-register placeholders with floating-point register operands where the unified DB uses the wrong register class.
- Affected instructions: `5`
- Fields touched: `operands`, `operands_part`, `syntax_operands`

Affected instruction names:

`c.fld`, `c.flw`, `c.fsd`, `c.fsw`, `fltq.q`


Representative changes:

#### `c.fsd`

- operands: [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; fs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xs2, uimm(xs1)" -> "fs2, uimm(xs1)"
- syntax_operands: [uimm, xs1, xs2] -> [fs2, uimm, xs1]

Before operands part:
```text
xs2, uimm(xs1)
```

After operands part:
```text
fs2, uimm(xs1)
```

Before syntax operands: `uimm, xs1, xs2`
After syntax operands: `fs2, uimm, xs1`

#### `c.fld`

- operands: [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; fd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xd, uimm(xs1)" -> "fd, uimm(xs1)"
- syntax_operands: [uimm, xd, xs1] -> [fd, uimm, xs1]

Before operands part:
```text
xd, uimm(xs1)
```

After operands part:
```text
fd, uimm(xs1)
```

Before syntax operands: `uimm, xd, xs1`
After syntax operands: `fd, uimm, xs1`

#### `c.fsw`

- operands: [uimm:? bits{RV32=5} restr{multiple_of=4}; xs2:? bits{RV32=3}; xs1:? bits{RV32=3}] -> [uimm:? bits{RV32=5} restr{multiple_of=4}; fs2:? bits{RV32=3}; xs1:? bits{RV32=3}]
- operands_part: "xs2, uimm(xs1)" -> "fs2, uimm(xs1)"
- syntax_operands: [uimm, xs1, xs2] -> [fs2, uimm, xs1]

Before operands part:
```text
xs2, uimm(xs1)
```

After operands part:
```text
fs2, uimm(xs1)
```

Before syntax operands: `uimm, xs1, xs2`
After syntax operands: `fs2, uimm, xs1`

### `fix_hypervisor_load_store_instructions`

- Repair intent: Insert the missing `0(base)` memory addressing form for hypervisor load/store instructions.
- Affected instructions: `13`
- Fields touched: `operands_part`

Affected instruction names:

`hlv.b`, `hlv.bu`, `hlv.d`, `hlv.h`, `hlv.hu`, `hlv.w`, `hlv.wu`, `hlvx.hu`, `hlvx.wu`, `hsv.b`, `hsv.d`, `hsv.h`
`hsv.w`


Representative changes:

#### `hlv.d`

- operands_part: "xd, xs1" -> "xd, 0(xs1)"

Before operands part:
```text
xd, xs1
```

After operands part:
```text
xd, 0(xs1)
```


#### `hlv.wu`

- operands_part: "xd, xs1" -> "xd, 0(xs1)"

Before operands part:
```text
xd, xs1
```

After operands part:
```text
xd, 0(xs1)
```


#### `hsv.d`

- operands_part: "xs1, xs2" -> "xs2, 0(xs1)"

Before operands part:
```text
xs1, xs2
```

After operands part:
```text
xs2, 0(xs1)
```


### `fix_isabase_error_instructions`

- Repair intent: Correct the ISA base and operand bit-width metadata for instructions that should be RV32-only or RV64-only.
- Affected instructions: `2`
- Fields touched: `isa_bases`, `operands`

Affected instruction names:

`ssamoswap.d`, `ssamoswap.w`


Representative changes:

#### `ssamoswap.d`

- isa_bases: RV32|RV64 -> RV64
- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `ssamoswap.w`

- isa_bases: RV32|RV64 -> RV32
- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1}; rl:? bits{RV32=1}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

### `fix_round_mode_removal`

- Repair intent: Drop the exposed `rm` operand when the instruction uses a fixed or implicit rounding mode.
- Affected instructions: `12`
- Fields touched: `operands`, `operands_part`, `syntax_operands`

Affected instruction names:

`fcvt.d.h`, `fcvt.d.s`, `fcvt.d.w`, `fcvt.d.wu`, `fcvt.q.d`, `fcvt.q.h`, `fcvt.q.s`, `fcvt.q.w`, `fcvt.q.wu`, `fcvt.s.bf16`, `fcvt.s.h`, `fcvtmod.w.d`


Representative changes:

#### `fcvtmod.w.d`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3} restr{forbidden=[0, 2, 3, 4, 5, 6, 7]}; xd:? bits{RV32=5,RV64=5}] -> [fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]
- operands_part: "xd, fs1, rm" -> "xd, fs1"
- syntax_operands: [fs1, rm, xd] -> [fs1, xd]

Before operands part:
```text
xd, fs1, rm
```

After operands part:
```text
xd, fs1
```

Before syntax operands: `fs1, rm, xd`
After syntax operands: `fs1, xd`

#### `fcvt.d.w`

- operands: [xs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, xs1, rm" -> "fd, xs1"
- syntax_operands: [fd, rm, xs1] -> [fd, xs1]

Before operands part:
```text
fd, xs1, rm
```

After operands part:
```text
fd, xs1
```

Before syntax operands: `fd, rm, xs1`
After syntax operands: `fd, xs1`

#### `fcvt.d.s`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, fs1, rm" -> "fd, fs1"
- syntax_operands: [fd, fs1, rm] -> [fd, fs1]

Before operands part:
```text
fd, fs1, rm
```

After operands part:
```text
fd, fs1
```

Before syntax operands: `fd, fs1, rm`
After syntax operands: `fd, fs1`

### `fix_sp_should_not_in_final_syntax_operands`

- Repair intent: Remove hardcoded `sp` from the final syntax operand list so it is not exposed as a user-supplied operand.
- Affected instructions: `10`
- Fields touched: `syntax_operands`

Affected instruction names:

`c.addi16sp`, `c.addi4spn`, `c.fldsp`, `c.flwsp`, `c.fsdsp`, `c.fswsp`, `c.ldsp`, `c.lwsp`, `c.sdsp`, `c.swsp`


Representative changes:

#### `c.fldsp`

- syntax_operands: [fd, sp, uimm] -> [fd, uimm]
Before syntax operands: `fd, sp, uimm`
After syntax operands: `fd, uimm`

#### `c.fsdsp`

- syntax_operands: [fs2, sp, uimm] -> [fs2, uimm]
Before syntax operands: `fs2, sp, uimm`
After syntax operands: `fs2, uimm`

#### `c.flwsp`

- syntax_operands: [fd, sp, uimm] -> [fd, uimm]
Before syntax operands: `fd, sp, uimm`
After syntax operands: `fd, uimm`

### `fix_uimm_instead_of_imm`

- Repair intent: Rename immediates that are semantically unsigned from `imm` to `uimm`.
- Affected instructions: `44`
- Fields touched: `operands`, `operands_part`, `syntax_operands`

Affected instruction names:

`auipc`, `c.addi4spn`, `c.fld`, `c.fldsp`, `c.flw`, `c.flwsp`, `c.fsd`, `c.fsdsp`, `c.fsw`, `c.fswsp`, `c.lbu`, `c.ld`
`c.ldsp`, `c.lh`, `c.lhu`, `c.lw`, `c.lwsp`, `c.sb`, `c.sd`, `c.sdsp`, `c.sh`, `c.sw`, `c.swsp`, `csrrwi`
`lpad`, `lui`, `vaeskf1.vi`, `vaeskf2.vi`, `vnclip.wi`, `vnclipu.wi`, `vnsra.wi`, `vnsrl.wi`, `vrgather.vi`, `vror.vi`, `vslidedown.vi`, `vslideup.vi`
`vsll.vi`, `vsm3c.vi`, `vsm4k.vi`, `vsra.vi`, `vsrl.vi`, `vssra.vi`, `vssrl.vi`, `vwsll.vi`


Representative changes:

#### `c.sh`

- operands: [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xs2, imm(xs1)" -> "xs2, uimm(xs1)"
- syntax_operands: [imm, xs1, xs2] -> [uimm, xs1, xs2]

Before operands part:
```text
xs2, imm(xs1)
```

After operands part:
```text
xs2, uimm(xs1)
```

Before syntax operands: `imm, xs1, xs2`
After syntax operands: `uimm, xs1, xs2`

#### `c.lhu`

- operands: [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xd, imm(xs1)" -> "xd, uimm(xs1)"
- syntax_operands: [imm, xd, xs1] -> [uimm, xd, xs1]

Before operands part:
```text
xd, imm(xs1)
```

After operands part:
```text
xd, uimm(xs1)
```

Before syntax operands: `imm, xd, xs1`
After syntax operands: `uimm, xd, xs1`

#### `c.lh`

- operands: [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xd, imm(xs1)" -> "xd, uimm(xs1)"
- syntax_operands: [imm, xd, xs1] -> [uimm, xd, xs1]

Before operands part:
```text
xd, imm(xs1)
```

After operands part:
```text
xd, uimm(xs1)
```

Before syntax operands: `imm, xd, xs1`
After syntax operands: `uimm, xd, xs1`

### `fix_vector_register_errors_wrapper`

- Repair intent: Repair vector instruction result operands that should be scalar integer registers.
- Affected instructions: `1`
- Fields touched: `operands`, `operands_part`, `syntax_operands`

Affected instruction names:

`vcpop.m`


Representative changes:

#### `vcpop.m`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, vm" -> "xd, vs2, vm"
- syntax_operands: [vd, vm, vs2] -> [vm, vs2, xd]

Before operands part:
```text
vd, vs2, vm
```

After operands part:
```text
xd, vs2, vm
```

Before syntax operands: `vd, vm, vs2`
After syntax operands: `vm, vs2, xd`

### `fix_vector_v0_hardcoded_operands`

- Repair intent: Remove hardcoded `v0` mask operands from the user-visible syntax operand list.
- Affected instructions: `14`
- Fields touched: `syntax_operands`

Affected instruction names:

`vadc.vim`, `vadc.vvm`, `vadc.vxm`, `vfmerge.vfm`, `vmadc.vim`, `vmadc.vvm`, `vmadc.vxm`, `vmerge.vim`, `vmerge.vvm`, `vmerge.vxm`, `vmsbc.vvm`, `vmsbc.vxm`
`vsbc.vvm`, `vsbc.vxm`


Representative changes:

#### `vfmerge.vfm`

- syntax_operands: [fs1, v0, vd, vs2] -> [fs1, vd, vs2]
Before syntax operands: `fs1, v0, vd, vs2`
After syntax operands: `fs1, vd, vs2`

#### `vadc.vim`

- syntax_operands: [imm, v0, vd, vs2] -> [imm, vd, vs2]
Before syntax operands: `imm, v0, vd, vs2`
After syntax operands: `imm, vd, vs2`

#### `vmsbc.vxm`

- syntax_operands: [v0, vd, vs2, xs1] -> [vd, vs2, xs1]
Before syntax operands: `v0, vd, vs2, xs1`
After syntax operands: `vd, vs2, xs1`

### `fix_vsetvli_operand_names`

- Repair intent: Rename the encoded `vtypei` operand in `vsetvli` from the incorrect `xs1` placeholder.
- Affected instructions: `1`
- Fields touched: `operands`

Affected instruction names:

`vsetvli`


Representative changes:

#### `vsetvli`

- operands: [xs1:? bits{RV32=11,RV64=11}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [vtypei:? bits{RV32=11,RV64=11}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `reconcile_operand_names`

- Repair intent: Rename operand identifiers so the parsed operand list matches the assembly placeholders.
- Affected instructions: `217`
- Fields touched: `operands`

Affected instruction names:

`aes32dsi`, `aes32dsmi`, `aes32esi`, `aes32esmi`, `aes64ds`, `aes64dsm`, `aes64es`, `aes64esm`, `aes64im`, `aes64ks1i`, `aes64ks2`, `amoadd.b`
`amoadd.d`, `amoadd.h`, `amoadd.w`, `amoand.b`, `amoand.d`, `amoand.h`, `amoand.w`, `amocas.b`, `amocas.d`, `amocas.h`, `amocas.q`, `amocas.w`
`amomax.b`, `amomax.d`, `amomax.h`, `amomax.w`, `amomaxu.b`, `amomaxu.d`, `amomaxu.h`, `amomaxu.w`, `amomin.b`, `amomin.d`, `amomin.h`, `amomin.w`
`amominu.b`, `amominu.d`, `amominu.h`, `amominu.w`, `amoor.b`, `amoor.d`, `amoor.h`, `amoor.w`, `amoswap.b`, `amoswap.d`, `amoswap.h`, `amoswap.w`
`amoxor.b`, `amoxor.d`, `amoxor.h`, `amoxor.w`, `andn`, `bclr`, `bclri`, `bext`, `bexti`, `binv`, `binvi`, `brev8`
`bset`, `bseti`, `c.addi`, `c.addi4spn`, `c.addiw`, `c.andi`, `c.fld`, `c.fldsp`, `c.flw`, `c.flwsp`, `c.fsd`, `c.fsdsp`
`c.fsw`, `c.fswsp`, `c.jalr`, `c.jr`, `c.lbu`, `c.ld`, `c.ldsp`, `c.lh`, `c.lhu`, `c.li`, `c.lui`, `c.lwsp`
`c.mul`, `c.not`, `c.sb`, `c.sd`, `c.sdsp`, `c.sext.b`, `c.sext.h`, `c.sh`, `c.slli`, `c.srai`, `c.srli`, `c.sw`
`c.swsp`, `c.zext.b`, `c.zext.h`, `c.zext.w`, `clmul`, `clmulh`, `clmulr`, `clz`, `clzw`, `cm.pop`, `cm.popret`, `cm.popretz`
`cm.push`, `cpop`, `cpopw`, `ctz`, `ctzw`, `czero.eqz`, `czero.nez`, `div`, `divu`, `divuw`, `divw`, `hfence.gvma`
`hfence.vvma`, `hinval.gvma`, `hinval.vvma`, `hlv.b`, `hlv.bu`, `hlv.d`, `hlv.h`, `hlv.hu`, `hlv.w`, `hlv.wu`, `hlvx.hu`, `hlvx.wu`
`hsv.b`, `hsv.d`, `hsv.h`, `hsv.w`, `ld`, `lr.w`, `max`, `maxu`, `min`, `minu`, `mul`, `mulh`
`mulhsu`, `mulhu`, `mulw`, `orc.b`, `orn`, `pack`, `packh`, `packw`, `rem`, `remu`, `remuw`, `remw`
`rev8`, `rol`, `rolw`, `ror`, `rori`, `roriw`, `rorw`, `sd`, `sd.rl`, `sext.b`, `sext.h`, `sfence.vma`
`sh.rl`, `sh1add`, `sh1add.uw`, `sh2add`, `sh2add.uw`, `sh3add`, `sh3add.uw`, `sha256sig0`, `sha256sig1`, `sha256sum0`, `sha256sum1`, `sha512sig0`
`sha512sig0h`, `sha512sig0l`, `sha512sig1`, `sha512sig1h`, `sha512sig1l`, `sha512sum0`, `sha512sum0r`, `sha512sum1`, `sha512sum1r`, `sinval.vma`, `slli.uw`, `sm3p0`
`sm3p1`, `sm4ed`, `sm4ks`, `ssamoswap.d`, `ssamoswap.w`, `sw.rl`, `unzip`, `vaeskf1.vi`, `vaeskf2.vi`, `vandn.vx`, `vclmul.vx`, `vclmulh.vx`
`vfwmaccbf16.vf`, `vlsseg6e8.v`, `vrol.vx`, `vror.vx`, `vsm3c.vi`, `vsm4k.vi`, `vwsll.vi`, `vwsll.vx`, `xnor`, `xperm4`, `xperm8`, `zext.h`
`zip`


Representative changes:

#### `c.sh`

- operands: [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; rs2:? bits{RV32=3,RV64=3}; rs1:? bits{RV32=3,RV64=3}] -> [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]

#### `c.mul`

- operands: [rd:? bits{RV32=3,RV64=3}; rs2:? bits{RV32=3,RV64=3}] -> [xd:? bits{RV32=3,RV64=3}; xs2:? bits{RV32=3,RV64=3}]

#### `c.lhu`

- operands: [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; rd:? bits{RV32=3,RV64=3}; rs1:? bits{RV32=3,RV64=3}] -> [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]

## Repaired Instruction Details

### `add.uw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `fix_add_uw_missing_operands`

- operands: [] -> [xd:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xs2:Integer Register bits{RV32=5,RV64=5}]

### `aes32dsi`

- Initial assembly syntax: `Format("xd, xs1, xs2, bs")`
- Initial syntax operands: `bs, xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [bs:? bits{RV32=2}; rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [bs:? bits{RV32=2}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

### `aes32dsmi`

- Initial assembly syntax: `Format("xd, xs1, xs2, bs")`
- Initial syntax operands: `bs, xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [bs:? bits{RV32=2}; rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [bs:? bits{RV32=2}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

### `aes32esi`

- Initial assembly syntax: `Format("xd, xs1, xs2, bs")`
- Initial syntax operands: `bs, xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [bs:? bits{RV32=2}; rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [bs:? bits{RV32=2}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

### `aes32esmi`

- Initial assembly syntax: `Format("xd, xs1, xs2, bs")`
- Initial syntax operands: `bs, xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [bs:? bits{RV32=2}; rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [bs:? bits{RV32=2}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

### `aes64ds`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `aes64dsm`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `aes64es`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `aes64esm`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `aes64im`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `aes64ks1i`

- Initial assembly syntax: `Format("xd, xs1, rnum")`
- Initial syntax operands: `rnum, xd, xs1`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rnum:? bits{RV64=4}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [rnum:? bits{RV64=4}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `fix_aes64ks1i_rnum_range`

- operands: [rnum:? bits{RV64=4}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [rnum:? bits{RV64=4} restr{range=0..10}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `aes64ks2`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `amoadd.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amoadd.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `amoadd.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amoadd.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amoand.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amoand.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `amoand.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amoand.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amocas.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amocas.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=5,RV64=5} restr{multiple_of=2}; rs2:? bits{RV32=5,RV64=5} restr{multiple_of=2}; rs1:? bits{RV32=5,RV64=5}; aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}] -> [xd:? bits{RV32=5,RV64=5} restr{multiple_of=2}; xs2:? bits{RV32=5,RV64=5} restr{multiple_of=2}; xs1:? bits{RV32=5,RV64=5}; aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}]

### `amocas.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amocas.q`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5} restr{multiple_of=2}; rs1:? bits{RV64=5}; rd:? bits{RV64=5} restr{multiple_of=2}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5} restr{multiple_of=2}; xs1:? bits{RV64=5}; xd:? bits{RV64=5} restr{multiple_of=2}]

### `amocas.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amomax.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amomax.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `amomax.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amomax.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amomaxu.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amomaxu.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `amomaxu.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amomaxu.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amomin.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amomin.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `amomin.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amomin.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amominu.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amominu.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `amominu.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amominu.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amoor.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amoor.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `amoor.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amoor.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amoswap.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amoswap.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `amoswap.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amoswap.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amoxor.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amoxor.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `amoxor.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `amoxor.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `andn`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `auipc`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=20,RV64=20} restr{multiple_of=4096}; xd:? bits{RV32=5,RV64=5}] -> [uimm:? bits{RV32=20,RV64=20} restr{multiple_of=4096}; xd:? bits{RV32=5,RV64=5}]
- operands_part: "xd, imm" -> "xd, uimm"
- syntax_operands: [imm, xd] -> [uimm, xd]

Before operands part:
```text
xd, imm
```

After operands part:
```text
xd, uimm
```

Before syntax operands: `imm, xd`
After syntax operands: `uimm, xd`

### `bclr`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `bclri`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [shamt:? bits{RV32=5,RV64=6}; rd:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [shamt:? bits{RV32=5,RV64=6}; xd:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

### `bext`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `bexti`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}]

### `binv`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `binvi`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; rs1:? bits{RV32=5,RV64=5}] -> [xd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; xs1:? bits{RV32=5,RV64=5}]

### `brev8`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `bset`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `bseti`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; rs1:? bits{RV32=5,RV64=5}] -> [xd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; xs1:? bits{RV32=5,RV64=5}]

### `c.addi`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=6,RV64=6} restr{forbidden=[0]}; rd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [imm:? bits{RV32=6,RV64=6} restr{forbidden=[0]}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}]

### `c.addi16sp`

- Initial assembly syntax: `Format("imm(sp)")`
- Initial syntax operands: `imm, sp`
- Repair steps: `2`

#### `fix_compressed_stack_adjustment_instructions`

- operands_part: "imm(sp)" -> "sp, imm"

Before operands part:
```text
imm(sp)
```

After operands part:
```text
sp, imm
```


#### `fix_sp_should_not_in_final_syntax_operands`

- syntax_operands: [imm, sp] -> [imm]
Before syntax operands: `imm, sp`
After syntax operands: `imm`

### `c.addi4spn`

- Initial assembly syntax: `Format("xd, imm(sp)")`
- Initial syntax operands: `imm, sp, xd`
- Repair steps: `4`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=8,RV64=8} restr{multiple_of=4,forbidden=[0]}; rd:? bits{RV32=3,RV64=3}] -> [imm:? bits{RV32=8,RV64=8} restr{multiple_of=4,forbidden=[0]}; xd:? bits{RV32=3,RV64=3}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=8,RV64=8} restr{multiple_of=4,forbidden=[0]}; xd:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=8,RV64=8} restr{multiple_of=4,forbidden=[0]}; xd:? bits{RV32=3,RV64=3}]
- operands_part: "xd, imm(sp)" -> "xd, uimm(sp)"
- syntax_operands: [imm, sp, xd] -> [sp, uimm, xd]

Before operands part:
```text
xd, imm(sp)
```

After operands part:
```text
xd, uimm(sp)
```

Before syntax operands: `imm, sp, xd`
After syntax operands: `sp, uimm, xd`

#### `fix_compressed_stack_adjustment_instructions`

- operands_part: "xd, uimm(sp)" -> "xd, sp, uimm"

Before operands part:
```text
xd, uimm(sp)
```

After operands part:
```text
xd, sp, uimm
```


#### `fix_sp_should_not_in_final_syntax_operands`

- syntax_operands: [sp, uimm, xd] -> [uimm, xd]
Before syntax operands: `sp, uimm, xd`
After syntax operands: `uimm, xd`

### `c.addiw`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV64=6}; rd:? bits{RV64=5} restr{forbidden=[0]}] -> [imm:? bits{RV64=6}; xd:? bits{RV64=5} restr{forbidden=[0]}]

### `c.andi`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=6,RV64=6}; rd:? bits{RV32=3,RV64=3}] -> [imm:? bits{RV32=6,RV64=6}; xd:? bits{RV32=3,RV64=3}]

### `c.fld`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Repair steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; rd:? bits{RV32=3,RV64=3}; rs1:? bits{RV32=3,RV64=3}] -> [imm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xd, imm(xs1)" -> "xd, uimm(xs1)"
- syntax_operands: [imm, xd, xs1] -> [uimm, xd, xs1]

Before operands part:
```text
xd, imm(xs1)
```

After operands part:
```text
xd, uimm(xs1)
```

Before syntax operands: `imm, xd, xs1`
After syntax operands: `uimm, xd, xs1`

#### `fix_floating_point_register_errors`

- operands: [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; fd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xd, uimm(xs1)" -> "fd, uimm(xs1)"
- syntax_operands: [uimm, xd, xs1] -> [fd, uimm, xs1]

Before operands part:
```text
xd, uimm(xs1)
```

After operands part:
```text
fd, uimm(xs1)
```

Before syntax operands: `uimm, xd, xs1`
After syntax operands: `fd, uimm, xs1`

### `c.fldsp`

- Initial assembly syntax: `Format("fd, imm(sp)")`
- Initial syntax operands: `fd, imm, sp`
- Repair steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=6,RV64=6} restr{multiple_of=8}; rd:? bits{RV32=5,RV64=5}] -> [imm:? bits{RV32=6,RV64=6} restr{multiple_of=8}; fd:? bits{RV32=5,RV64=5}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=6,RV64=6} restr{multiple_of=8}; fd:? bits{RV32=5,RV64=5}] -> [uimm:? bits{RV32=6,RV64=6} restr{multiple_of=8}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, imm(sp)" -> "fd, uimm(sp)"
- syntax_operands: [fd, imm, sp] -> [fd, sp, uimm]

Before operands part:
```text
fd, imm(sp)
```

After operands part:
```text
fd, uimm(sp)
```

Before syntax operands: `fd, imm, sp`
After syntax operands: `fd, sp, uimm`

#### `fix_sp_should_not_in_final_syntax_operands`

- syntax_operands: [fd, sp, uimm] -> [fd, uimm]
Before syntax operands: `fd, sp, uimm`
After syntax operands: `fd, uimm`

### `c.flw`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Repair steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=5} restr{multiple_of=4}; rd:? bits{RV32=3}; rs1:? bits{RV32=3}] -> [imm:? bits{RV32=5} restr{multiple_of=4}; xd:? bits{RV32=3}; xs1:? bits{RV32=3}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=5} restr{multiple_of=4}; xd:? bits{RV32=3}; xs1:? bits{RV32=3}] -> [uimm:? bits{RV32=5} restr{multiple_of=4}; xd:? bits{RV32=3}; xs1:? bits{RV32=3}]
- operands_part: "xd, imm(xs1)" -> "xd, uimm(xs1)"
- syntax_operands: [imm, xd, xs1] -> [uimm, xd, xs1]

Before operands part:
```text
xd, imm(xs1)
```

After operands part:
```text
xd, uimm(xs1)
```

Before syntax operands: `imm, xd, xs1`
After syntax operands: `uimm, xd, xs1`

#### `fix_floating_point_register_errors`

- operands: [uimm:? bits{RV32=5} restr{multiple_of=4}; xd:? bits{RV32=3}; xs1:? bits{RV32=3}] -> [uimm:? bits{RV32=5} restr{multiple_of=4}; fd:? bits{RV32=3}; xs1:? bits{RV32=3}]
- operands_part: "xd, uimm(xs1)" -> "fd, uimm(xs1)"
- syntax_operands: [uimm, xd, xs1] -> [fd, uimm, xs1]

Before operands part:
```text
xd, uimm(xs1)
```

After operands part:
```text
fd, uimm(xs1)
```

Before syntax operands: `uimm, xd, xs1`
After syntax operands: `fd, uimm, xs1`

### `c.flwsp`

- Initial assembly syntax: `Format("fd, imm(sp)")`
- Initial syntax operands: `fd, imm, sp`
- Repair steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=6} restr{multiple_of=4}; rd:? bits{RV32=5}] -> [imm:? bits{RV32=6} restr{multiple_of=4}; fd:? bits{RV32=5}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=6} restr{multiple_of=4}; fd:? bits{RV32=5}] -> [uimm:? bits{RV32=6} restr{multiple_of=4}; fd:? bits{RV32=5}]
- operands_part: "fd, imm(sp)" -> "fd, uimm(sp)"
- syntax_operands: [fd, imm, sp] -> [fd, sp, uimm]

Before operands part:
```text
fd, imm(sp)
```

After operands part:
```text
fd, uimm(sp)
```

Before syntax operands: `fd, imm, sp`
After syntax operands: `fd, sp, uimm`

#### `fix_sp_should_not_in_final_syntax_operands`

- syntax_operands: [fd, sp, uimm] -> [fd, uimm]
Before syntax operands: `fd, sp, uimm`
After syntax operands: `fd, uimm`

### `c.fsd`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Repair steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; rs2:? bits{RV32=3,RV64=3}; rs1:? bits{RV32=3,RV64=3}] -> [imm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xs2, imm(xs1)" -> "xs2, uimm(xs1)"
- syntax_operands: [imm, xs1, xs2] -> [uimm, xs1, xs2]

Before operands part:
```text
xs2, imm(xs1)
```

After operands part:
```text
xs2, uimm(xs1)
```

Before syntax operands: `imm, xs1, xs2`
After syntax operands: `uimm, xs1, xs2`

#### `fix_floating_point_register_errors`

- operands: [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; fs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xs2, uimm(xs1)" -> "fs2, uimm(xs1)"
- syntax_operands: [uimm, xs1, xs2] -> [fs2, uimm, xs1]

Before operands part:
```text
xs2, uimm(xs1)
```

After operands part:
```text
fs2, uimm(xs1)
```

Before syntax operands: `uimm, xs1, xs2`
After syntax operands: `fs2, uimm, xs1`

### `c.fsdsp`

- Initial assembly syntax: `Format("fs2, imm(sp)")`
- Initial syntax operands: `fs2, imm, sp`
- Repair steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=6,RV64=6} restr{multiple_of=8}; rs2:? bits{RV32=5,RV64=5}] -> [imm:? bits{RV32=6,RV64=6} restr{multiple_of=8}; fs2:? bits{RV32=5,RV64=5}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=6,RV64=6} restr{multiple_of=8}; fs2:? bits{RV32=5,RV64=5}] -> [uimm:? bits{RV32=6,RV64=6} restr{multiple_of=8}; fs2:? bits{RV32=5,RV64=5}]
- operands_part: "fs2, imm(sp)" -> "fs2, uimm(sp)"
- syntax_operands: [fs2, imm, sp] -> [fs2, sp, uimm]

Before operands part:
```text
fs2, imm(sp)
```

After operands part:
```text
fs2, uimm(sp)
```

Before syntax operands: `fs2, imm, sp`
After syntax operands: `fs2, sp, uimm`

#### `fix_sp_should_not_in_final_syntax_operands`

- syntax_operands: [fs2, sp, uimm] -> [fs2, uimm]
Before syntax operands: `fs2, sp, uimm`
After syntax operands: `fs2, uimm`

### `c.fsw`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Repair steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=5} restr{multiple_of=4}; rs2:? bits{RV32=3}; rs1:? bits{RV32=3}] -> [imm:? bits{RV32=5} restr{multiple_of=4}; xs2:? bits{RV32=3}; xs1:? bits{RV32=3}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=5} restr{multiple_of=4}; xs2:? bits{RV32=3}; xs1:? bits{RV32=3}] -> [uimm:? bits{RV32=5} restr{multiple_of=4}; xs2:? bits{RV32=3}; xs1:? bits{RV32=3}]
- operands_part: "xs2, imm(xs1)" -> "xs2, uimm(xs1)"
- syntax_operands: [imm, xs1, xs2] -> [uimm, xs1, xs2]

Before operands part:
```text
xs2, imm(xs1)
```

After operands part:
```text
xs2, uimm(xs1)
```

Before syntax operands: `imm, xs1, xs2`
After syntax operands: `uimm, xs1, xs2`

#### `fix_floating_point_register_errors`

- operands: [uimm:? bits{RV32=5} restr{multiple_of=4}; xs2:? bits{RV32=3}; xs1:? bits{RV32=3}] -> [uimm:? bits{RV32=5} restr{multiple_of=4}; fs2:? bits{RV32=3}; xs1:? bits{RV32=3}]
- operands_part: "xs2, uimm(xs1)" -> "fs2, uimm(xs1)"
- syntax_operands: [uimm, xs1, xs2] -> [fs2, uimm, xs1]

Before operands part:
```text
xs2, uimm(xs1)
```

After operands part:
```text
fs2, uimm(xs1)
```

Before syntax operands: `uimm, xs1, xs2`
After syntax operands: `fs2, uimm, xs1`

### `c.fswsp`

- Initial assembly syntax: `Format("fs2, imm(sp)")`
- Initial syntax operands: `fs2, imm, sp`
- Repair steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=6} restr{multiple_of=4}; rs2:? bits{RV32=5}] -> [imm:? bits{RV32=6} restr{multiple_of=4}; fs2:? bits{RV32=5}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=6} restr{multiple_of=4}; fs2:? bits{RV32=5}] -> [uimm:? bits{RV32=6} restr{multiple_of=4}; fs2:? bits{RV32=5}]
- operands_part: "fs2, imm(sp)" -> "fs2, uimm(sp)"
- syntax_operands: [fs2, imm, sp] -> [fs2, sp, uimm]

Before operands part:
```text
fs2, imm(sp)
```

After operands part:
```text
fs2, uimm(sp)
```

Before syntax operands: `fs2, imm, sp`
After syntax operands: `fs2, sp, uimm`

#### `fix_sp_should_not_in_final_syntax_operands`

- syntax_operands: [fs2, sp, uimm] -> [fs2, uimm]
Before syntax operands: `fs2, sp, uimm`
After syntax operands: `fs2, uimm`

### `c.jalr`

- Initial assembly syntax: `Format("xs1")`
- Initial syntax operands: `xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [xs1:? bits{RV32=5,RV64=5} restr{forbidden=[0]}]

### `c.jr`

- Initial assembly syntax: `Format("xs1")`
- Initial syntax operands: `xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [xs1:? bits{RV32=5,RV64=5} restr{forbidden=[0]}]

### `c.lbu`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=2,RV64=2}; rd:? bits{RV32=3,RV64=3}; rs1:? bits{RV32=3,RV64=3}] -> [imm:? bits{RV32=2,RV64=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=2,RV64=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=2,RV64=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xd, imm(xs1)" -> "xd, uimm(xs1)"
- syntax_operands: [imm, xd, xs1] -> [uimm, xd, xs1]

Before operands part:
```text
xd, imm(xs1)
```

After operands part:
```text
xd, uimm(xs1)
```

Before syntax operands: `imm, xd, xs1`
After syntax operands: `uimm, xd, xs1`

### `c.ld`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV64=5} restr{multiple_of=8}; rd:? bits{RV64=3}; rs1:? bits{RV64=3}] -> [imm:? bits{RV64=5} restr{multiple_of=8}; xd:? bits{RV64=3}; xs1:? bits{RV64=3}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV64=5} restr{multiple_of=8}; xd:? bits{RV64=3}; xs1:? bits{RV64=3}] -> [uimm:? bits{RV64=5} restr{multiple_of=8}; xd:? bits{RV64=3}; xs1:? bits{RV64=3}]
- operands_part: "xd, imm(xs1)" -> "xd, uimm(xs1)"
- syntax_operands: [imm, xd, xs1] -> [uimm, xd, xs1]

Before operands part:
```text
xd, imm(xs1)
```

After operands part:
```text
xd, uimm(xs1)
```

Before syntax operands: `imm, xd, xs1`
After syntax operands: `uimm, xd, xs1`

### `c.ldsp`

- Initial assembly syntax: `Format("xd, imm(sp)")`
- Initial syntax operands: `imm, sp, xd`
- Repair steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV64=6} restr{multiple_of=8}; rd:? bits{RV64=5} restr{forbidden=[0]}] -> [imm:? bits{RV64=6} restr{multiple_of=8}; xd:? bits{RV64=5} restr{forbidden=[0]}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV64=6} restr{multiple_of=8}; xd:? bits{RV64=5} restr{forbidden=[0]}] -> [uimm:? bits{RV64=6} restr{multiple_of=8}; xd:? bits{RV64=5} restr{forbidden=[0]}]
- operands_part: "xd, imm(sp)" -> "xd, uimm(sp)"
- syntax_operands: [imm, sp, xd] -> [sp, uimm, xd]

Before operands part:
```text
xd, imm(sp)
```

After operands part:
```text
xd, uimm(sp)
```

Before syntax operands: `imm, sp, xd`
After syntax operands: `sp, uimm, xd`

#### `fix_sp_should_not_in_final_syntax_operands`

- syntax_operands: [sp, uimm, xd] -> [uimm, xd]
Before syntax operands: `sp, uimm, xd`
After syntax operands: `uimm, xd`

### `c.lh`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; rd:? bits{RV32=3,RV64=3}; rs1:? bits{RV32=3,RV64=3}] -> [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xd, imm(xs1)" -> "xd, uimm(xs1)"
- syntax_operands: [imm, xd, xs1] -> [uimm, xd, xs1]

Before operands part:
```text
xd, imm(xs1)
```

After operands part:
```text
xd, uimm(xs1)
```

Before syntax operands: `imm, xd, xs1`
After syntax operands: `uimm, xd, xs1`

### `c.lhu`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; rd:? bits{RV32=3,RV64=3}; rs1:? bits{RV32=3,RV64=3}] -> [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xd, imm(xs1)" -> "xd, uimm(xs1)"
- syntax_operands: [imm, xd, xs1] -> [uimm, xd, xs1]

Before operands part:
```text
xd, imm(xs1)
```

After operands part:
```text
xd, uimm(xs1)
```

Before syntax operands: `imm, xd, xs1`
After syntax operands: `uimm, xd, xs1`

### `c.li`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=6,RV64=6}; rd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [imm:? bits{RV32=6,RV64=6}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}]

### `c.lui`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=6,RV64=6} restr{multiple_of=4096}; rd:? bits{RV32=5,RV64=5} restr{forbidden=[0, 2]}] -> [imm:? bits{RV32=6,RV64=6} restr{multiple_of=4096}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0, 2]}]

#### `fix_clui_instruction`

- operands: [imm:? bits{RV32=6,RV64=6} restr{multiple_of=4096}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0, 2]}] -> [imm:? bits{RV32=6,RV64=6} restr{range=-32..31,forbidden=[0]}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0, 2]}]
- operands_part: "xd, imm" -> ""
- syntax_operands: [imm, xd] -> []

Before operands part:
```text
xd, imm
```

After operands part:
```text

```

Before syntax operands: `imm, xd`
After syntax operands: ``

### `c.lw`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=5,RV64=5} restr{multiple_of=4}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=4}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xd, imm(xs1)" -> "xd, uimm(xs1)"
- syntax_operands: [imm, xd, xs1] -> [uimm, xd, xs1]

Before operands part:
```text
xd, imm(xs1)
```

After operands part:
```text
xd, uimm(xs1)
```

Before syntax operands: `imm, xd, xs1`
After syntax operands: `uimm, xd, xs1`

### `c.lwsp`

- Initial assembly syntax: `Format("xd, imm(sp)")`
- Initial syntax operands: `imm, sp, xd`
- Repair steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=6,RV64=6} restr{multiple_of=4}; rd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [imm:? bits{RV32=6,RV64=6} restr{multiple_of=4}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=6,RV64=6} restr{multiple_of=4}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [uimm:? bits{RV32=6,RV64=6} restr{multiple_of=4}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}]
- operands_part: "xd, imm(sp)" -> "xd, uimm(sp)"
- syntax_operands: [imm, sp, xd] -> [sp, uimm, xd]

Before operands part:
```text
xd, imm(sp)
```

After operands part:
```text
xd, uimm(sp)
```

Before syntax operands: `imm, sp, xd`
After syntax operands: `sp, uimm, xd`

#### `fix_sp_should_not_in_final_syntax_operands`

- syntax_operands: [sp, uimm, xd] -> [uimm, xd]
Before syntax operands: `sp, uimm, xd`
After syntax operands: `uimm, xd`

### `c.mop.n`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Repair steps: `1`

#### `fix_c_mop_n_instruction`

- operands: [n:? bits{RV32=3,RV64=3}] -> [n:? bits{RV32=3,RV64=3} restr{odd_only=true}]

### `c.mul`

- Initial assembly syntax: `Format("xd, xs2")`
- Initial syntax operands: `xd, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=3,RV64=3}; rs2:? bits{RV32=3,RV64=3}] -> [xd:? bits{RV32=3,RV64=3}; xs2:? bits{RV32=3,RV64=3}]

### `c.not`

- Initial assembly syntax: `Format("xd")`
- Initial syntax operands: `xd`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=3,RV64=3}] -> [xd:? bits{RV32=3,RV64=3}]

### `c.sb`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=2,RV64=2}; rs2:? bits{RV32=3,RV64=3}; rs1:? bits{RV32=3,RV64=3}] -> [imm:? bits{RV32=2,RV64=2}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=2,RV64=2}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=2,RV64=2}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xs2, imm(xs1)" -> "xs2, uimm(xs1)"
- syntax_operands: [imm, xs1, xs2] -> [uimm, xs1, xs2]

Before operands part:
```text
xs2, imm(xs1)
```

After operands part:
```text
xs2, uimm(xs1)
```

Before syntax operands: `imm, xs1, xs2`
After syntax operands: `uimm, xs1, xs2`

### `c.sd`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV64=5} restr{multiple_of=8}; rs2:? bits{RV64=3}; rs1:? bits{RV64=3}] -> [imm:? bits{RV64=5} restr{multiple_of=8}; xs2:? bits{RV64=3}; xs1:? bits{RV64=3}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV64=5} restr{multiple_of=8}; xs2:? bits{RV64=3}; xs1:? bits{RV64=3}] -> [uimm:? bits{RV64=5} restr{multiple_of=8}; xs2:? bits{RV64=3}; xs1:? bits{RV64=3}]
- operands_part: "xs2, imm(xs1)" -> "xs2, uimm(xs1)"
- syntax_operands: [imm, xs1, xs2] -> [uimm, xs1, xs2]

Before operands part:
```text
xs2, imm(xs1)
```

After operands part:
```text
xs2, uimm(xs1)
```

Before syntax operands: `imm, xs1, xs2`
After syntax operands: `uimm, xs1, xs2`

### `c.sdsp`

- Initial assembly syntax: `Format("xs2, imm(sp)")`
- Initial syntax operands: `imm, sp, xs2`
- Repair steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV64=6} restr{multiple_of=8}; rs2:? bits{RV64=5}] -> [imm:? bits{RV64=6} restr{multiple_of=8}; xs2:? bits{RV64=5}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV64=6} restr{multiple_of=8}; xs2:? bits{RV64=5}] -> [uimm:? bits{RV64=6} restr{multiple_of=8}; xs2:? bits{RV64=5}]
- operands_part: "xs2, imm(sp)" -> "xs2, uimm(sp)"
- syntax_operands: [imm, sp, xs2] -> [sp, uimm, xs2]

Before operands part:
```text
xs2, imm(sp)
```

After operands part:
```text
xs2, uimm(sp)
```

Before syntax operands: `imm, sp, xs2`
After syntax operands: `sp, uimm, xs2`

#### `fix_sp_should_not_in_final_syntax_operands`

- syntax_operands: [sp, uimm, xs2] -> [uimm, xs2]
Before syntax operands: `sp, uimm, xs2`
After syntax operands: `uimm, xs2`

### `c.sext.b`

- Initial assembly syntax: `Format("xd")`
- Initial syntax operands: `xd`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=3,RV64=3}] -> [xd:? bits{RV32=3,RV64=3}]

### `c.sext.h`

- Initial assembly syntax: `Format("xd")`
- Initial syntax operands: `xd`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=3,RV64=3}] -> [xd:? bits{RV32=3,RV64=3}]

### `c.sh`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; rs2:? bits{RV32=3,RV64=3}; rs1:? bits{RV32=3,RV64=3}] -> [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xs2, imm(xs1)" -> "xs2, uimm(xs1)"
- syntax_operands: [imm, xs1, xs2] -> [uimm, xs1, xs2]

Before operands part:
```text
xs2, imm(xs1)
```

After operands part:
```text
xs2, uimm(xs1)
```

Before syntax operands: `imm, xs1, xs2`
After syntax operands: `uimm, xs1, xs2`

### `c.slli`

- Initial assembly syntax: `Format("xd, shamt")`
- Initial syntax operands: `shamt, xd`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}; rd:? bits{RV32=5,RV64=5}] -> [shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}; xd:? bits{RV32=5,RV64=5}]

### `c.srai`

- Initial assembly syntax: `Format("xd, shamt")`
- Initial syntax operands: `shamt, xd`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}; rd:? bits{RV32=3,RV64=3}] -> [shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}; xd:? bits{RV32=3,RV64=3}]

### `c.srli`

- Initial assembly syntax: `Format("xd, shamt")`
- Initial syntax operands: `shamt, xd`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=3,RV64=3}; shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}] -> [xd:? bits{RV32=3,RV64=3}; shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}]

### `c.sw`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=5,RV64=5} restr{multiple_of=4}; rs2:? bits{RV32=3,RV64=3}; rs1:? bits{RV32=3,RV64=3}] -> [imm:? bits{RV32=5,RV64=5} restr{multiple_of=4}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=5,RV64=5} restr{multiple_of=4}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=4}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}]
- operands_part: "xs2, imm(xs1)" -> "xs2, uimm(xs1)"
- syntax_operands: [imm, xs1, xs2] -> [uimm, xs1, xs2]

Before operands part:
```text
xs2, imm(xs1)
```

After operands part:
```text
xs2, uimm(xs1)
```

Before syntax operands: `imm, xs1, xs2`
After syntax operands: `uimm, xs1, xs2`

### `c.swsp`

- Initial assembly syntax: `Format("xs2, imm(sp)")`
- Initial syntax operands: `imm, sp, xs2`
- Repair steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=6,RV64=6} restr{multiple_of=4}; rs2:? bits{RV32=5,RV64=5}] -> [imm:? bits{RV32=6,RV64=6} restr{multiple_of=4}; xs2:? bits{RV32=5,RV64=5}]

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=6,RV64=6} restr{multiple_of=4}; xs2:? bits{RV32=5,RV64=5}] -> [uimm:? bits{RV32=6,RV64=6} restr{multiple_of=4}; xs2:? bits{RV32=5,RV64=5}]
- operands_part: "xs2, imm(sp)" -> "xs2, uimm(sp)"
- syntax_operands: [imm, sp, xs2] -> [sp, uimm, xs2]

Before operands part:
```text
xs2, imm(sp)
```

After operands part:
```text
xs2, uimm(sp)
```

Before syntax operands: `imm, sp, xs2`
After syntax operands: `sp, uimm, xs2`

#### `fix_sp_should_not_in_final_syntax_operands`

- syntax_operands: [sp, uimm, xs2] -> [uimm, xs2]
Before syntax operands: `sp, uimm, xs2`
After syntax operands: `uimm, xs2`

### `c.zext.b`

- Initial assembly syntax: `Format("xd")`
- Initial syntax operands: `xd`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=3,RV64=3}] -> [xd:? bits{RV32=3,RV64=3}]

### `c.zext.h`

- Initial assembly syntax: `Format("xd")`
- Initial syntax operands: `xd`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=3,RV64=3}] -> [xd:? bits{RV32=3,RV64=3}]

### `c.zext.w`

- Initial assembly syntax: `Format("xd")`
- Initial syntax operands: `xd`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV64=3}] -> [xd:? bits{RV64=3}]

### `clmul`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `clmulh`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `clmulr`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `clz`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `clzw`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `cm.mvsa01`

- Initial assembly syntax: `Format("r1s, r2s")`
- Initial syntax operands: `r1s, r2s`
- Repair steps: `1`

#### `fix_cm_mvsa01_instruction`

- operands: [r1s:? bits{RV32=3,RV64=3}; r2s:? bits{RV32=3,RV64=3}] -> [ne_r1s_r2s:Not Equal Compressed Saved Integer Register Pair bits{RV32=6,RV64=6}]
- operands_part: "r1s, r2s" -> "ne_r1s_r2s"
- syntax_operands: [r1s, r2s] -> [ne_r1s_r2s]

Before operands part:
```text
r1s, r2s
```

After operands part:
```text
ne_r1s_r2s
```

Before syntax operands: `r1s, r2s`
After syntax operands: `ne_r1s_r2s`

### `cm.pop`

- Initial assembly syntax: `Format("reg_list, stack_adj")`
- Initial syntax operands: `reg_list, stack_adj`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rlist:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; spimm:? bits{RV32=2,RV64=2} restr{multiple_of=16}] -> [reg_list:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; stack_adj:? bits{RV32=2,RV64=2} restr{multiple_of=16}]

#### `fix_cm_instructions_reg_list_stack_adj`

- operands: [reg_list:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; stack_adj:? bits{RV32=2,RV64=2} restr{multiple_of=16}] -> [saved_reg_list_with_stack_adj:Saved Reg List With Stack Adj bits{RV32=6,RV64=6}]
- operands_part: "reg_list, stack_adj" -> ""
- syntax_operands: [reg_list, stack_adj] -> [saved_reg_list_with_stack_adj]

Before operands part:
```text
reg_list, stack_adj
```

After operands part:
```text

```

Before syntax operands: `reg_list, stack_adj`
After syntax operands: `saved_reg_list_with_stack_adj`

### `cm.popret`

- Initial assembly syntax: `Format("reg_list, stack_adj")`
- Initial syntax operands: `reg_list, stack_adj`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rlist:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; spimm:? bits{RV32=2,RV64=2} restr{multiple_of=16}] -> [reg_list:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; stack_adj:? bits{RV32=2,RV64=2} restr{multiple_of=16}]

#### `fix_cm_instructions_reg_list_stack_adj`

- operands: [reg_list:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; stack_adj:? bits{RV32=2,RV64=2} restr{multiple_of=16}] -> [saved_reg_list_with_stack_adj:Saved Reg List With Stack Adj bits{RV32=6,RV64=6}]
- operands_part: "reg_list, stack_adj" -> ""
- syntax_operands: [reg_list, stack_adj] -> [saved_reg_list_with_stack_adj]

Before operands part:
```text
reg_list, stack_adj
```

After operands part:
```text

```

Before syntax operands: `reg_list, stack_adj`
After syntax operands: `saved_reg_list_with_stack_adj`

### `cm.popretz`

- Initial assembly syntax: `Format("reg_list, stack_adj")`
- Initial syntax operands: `reg_list, stack_adj`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rlist:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; spimm:? bits{RV32=2,RV64=2} restr{multiple_of=16}] -> [reg_list:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; stack_adj:? bits{RV32=2,RV64=2} restr{multiple_of=16}]

#### `fix_cm_instructions_reg_list_stack_adj`

- operands: [reg_list:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; stack_adj:? bits{RV32=2,RV64=2} restr{multiple_of=16}] -> [saved_reg_list_with_stack_adj:Saved Reg List With Stack Adj bits{RV32=6,RV64=6}]
- operands_part: "reg_list, stack_adj" -> ""
- syntax_operands: [reg_list, stack_adj] -> [saved_reg_list_with_stack_adj]

Before operands part:
```text
reg_list, stack_adj
```

After operands part:
```text

```

Before syntax operands: `reg_list, stack_adj`
After syntax operands: `saved_reg_list_with_stack_adj`

### `cm.push`

- Initial assembly syntax: `Format("reg_list, -stack_adj")`
- Initial syntax operands: `reg_list, stack_adj`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rlist:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; spimm:? bits{RV32=2,RV64=2} restr{multiple_of=16}] -> [reg_list:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; stack_adj:? bits{RV32=2,RV64=2} restr{multiple_of=16}]

#### `fix_cm_instructions_reg_list_stack_adj`

- operands: [reg_list:? bits{RV32=4,RV64=4} restr{forbidden=[0, 1, 2, 3]}; stack_adj:? bits{RV32=2,RV64=2} restr{multiple_of=16}] -> [saved_reg_list_with_stack_adj:Saved Reg List With Stack Adj bits{RV32=6,RV64=6}]
- operands_part: "reg_list, -stack_adj" -> ""
- syntax_operands: [reg_list, stack_adj] -> [saved_reg_list_with_stack_adj]

Before operands part:
```text
reg_list, -stack_adj
```

After operands part:
```text

```

Before syntax operands: `reg_list, stack_adj`
After syntax operands: `saved_reg_list_with_stack_adj`

### `cpop`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `cpopw`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `csrrwi`

- Initial assembly syntax: `Format("xd, csr, imm")`
- Initial syntax operands: `csr, imm, xd`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [csr:? bits{RV32=12,RV64=12}; imm:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [csr:? bits{RV32=12,RV64=12}; uimm:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]
- operands_part: "xd, csr, imm" -> "xd, csr, uimm"
- syntax_operands: [csr, imm, xd] -> [csr, uimm, xd]

Before operands part:
```text
xd, csr, imm
```

After operands part:
```text
xd, csr, uimm
```

Before syntax operands: `csr, imm, xd`
After syntax operands: `csr, uimm, xd`

### `ctz`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `ctzw`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `czero.eqz`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `czero.nez`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `div`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `divu`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `divuw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `divw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `fcvt.d.h`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Repair steps: `1`

#### `fix_round_mode_removal`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, fs1, rm" -> "fd, fs1"
- syntax_operands: [fd, fs1, rm] -> [fd, fs1]

Before operands part:
```text
fd, fs1, rm
```

After operands part:
```text
fd, fs1
```

Before syntax operands: `fd, fs1, rm`
After syntax operands: `fd, fs1`

### `fcvt.d.s`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Repair steps: `1`

#### `fix_round_mode_removal`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, fs1, rm" -> "fd, fs1"
- syntax_operands: [fd, fs1, rm] -> [fd, fs1]

Before operands part:
```text
fd, fs1, rm
```

After operands part:
```text
fd, fs1
```

Before syntax operands: `fd, fs1, rm`
After syntax operands: `fd, fs1`

### `fcvt.d.w`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Repair steps: `1`

#### `fix_round_mode_removal`

- operands: [xs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, xs1, rm" -> "fd, xs1"
- syntax_operands: [fd, rm, xs1] -> [fd, xs1]

Before operands part:
```text
fd, xs1, rm
```

After operands part:
```text
fd, xs1
```

Before syntax operands: `fd, rm, xs1`
After syntax operands: `fd, xs1`

### `fcvt.d.wu`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Repair steps: `1`

#### `fix_round_mode_removal`

- operands: [xs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, xs1, rm" -> "fd, xs1"
- syntax_operands: [fd, rm, xs1] -> [fd, xs1]

Before operands part:
```text
fd, xs1, rm
```

After operands part:
```text
fd, xs1
```

Before syntax operands: `fd, rm, xs1`
After syntax operands: `fd, xs1`

### `fcvt.q.d`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Repair steps: `1`

#### `fix_round_mode_removal`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, fs1, rm" -> "fd, fs1"
- syntax_operands: [fd, fs1, rm] -> [fd, fs1]

Before operands part:
```text
fd, fs1, rm
```

After operands part:
```text
fd, fs1
```

Before syntax operands: `fd, fs1, rm`
After syntax operands: `fd, fs1`

### `fcvt.q.h`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Repair steps: `1`

#### `fix_round_mode_removal`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, fs1, rm" -> "fd, fs1"
- syntax_operands: [fd, fs1, rm] -> [fd, fs1]

Before operands part:
```text
fd, fs1, rm
```

After operands part:
```text
fd, fs1
```

Before syntax operands: `fd, fs1, rm`
After syntax operands: `fd, fs1`

### `fcvt.q.s`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Repair steps: `1`

#### `fix_round_mode_removal`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, fs1, rm" -> "fd, fs1"
- syntax_operands: [fd, fs1, rm] -> [fd, fs1]

Before operands part:
```text
fd, fs1, rm
```

After operands part:
```text
fd, fs1
```

Before syntax operands: `fd, fs1, rm`
After syntax operands: `fd, fs1`

### `fcvt.q.w`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Repair steps: `1`

#### `fix_round_mode_removal`

- operands: [xs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, xs1, rm" -> "fd, xs1"
- syntax_operands: [fd, rm, xs1] -> [fd, xs1]

Before operands part:
```text
fd, xs1, rm
```

After operands part:
```text
fd, xs1
```

Before syntax operands: `fd, rm, xs1`
After syntax operands: `fd, xs1`

### `fcvt.q.wu`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Repair steps: `1`

#### `fix_round_mode_removal`

- operands: [xs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, xs1, rm" -> "fd, xs1"
- syntax_operands: [fd, rm, xs1] -> [fd, xs1]

Before operands part:
```text
fd, xs1, rm
```

After operands part:
```text
fd, xs1
```

Before syntax operands: `fd, rm, xs1`
After syntax operands: `fd, xs1`

### `fcvt.s.bf16`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Repair steps: `1`

#### `fix_round_mode_removal`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, fs1, rm" -> "fd, fs1"
- syntax_operands: [fd, fs1, rm] -> [fd, fs1]

Before operands part:
```text
fd, fs1, rm
```

After operands part:
```text
fd, fs1
```

Before syntax operands: `fd, fs1, rm`
After syntax operands: `fd, fs1`

### `fcvt.s.h`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Repair steps: `1`

#### `fix_round_mode_removal`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, fs1, rm" -> "fd, fs1"
- syntax_operands: [fd, fs1, rm] -> [fd, fs1]

Before operands part:
```text
fd, fs1, rm
```

After operands part:
```text
fd, fs1
```

Before syntax operands: `fd, fs1, rm`
After syntax operands: `fd, fs1`

### `fcvtmod.w.d`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Repair steps: `1`

#### `fix_round_mode_removal`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3} restr{forbidden=[0, 2, 3, 4, 5, 6, 7]}; xd:? bits{RV32=5,RV64=5}] -> [fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]
- operands_part: "xd, fs1, rm" -> "xd, fs1"
- syntax_operands: [fs1, rm, xd] -> [fs1, xd]

Before operands part:
```text
xd, fs1, rm
```

After operands part:
```text
xd, fs1
```

Before syntax operands: `fs1, rm, xd`
After syntax operands: `fs1, xd`

### `fli.d`

- Initial assembly syntax: `Format("fd, xs1")`
- Initial syntax operands: `fd, xs1`
- Repair steps: `1`

#### `fix_fli_instruction_operands`

- operands: [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, xs1" -> "fd, uimm"
- syntax_operands: [fd, xs1] -> [fd, uimm]

Before operands part:
```text
fd, xs1
```

After operands part:
```text
fd, uimm
```

Before syntax operands: `fd, xs1`
After syntax operands: `fd, uimm`

### `fli.h`

- Initial assembly syntax: `Format("fd, xs1")`
- Initial syntax operands: `fd, xs1`
- Repair steps: `1`

#### `fix_fli_instruction_operands`

- operands: [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, xs1" -> "fd, uimm"
- syntax_operands: [fd, xs1] -> [fd, uimm]

Before operands part:
```text
fd, xs1
```

After operands part:
```text
fd, uimm
```

Before syntax operands: `fd, xs1`
After syntax operands: `fd, uimm`

### `fli.q`

- Initial assembly syntax: `Format("fd, xs1")`
- Initial syntax operands: `fd, xs1`
- Repair steps: `1`

#### `fix_fli_instruction_operands`

- operands: [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, xs1" -> "fd, uimm"
- syntax_operands: [fd, xs1] -> [fd, uimm]

Before operands part:
```text
fd, xs1
```

After operands part:
```text
fd, uimm
```

Before syntax operands: `fd, xs1`
After syntax operands: `fd, uimm`

### `fli.s`

- Initial assembly syntax: `Format("fd, xs1")`
- Initial syntax operands: `fd, xs1`
- Repair steps: `1`

#### `fix_fli_instruction_operands`

- operands: [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, xs1" -> "fd, uimm"
- syntax_operands: [fd, xs1] -> [fd, uimm]

Before operands part:
```text
fd, xs1
```

After operands part:
```text
fd, uimm
```

Before syntax operands: `fd, xs1`
After syntax operands: `fd, uimm`

### `flq`

- Initial assembly syntax: `Format("fd, xs1, imm")`
- Initial syntax operands: `fd, imm, xs1`
- Repair steps: `1`

#### `fix_floating_point_load_store_addressing`

- operands_part: "fd, xs1, imm" -> "fd, imm(xs1)"

Before operands part:
```text
fd, xs1, imm
```

After operands part:
```text
fd, imm(xs1)
```


### `fltq.q`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Repair steps: `1`

#### `fix_floating_point_register_errors`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]
- operands_part: "fd, fs1, fs2" -> "xd, fs1, fs2"
- syntax_operands: [fd, fs1, fs2] -> [fs1, fs2, xd]

Before operands part:
```text
fd, fs1, fs2
```

After operands part:
```text
xd, fs1, fs2
```

Before syntax operands: `fd, fs1, fs2`
After syntax operands: `fs1, fs2, xd`

### `hfence.gvma`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

### `hfence.vvma`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

### `hinval.gvma`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

### `hinval.vvma`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

### `hlv.b`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `fix_hypervisor_load_store_instructions`

- operands_part: "xd, xs1" -> "xd, 0(xs1)"

Before operands part:
```text
xd, xs1
```

After operands part:
```text
xd, 0(xs1)
```


### `hlv.bu`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `fix_hypervisor_load_store_instructions`

- operands_part: "xd, xs1" -> "xd, 0(xs1)"

Before operands part:
```text
xd, xs1
```

After operands part:
```text
xd, 0(xs1)
```


### `hlv.d`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `fix_hypervisor_load_store_instructions`

- operands_part: "xd, xs1" -> "xd, 0(xs1)"

Before operands part:
```text
xd, xs1
```

After operands part:
```text
xd, 0(xs1)
```


### `hlv.h`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `fix_hypervisor_load_store_instructions`

- operands_part: "xd, xs1" -> "xd, 0(xs1)"

Before operands part:
```text
xd, xs1
```

After operands part:
```text
xd, 0(xs1)
```


### `hlv.hu`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `fix_hypervisor_load_store_instructions`

- operands_part: "xd, xs1" -> "xd, 0(xs1)"

Before operands part:
```text
xd, xs1
```

After operands part:
```text
xd, 0(xs1)
```


### `hlv.w`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `fix_hypervisor_load_store_instructions`

- operands_part: "xd, xs1" -> "xd, 0(xs1)"

Before operands part:
```text
xd, xs1
```

After operands part:
```text
xd, 0(xs1)
```


### `hlv.wu`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `fix_hypervisor_load_store_instructions`

- operands_part: "xd, xs1" -> "xd, 0(xs1)"

Before operands part:
```text
xd, xs1
```

After operands part:
```text
xd, 0(xs1)
```


### `hlvx.hu`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `fix_hypervisor_load_store_instructions`

- operands_part: "xd, xs1" -> "xd, 0(xs1)"

Before operands part:
```text
xd, xs1
```

After operands part:
```text
xd, 0(xs1)
```


### `hlvx.wu`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `fix_hypervisor_load_store_instructions`

- operands_part: "xd, xs1" -> "xd, 0(xs1)"

Before operands part:
```text
xd, xs1
```

After operands part:
```text
xd, 0(xs1)
```


### `hsv.b`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `fix_hypervisor_load_store_instructions`

- operands_part: "xs1, xs2" -> "xs2, 0(xs1)"

Before operands part:
```text
xs1, xs2
```

After operands part:
```text
xs2, 0(xs1)
```


### `hsv.d`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}]

#### `fix_hypervisor_load_store_instructions`

- operands_part: "xs1, xs2" -> "xs2, 0(xs1)"

Before operands part:
```text
xs1, xs2
```

After operands part:
```text
xs2, 0(xs1)
```


### `hsv.h`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `fix_hypervisor_load_store_instructions`

- operands_part: "xs1, xs2" -> "xs2, 0(xs1)"

Before operands part:
```text
xs1, xs2
```

After operands part:
```text
xs2, 0(xs1)
```


### `hsv.w`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `fix_hypervisor_load_store_instructions`

- operands_part: "xs1, xs2" -> "xs2, 0(xs1)"

Before operands part:
```text
xs1, xs2
```

After operands part:
```text
xs2, 0(xs1)
```


### `ld`

- Initial assembly syntax: `Format("rd, offset(rs1)")`
- Initial syntax operands: `offset, rd, rs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=5,RV64=5} restr{multiple_of=2}; rs1:? bits{RV32=5,RV64=5}; imm:? bits{RV32=12,RV64=12}] -> [rd:? bits{RV32=5,RV64=5} restr{multiple_of=2}; rs1:? bits{RV32=5,RV64=5}; offset:? bits{RV32=12,RV64=12}]

### `lpad`

- Initial assembly syntax: `Format("imm")`
- Initial syntax operands: `imm`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=20,RV64=20} restr{multiple_of=4096}] -> [uimm:? bits{RV32=20,RV64=20} restr{multiple_of=4096}]
- operands_part: "imm" -> "uimm"
- syntax_operands: [imm] -> [uimm]

Before operands part:
```text
imm
```

After operands part:
```text
uimm
```

Before syntax operands: `imm`
After syntax operands: `uimm`

### `lr.w`

- Initial assembly syntax: `Format("xd, (xs1)")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1} restr{multiple_of=2}; rl:? bits{RV32=1,RV64=1} restr{multiple_of=2}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1} restr{multiple_of=2}; rl:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `lui`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=20,RV64=20} restr{multiple_of=4096}; xd:? bits{RV32=5,RV64=5}] -> [uimm:? bits{RV32=20,RV64=20} restr{multiple_of=4096}; xd:? bits{RV32=5,RV64=5}]
- operands_part: "xd, imm" -> "xd, uimm"
- syntax_operands: [imm, xd] -> [uimm, xd]

Before operands part:
```text
xd, imm
```

After operands part:
```text
xd, uimm
```

Before syntax operands: `imm, xd`
After syntax operands: `uimm, xd`

### `max`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `maxu`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `min`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `minu`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `mul`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `mulh`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `mulhsu`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `mulhu`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `mulw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `orc.b`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `orn`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `pack`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `packh`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `packw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `rem`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `remu`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `remuw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `remw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `rev8`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xd:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

### `rol`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `rolw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `ror`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `rori`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; rs1:? bits{RV32=5,RV64=5}] -> [xd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; xs1:? bits{RV32=5,RV64=5}]

### `roriw`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [shamt:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [shamt:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `rorw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `sd`

- Initial assembly syntax: `Format("xs2, offset(xs1)")`
- Initial syntax operands: `offset, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [xs1:? bits{RV32=5,RV64=5}; xs2:? bits{RV32=5,RV64=5} restr{multiple_of=2}; imm:? bits{RV32=12,RV64=12}] -> [xs1:? bits{RV32=5,RV64=5}; xs2:? bits{RV32=5,RV64=5} restr{multiple_of=2}; offset:? bits{RV32=12,RV64=12}]

### `sd.rl`

- Initial assembly syntax: `Format("xs2, (xs1)")`
- Initial syntax operands: `xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

### `sext.b`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `sext.h`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `sfence.vma`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

### `sh.rl`

- Initial assembly syntax: `Format("xs2, (xs1)")`
- Initial syntax operands: `xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

### `sh1add`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `sh1add.uw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `sh2add`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `sh2add.uw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `sh3add`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `sh3add.uw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `sha256sig0`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `sha256sig1`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `sha256sum0`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `sha256sum1`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `sha512sig0`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `sha512sig0h`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

### `sha512sig0l`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

### `sha512sig1`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `sha512sig1h`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

### `sha512sig1l`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

### `sha512sum0`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `sha512sum0r`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

### `sha512sum1`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `sha512sum1r`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

### `sinval.vma`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

### `slli.uw`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [shamt:? bits{RV64=6}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [shamt:? bits{RV64=6}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `sm3p0`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `sm3p1`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `sm4ed`

- Initial assembly syntax: `Format("xd, xs1, xs2, bs")`
- Initial syntax operands: `bs, xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [bs:? bits{RV32=2,RV64=2}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [bs:? bits{RV32=2,RV64=2}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `sm4ks`

- Initial assembly syntax: `Format("xd, xs1, xs2, bs")`
- Initial syntax operands: `bs, xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [bs:? bits{RV32=2,RV64=2}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [bs:? bits{RV32=2,RV64=2}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `ssamoswap.d`

- Initial assembly syntax: `Format("xd, xs2, xs1")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `fix_isabase_error_instructions`

- isa_bases: RV32|RV64 -> RV64
- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

### `ssamoswap.w`

- Initial assembly syntax: `Format("xd, xs2, xs1")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `fix_isabase_error_instructions`

- isa_bases: RV32|RV64 -> RV32
- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1}; rl:? bits{RV32=1}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

### `sw.rl`

- Initial assembly syntax: `Format("xs2, (xs1)")`
- Initial syntax operands: `xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

### `unzip`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

### `vadc.vim`

- Initial assembly syntax: `Format("vd, vs2, imm, v0")`
- Initial syntax operands: `imm, v0, vd, vs2`
- Repair steps: `1`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [imm, v0, vd, vs2] -> [imm, vd, vs2]
Before syntax operands: `imm, v0, vd, vs2`
After syntax operands: `imm, vd, vs2`

### `vadc.vvm`

- Initial assembly syntax: `Format("vd, vs2, vs1, v0")`
- Initial syntax operands: `v0, vd, vs1, vs2`
- Repair steps: `1`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs1, vs2] -> [vd, vs1, vs2]
Before syntax operands: `v0, vd, vs1, vs2`
After syntax operands: `vd, vs1, vs2`

### `vadc.vxm`

- Initial assembly syntax: `Format("vd, vs2, xs1, v0")`
- Initial syntax operands: `v0, vd, vs2, xs1`
- Repair steps: `1`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs2, xs1] -> [vd, vs2, xs1]
Before syntax operands: `v0, vd, vs2, xs1`
After syntax operands: `vd, vs2, xs1`

### `vaeskf1.vi`

- Initial assembly syntax: `Format("vd, vs2, imm")`
- Initial syntax operands: `imm, vd, vs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [vs2:? bits{RV32=5,RV64=5}; zimm5:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

#### `fix_uimm_instead_of_imm`

- operands: [vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm" -> "vd, vs2, uimm"
- syntax_operands: [imm, vd, vs2] -> [uimm, vd, vs2]

Before operands part:
```text
vd, vs2, imm
```

After operands part:
```text
vd, vs2, uimm
```

Before syntax operands: `imm, vd, vs2`
After syntax operands: `uimm, vd, vs2`

### `vaeskf2.vi`

- Initial assembly syntax: `Format("vd, vs2, imm")`
- Initial syntax operands: `imm, vd, vs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [vs2:? bits{RV32=5,RV64=5}; zimm5:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

#### `fix_uimm_instead_of_imm`

- operands: [vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm" -> "vd, vs2, uimm"
- syntax_operands: [imm, vd, vs2] -> [uimm, vd, vs2]

Before operands part:
```text
vd, vs2, imm
```

After operands part:
```text
vd, vs2, uimm
```

Before syntax operands: `imm, vd, vs2`
After syntax operands: `uimm, vd, vs2`

### `vandn.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

### `vclmul.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

### `vclmulh.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

### `vcpop.m`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Repair steps: `1`

#### `fix_vector_register_errors_wrapper`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, vm" -> "xd, vs2, vm"
- syntax_operands: [vd, vm, vs2] -> [vm, vs2, xd]

Before operands part:
```text
vd, vs2, vm
```

After operands part:
```text
xd, vs2, vm
```

Before syntax operands: `vd, vm, vs2`
After syntax operands: `vm, vs2, xd`

### `vfmerge.vfm`

- Initial assembly syntax: `Format("vd, vs2, fs1, v0")`
- Initial syntax operands: `fs1, v0, vd, vs2`
- Repair steps: `1`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [fs1, v0, vd, vs2] -> [fs1, vd, vs2]
Before syntax operands: `fs1, v0, vd, vs2`
After syntax operands: `fs1, vd, vs2`

### `vfwmaccbf16.vf`

- Initial assembly syntax: `Format("vd, fs1, vs2, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

### `vlsseg6e8.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

### `vmadc.vim`

- Initial assembly syntax: `Format("vd, vs2, imm, v0")`
- Initial syntax operands: `imm, v0, vd, vs2`
- Repair steps: `1`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [imm, v0, vd, vs2] -> [imm, vd, vs2]
Before syntax operands: `imm, v0, vd, vs2`
After syntax operands: `imm, vd, vs2`

### `vmadc.vvm`

- Initial assembly syntax: `Format("vd, vs2, vs1, v0")`
- Initial syntax operands: `v0, vd, vs1, vs2`
- Repair steps: `1`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs1, vs2] -> [vd, vs1, vs2]
Before syntax operands: `v0, vd, vs1, vs2`
After syntax operands: `vd, vs1, vs2`

### `vmadc.vxm`

- Initial assembly syntax: `Format("vd, vs2, xs1, v0")`
- Initial syntax operands: `v0, vd, vs2, xs1`
- Repair steps: `1`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs2, xs1] -> [vd, vs2, xs1]
Before syntax operands: `v0, vd, vs2, xs1`
After syntax operands: `vd, vs2, xs1`

### `vmerge.vim`

- Initial assembly syntax: `Format("vd, vs2, imm, v0")`
- Initial syntax operands: `imm, v0, vd, vs2`
- Repair steps: `1`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [imm, v0, vd, vs2] -> [imm, vd, vs2]
Before syntax operands: `imm, v0, vd, vs2`
After syntax operands: `imm, vd, vs2`

### `vmerge.vvm`

- Initial assembly syntax: `Format("vd, vs2, vs1, v0")`
- Initial syntax operands: `v0, vd, vs1, vs2`
- Repair steps: `1`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs1, vs2] -> [vd, vs1, vs2]
Before syntax operands: `v0, vd, vs1, vs2`
After syntax operands: `vd, vs1, vs2`

### `vmerge.vxm`

- Initial assembly syntax: `Format("vd, vs2, xs1, v0")`
- Initial syntax operands: `v0, vd, vs2, xs1`
- Repair steps: `1`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs2, xs1] -> [vd, vs2, xs1]
Before syntax operands: `v0, vd, vs2, xs1`
After syntax operands: `vd, vs2, xs1`

### `vmsbc.vvm`

- Initial assembly syntax: `Format("vd, vs2, vs1, v0")`
- Initial syntax operands: `v0, vd, vs1, vs2`
- Repair steps: `1`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs1, vs2] -> [vd, vs1, vs2]
Before syntax operands: `v0, vd, vs1, vs2`
After syntax operands: `vd, vs1, vs2`

### `vmsbc.vxm`

- Initial assembly syntax: `Format("vd, vs2, xs1, v0")`
- Initial syntax operands: `v0, vd, vs2, xs1`
- Repair steps: `1`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs2, xs1] -> [vd, vs2, xs1]
Before syntax operands: `v0, vd, vs2, xs1`
After syntax operands: `vd, vs2, xs1`

### `vnclip.wi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm, vm" -> "vd, vs2, uimm, vm"
- syntax_operands: [imm, vd, vm, vs2] -> [uimm, vd, vm, vs2]

Before operands part:
```text
vd, vs2, imm, vm
```

After operands part:
```text
vd, vs2, uimm, vm
```

Before syntax operands: `imm, vd, vm, vs2`
After syntax operands: `uimm, vd, vm, vs2`

### `vnclipu.wi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm, vm" -> "vd, vs2, uimm, vm"
- syntax_operands: [imm, vd, vm, vs2] -> [uimm, vd, vm, vs2]

Before operands part:
```text
vd, vs2, imm, vm
```

After operands part:
```text
vd, vs2, uimm, vm
```

Before syntax operands: `imm, vd, vm, vs2`
After syntax operands: `uimm, vd, vm, vs2`

### `vnsra.wi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm, vm" -> "vd, vs2, uimm, vm"
- syntax_operands: [imm, vd, vm, vs2] -> [uimm, vd, vm, vs2]

Before operands part:
```text
vd, vs2, imm, vm
```

After operands part:
```text
vd, vs2, uimm, vm
```

Before syntax operands: `imm, vd, vm, vs2`
After syntax operands: `uimm, vd, vm, vs2`

### `vnsrl.wi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm, vm" -> "vd, vs2, uimm, vm"
- syntax_operands: [imm, vd, vm, vs2] -> [uimm, vd, vm, vs2]

Before operands part:
```text
vd, vs2, imm, vm
```

After operands part:
```text
vd, vs2, uimm, vm
```

Before syntax operands: `imm, vd, vm, vs2`
After syntax operands: `uimm, vd, vm, vs2`

### `vrgather.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm, vm" -> "vd, vs2, uimm, vm"
- syntax_operands: [imm, vd, vm, vs2] -> [uimm, vd, vm, vs2]

Before operands part:
```text
vd, vs2, imm, vm
```

After operands part:
```text
vd, vs2, uimm, vm
```

Before syntax operands: `imm, vd, vm, vs2`
After syntax operands: `uimm, vd, vm, vs2`

### `vrol.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

### `vror.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [imm:? bits{RV32=6,RV64=6}; vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [uimm:? bits{RV32=6,RV64=6}; vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm, vm" -> "vd, vs2, uimm, vm"
- syntax_operands: [imm, vd, vm, vs2] -> [uimm, vd, vm, vs2]

Before operands part:
```text
vd, vs2, imm, vm
```

After operands part:
```text
vd, vs2, uimm, vm
```

Before syntax operands: `imm, vd, vm, vs2`
After syntax operands: `uimm, vd, vm, vs2`

### `vror.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

### `vsbc.vvm`

- Initial assembly syntax: `Format("vd, vs2, vs1, v0")`
- Initial syntax operands: `v0, vd, vs1, vs2`
- Repair steps: `1`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs1, vs2] -> [vd, vs1, vs2]
Before syntax operands: `v0, vd, vs1, vs2`
After syntax operands: `vd, vs1, vs2`

### `vsbc.vxm`

- Initial assembly syntax: `Format("vd, vs2, xs1, v0")`
- Initial syntax operands: `v0, vd, vs2, xs1`
- Repair steps: `1`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs2, xs1] -> [vd, vs2, xs1]
Before syntax operands: `v0, vd, vs2, xs1`
After syntax operands: `vd, vs2, xs1`

### `vsetvli`

- Initial assembly syntax: `Format("xd, xs1, vtypei")`
- Initial syntax operands: `vtypei, xd, xs1`
- Repair steps: `1`

#### `fix_vsetvli_operand_names`

- operands: [xs1:? bits{RV32=11,RV64=11}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [vtypei:? bits{RV32=11,RV64=11}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `vslidedown.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm, vm" -> "vd, vs2, uimm, vm"
- syntax_operands: [imm, vd, vm, vs2] -> [uimm, vd, vm, vs2]

Before operands part:
```text
vd, vs2, imm, vm
```

After operands part:
```text
vd, vs2, uimm, vm
```

Before syntax operands: `imm, vd, vm, vs2`
After syntax operands: `uimm, vd, vm, vs2`

### `vslideup.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm, vm" -> "vd, vs2, uimm, vm"
- syntax_operands: [imm, vd, vm, vs2] -> [uimm, vd, vm, vs2]

Before operands part:
```text
vd, vs2, imm, vm
```

After operands part:
```text
vd, vs2, uimm, vm
```

Before syntax operands: `imm, vd, vm, vs2`
After syntax operands: `uimm, vd, vm, vs2`

### `vsll.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm, vm" -> "vd, vs2, uimm, vm"
- syntax_operands: [imm, vd, vm, vs2] -> [uimm, vd, vm, vs2]

Before operands part:
```text
vd, vs2, imm, vm
```

After operands part:
```text
vd, vs2, uimm, vm
```

Before syntax operands: `imm, vd, vm, vs2`
After syntax operands: `uimm, vd, vm, vs2`

### `vsm3c.vi`

- Initial assembly syntax: `Format("vd, vs2, imm")`
- Initial syntax operands: `imm, vd, vs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [vs2:? bits{RV32=5,RV64=5}; zimm5:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

#### `fix_uimm_instead_of_imm`

- operands: [vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm" -> "vd, vs2, uimm"
- syntax_operands: [imm, vd, vs2] -> [uimm, vd, vs2]

Before operands part:
```text
vd, vs2, imm
```

After operands part:
```text
vd, vs2, uimm
```

Before syntax operands: `imm, vd, vs2`
After syntax operands: `uimm, vd, vs2`

### `vsm4k.vi`

- Initial assembly syntax: `Format("vd, vs2, imm")`
- Initial syntax operands: `imm, vd, vs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [vs2:? bits{RV32=5,RV64=5}; zimm5:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

#### `fix_uimm_instead_of_imm`

- operands: [vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm" -> "vd, vs2, uimm"
- syntax_operands: [imm, vd, vs2] -> [uimm, vd, vs2]

Before operands part:
```text
vd, vs2, imm
```

After operands part:
```text
vd, vs2, uimm
```

Before syntax operands: `imm, vd, vs2`
After syntax operands: `uimm, vd, vs2`

### `vsra.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm, vm" -> "vd, vs2, uimm, vm"
- syntax_operands: [imm, vd, vm, vs2] -> [uimm, vd, vm, vs2]

Before operands part:
```text
vd, vs2, imm, vm
```

After operands part:
```text
vd, vs2, uimm, vm
```

Before syntax operands: `imm, vd, vm, vs2`
After syntax operands: `uimm, vd, vm, vs2`

### `vsrl.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm, vm" -> "vd, vs2, uimm, vm"
- syntax_operands: [imm, vd, vm, vs2] -> [uimm, vd, vm, vs2]

Before operands part:
```text
vd, vs2, imm, vm
```

After operands part:
```text
vd, vs2, uimm, vm
```

Before syntax operands: `imm, vd, vm, vs2`
After syntax operands: `uimm, vd, vm, vs2`

### `vssra.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm, vm" -> "vd, vs2, uimm, vm"
- syntax_operands: [imm, vd, vm, vs2] -> [uimm, vd, vm, vs2]

Before operands part:
```text
vd, vs2, imm, vm
```

After operands part:
```text
vd, vs2, uimm, vm
```

Before syntax operands: `imm, vd, vm, vs2`
After syntax operands: `uimm, vd, vm, vs2`

### `vssrl.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Repair steps: `1`

#### `fix_uimm_instead_of_imm`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm, vm" -> "vd, vs2, uimm, vm"
- syntax_operands: [imm, vd, vm, vs2] -> [uimm, vd, vm, vs2]

Before operands part:
```text
vd, vs2, imm, vm
```

After operands part:
```text
vd, vs2, uimm, vm
```

Before syntax operands: `imm, vd, vm, vs2`
After syntax operands: `uimm, vd, vm, vs2`

### `vwsll.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Repair steps: `2`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; zimm5:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

#### `fix_uimm_instead_of_imm`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]
- operands_part: "vd, vs2, imm, vm" -> "vd, vs2, uimm, vm"
- syntax_operands: [imm, vd, vm, vs2] -> [uimm, vd, vm, vs2]

Before operands part:
```text
vd, vs2, imm, vm
```

After operands part:
```text
vd, vs2, uimm, vm
```

Before syntax operands: `imm, vd, vm, vs2`
After syntax operands: `uimm, vd, vm, vs2`

### `vwsll.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

### `xnor`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `xperm4`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `xperm8`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

### `zext.h`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xd:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

### `zip`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Repair steps: `1`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

