# Fixer Audit Report

- Generated at: `2026-04-01 23:22:12`
- Input path: `/tmp/riscv-unified-db-805159a`
- JSON detail: `docs/fixer_audit_805159a/fixer_audit_report.json`
- Total instructions: `1151`
- Changed instructions: `1151`
- Unchanged instructions: `0`

## Rule Summary

| Rule | Changed Instructions |
|------|----------------------|
| `assign_operand_types` | 1125 |
| `fix_add_uw_missing_operands` | 1 |
| `fix_aes64ks1i_rnum_range` | 1 |
| `fix_c_mop_n_instruction` | 1 |
| `fix_clui_instruction` | 1 |
| `fix_cm_instructions_reg_list_stack_adj` | 4 |
| `fix_cm_mvsa01_instruction` | 1 |
| `fix_compressed_stack_adjustment_instructions` | 2 |
| `fix_fli_instruction_operands` | 4 |
| `fix_floating_point_load_store_addressing` | 1 |
| `fix_floating_point_register_errors` | 5 |
| `fix_hypervisor_load_store_instructions` | 13 |
| `fix_isabase_error_instructions` | 2 |
| `fix_round_mode_removal` | 12 |
| `fix_sp_should_not_in_final_syntax_operands` | 10 |
| `fix_uimm_instead_of_imm` | 44 |
| `fix_vector_register_errors_wrapper` | 1 |
| `fix_vector_v0_hardcoded_operands` | 14 |
| `fix_vsetvli_operand_names` | 1 |
| `generate_assembly_syntax` | 1149 |
| `reconcile_operand_names` | 217 |

## Rule Details

### `assign_operand_types`

Affected instructions: `1125`

`add`, `addi`, `addiw`, `addw`, `aes32dsi`, `aes32dsmi`, `aes32esi`, `aes32esmi`, `aes64ds`, `aes64dsm`, `aes64es`, `aes64esm`
`aes64im`, `aes64ks1i`, `aes64ks2`, `amoadd.b`, `amoadd.d`, `amoadd.h`, `amoadd.w`, `amoand.b`, `amoand.d`, `amoand.h`, `amoand.w`, `amocas.b`
`amocas.d`, `amocas.h`, `amocas.q`, `amocas.w`, `amomax.b`, `amomax.d`, `amomax.h`, `amomax.w`, `amomaxu.b`, `amomaxu.d`, `amomaxu.h`, `amomaxu.w`
`amomin.b`, `amomin.d`, `amomin.h`, `amomin.w`, `amominu.b`, `amominu.d`, `amominu.h`, `amominu.w`, `amoor.b`, `amoor.d`, `amoor.h`, `amoor.w`
`amoswap.b`, `amoswap.d`, `amoswap.h`, `amoswap.w`, `amoxor.b`, `amoxor.d`, `amoxor.h`, `amoxor.w`, `and`, `andi`, `andn`, `auipc`
`bclr`, `bclri`, `beq`, `bext`, `bexti`, `bge`, `bgeu`, `binv`, `binvi`, `blt`, `bltu`, `bne`
`brev8`, `bset`, `bseti`, `c.add`, `c.addi`, `c.addi16sp`, `c.addi4spn`, `c.addiw`, `c.addw`, `c.and`, `c.andi`, `c.beqz`
`c.bnez`, `c.fld`, `c.fldsp`, `c.flw`, `c.flwsp`, `c.fsd`, `c.fsdsp`, `c.fsw`, `c.fswsp`, `c.j`, `c.jal`, `c.jalr`
`c.jr`, `c.lbu`, `c.ld`, `c.ldsp`, `c.lh`, `c.lhu`, `c.li`, `c.lui`, `c.lw`, `c.lwsp`, `c.mop.n`, `c.mul`
`c.mv`, `c.not`, `c.or`, `c.sb`, `c.sd`, `c.sdsp`, `c.sext.b`, `c.sext.h`, `c.sh`, `c.slli`, `c.srai`, `c.srli`
`c.sub`, `c.subw`, `c.sw`, `c.swsp`, `c.xor`, `c.zext.b`, `c.zext.h`, `c.zext.w`, `cbo.clean`, `cbo.flush`, `cbo.inval`, `cbo.zero`
`clmul`, `clmulh`, `clmulr`, `clz`, `clzw`, `cm.mva01s`, `cpop`, `cpopw`, `csrrc`, `csrrci`, `csrrs`, `csrrsi`
`csrrw`, `csrrwi`, `ctz`, `ctzw`, `czero.eqz`, `czero.nez`, `div`, `divu`, `divuw`, `divw`, `fadd.d`, `fadd.h`
`fadd.q`, `fadd.s`, `fclass.d`, `fclass.h`, `fclass.q`, `fclass.s`, `fcvt.bf16.s`, `fcvt.d.h`, `fcvt.d.l`, `fcvt.d.lu`, `fcvt.d.q`, `fcvt.d.s`
`fcvt.d.w`, `fcvt.d.wu`, `fcvt.h.d`, `fcvt.h.l`, `fcvt.h.lu`, `fcvt.h.q`, `fcvt.h.s`, `fcvt.h.w`, `fcvt.h.wu`, `fcvt.l.d`, `fcvt.l.h`, `fcvt.l.q`
`fcvt.l.s`, `fcvt.lu.d`, `fcvt.lu.h`, `fcvt.lu.q`, `fcvt.lu.s`, `fcvt.q.d`, `fcvt.q.h`, `fcvt.q.l`, `fcvt.q.lu`, `fcvt.q.s`, `fcvt.q.w`, `fcvt.q.wu`
`fcvt.s.bf16`, `fcvt.s.d`, `fcvt.s.h`, `fcvt.s.l`, `fcvt.s.lu`, `fcvt.s.q`, `fcvt.s.w`, `fcvt.s.wu`, `fcvt.w.d`, `fcvt.w.h`, `fcvt.w.q`, `fcvt.w.s`
`fcvt.wu.d`, `fcvt.wu.h`, `fcvt.wu.q`, `fcvt.wu.s`, `fcvtmod.w.d`, `fdiv.d`, `fdiv.h`, `fdiv.q`, `fdiv.s`, `fence`, `fence.i`, `fence.tso`
`feq.d`, `feq.h`, `feq.q`, `feq.s`, `fld`, `fle.d`, `fle.h`, `fle.q`, `fle.s`, `fleq.d`, `fleq.h`, `fleq.q`
`fleq.s`, `flh`, `fli.d`, `fli.h`, `fli.q`, `fli.s`, `flq`, `flt.d`, `flt.h`, `flt.q`, `flt.s`, `fltq.d`
`fltq.h`, `fltq.q`, `fltq.s`, `flw`, `fmadd.d`, `fmadd.h`, `fmadd.q`, `fmadd.s`, `fmax.d`, `fmax.h`, `fmax.q`, `fmax.s`
`fmaxm.d`, `fmaxm.h`, `fmaxm.q`, `fmaxm.s`, `fmin.d`, `fmin.h`, `fmin.q`, `fmin.s`, `fminm.d`, `fminm.h`, `fminm.q`, `fminm.s`
`fmsub.d`, `fmsub.h`, `fmsub.q`, `fmsub.s`, `fmul.d`, `fmul.h`, `fmul.q`, `fmul.s`, `fmv.d.x`, `fmv.h.x`, `fmv.w.x`, `fmv.x.d`
`fmv.x.h`, `fmv.x.w`, `fmvh.x.d`, `fmvh.x.q`, `fmvp.d.x`, `fmvp.q.x`, `fnmadd.d`, `fnmadd.h`, `fnmadd.q`, `fnmadd.s`, `fnmsub.d`, `fnmsub.h`
`fnmsub.q`, `fnmsub.s`, `fround.d`, `fround.h`, `fround.q`, `fround.s`, `froundnx.d`, `froundnx.h`, `froundnx.q`, `froundnx.s`, `fsd`, `fsgnj.d`
`fsgnj.h`, `fsgnj.q`, `fsgnj.s`, `fsgnjn.d`, `fsgnjn.h`, `fsgnjn.q`, `fsgnjn.s`, `fsgnjx.d`, `fsgnjx.h`, `fsgnjx.q`, `fsgnjx.s`, `fsh`
`fsq`, `fsqrt.d`, `fsqrt.h`, `fsqrt.q`, `fsqrt.s`, `fsub.d`, `fsub.h`, `fsub.q`, `fsub.s`, `fsw`, `hfence.gvma`, `hfence.vvma`
`hinval.gvma`, `hinval.vvma`, `hlv.b`, `hlv.bu`, `hlv.d`, `hlv.h`, `hlv.hu`, `hlv.w`, `hlv.wu`, `hlvx.hu`, `hlvx.wu`, `hsv.b`
`hsv.d`, `hsv.h`, `hsv.w`, `jal`, `jalr`, `lb`, `lb.aq`, `lbu`, `ld`, `ld.aq`, `lh`, `lh.aq`
`lhu`, `lpad`, `lr.d`, `lr.w`, `lui`, `lw`, `lw.aq`, `lwu`, `max`, `maxu`, `min`, `minu`
`mop.r.n`, `mop.rr.n`, `mul`, `mulh`, `mulhsu`, `mulhu`, `mulw`, `or`, `orc.b`, `ori`, `orn`, `pack`
`packh`, `packw`, `rem`, `remu`, `remuw`, `remw`, `rev8`, `rol`, `rolw`, `ror`, `rori`, `roriw`
`rorw`, `sb`, `sb.rl`, `sc.d`, `sc.w`, `sd`, `sd.rl`, `sext.b`, `sext.h`, `sfence.vma`, `sh`, `sh.rl`
`sh1add`, `sh1add.uw`, `sh2add`, `sh2add.uw`, `sh3add`, `sh3add.uw`, `sha256sig0`, `sha256sig1`, `sha256sum0`, `sha256sum1`, `sha512sig0`, `sha512sig0h`
`sha512sig0l`, `sha512sig1`, `sha512sig1h`, `sha512sig1l`, `sha512sum0`, `sha512sum0r`, `sha512sum1`, `sha512sum1r`, `sinval.vma`, `sll`, `slli`, `slli.uw`
`slliw`, `sllw`, `slt`, `slti`, `sltiu`, `sltu`, `sm3p0`, `sm3p1`, `sm4ed`, `sm4ks`, `sra`, `srai`
`sraiw`, `sraw`, `srl`, `srli`, `srliw`, `srlw`, `ssamoswap.d`, `ssamoswap.w`, `ssrdp`, `sub`, `subw`, `sw`
`sw.rl`, `unzip`, `vaadd.vv`, `vaadd.vx`, `vaaddu.vv`, `vaaddu.vx`, `vadc.vim`, `vadc.vvm`, `vadc.vxm`, `vadd.vi`, `vadd.vv`, `vadd.vx`
`vaesdf.vs`, `vaesdf.vv`, `vaesdm.vs`, `vaesdm.vv`, `vaesef.vs`, `vaesef.vv`, `vaesem.vs`, `vaesem.vv`, `vaeskf1.vi`, `vaeskf2.vi`, `vaesz.vs`, `vand.vi`
`vand.vv`, `vand.vx`, `vandn.vv`, `vandn.vx`, `vasub.vv`, `vasub.vx`, `vasubu.vv`, `vasubu.vx`, `vbrev.v`, `vbrev8.v`, `vclmul.vv`, `vclmul.vx`
`vclmulh.vv`, `vclmulh.vx`, `vclz.v`, `vcompress.vm`, `vcpop.m`, `vcpop.v`, `vctz.v`, `vdiv.vv`, `vdiv.vx`, `vdivu.vv`, `vdivu.vx`, `vfadd.vf`
`vfadd.vv`, `vfclass.v`, `vfcvt.f.x.v`, `vfcvt.f.xu.v`, `vfcvt.rtz.x.f.v`, `vfcvt.rtz.xu.f.v`, `vfcvt.x.f.v`, `vfcvt.xu.f.v`, `vfdiv.vf`, `vfdiv.vv`, `vfirst.m`, `vfmacc.vf`
`vfmacc.vv`, `vfmadd.vf`, `vfmadd.vv`, `vfmax.vf`, `vfmax.vv`, `vfmerge.vfm`, `vfmin.vf`, `vfmin.vv`, `vfmsac.vf`, `vfmsac.vv`, `vfmsub.vf`, `vfmsub.vv`
`vfmul.vf`, `vfmul.vv`, `vfmv.f.s`, `vfmv.s.f`, `vfmv.v.f`, `vfncvt.f.f.w`, `vfncvt.f.x.w`, `vfncvt.f.xu.w`, `vfncvt.rod.f.f.w`, `vfncvt.rtz.x.f.w`, `vfncvt.rtz.xu.f.w`, `vfncvt.x.f.w`
`vfncvt.xu.f.w`, `vfncvtbf16.f.f.w`, `vfnmacc.vf`, `vfnmacc.vv`, `vfnmadd.vf`, `vfnmadd.vv`, `vfnmsac.vf`, `vfnmsac.vv`, `vfnmsub.vf`, `vfnmsub.vv`, `vfrdiv.vf`, `vfrec7.v`
`vfredmax.vs`, `vfredmin.vs`, `vfredosum.vs`, `vfredusum.vs`, `vfrsqrt7.v`, `vfrsub.vf`, `vfsgnj.vf`, `vfsgnj.vv`, `vfsgnjn.vf`, `vfsgnjn.vv`, `vfsgnjx.vf`, `vfsgnjx.vv`
`vfslide1down.vf`, `vfslide1up.vf`, `vfsqrt.v`, `vfsub.vf`, `vfsub.vv`, `vfwadd.vf`, `vfwadd.vv`, `vfwadd.wf`, `vfwadd.wv`, `vfwcvt.f.f.v`, `vfwcvt.f.x.v`, `vfwcvt.f.xu.v`
`vfwcvt.rtz.x.f.v`, `vfwcvt.rtz.xu.f.v`, `vfwcvt.x.f.v`, `vfwcvt.xu.f.v`, `vfwcvtbf16.f.f.v`, `vfwmacc.vf`, `vfwmacc.vv`, `vfwmaccbf16.vf`, `vfwmaccbf16.vv`, `vfwmsac.vf`, `vfwmsac.vv`, `vfwmul.vf`
`vfwmul.vv`, `vfwnmacc.vf`, `vfwnmacc.vv`, `vfwnmsac.vf`, `vfwnmsac.vv`, `vfwredosum.vs`, `vfwredusum.vs`, `vfwsub.vf`, `vfwsub.vv`, `vfwsub.wf`, `vfwsub.wv`, `vghsh.vv`
`vgmul.vv`, `vid.v`, `viota.m`, `vl1re16.v`, `vl1re32.v`, `vl1re64.v`, `vl1re8.v`, `vl2re16.v`, `vl2re32.v`, `vl2re64.v`, `vl2re8.v`, `vl4re16.v`
`vl4re32.v`, `vl4re64.v`, `vl4re8.v`, `vl8re16.v`, `vl8re32.v`, `vl8re64.v`, `vl8re8.v`, `vle16.v`, `vle16ff.v`, `vle32.v`, `vle32ff.v`, `vle64.v`
`vle64ff.v`, `vle8.v`, `vle8ff.v`, `vlm.v`, `vloxei16.v`, `vloxei32.v`, `vloxei64.v`, `vloxei8.v`, `vloxseg2ei16.v`, `vloxseg2ei32.v`, `vloxseg2ei64.v`, `vloxseg2ei8.v`
`vloxseg3ei16.v`, `vloxseg3ei32.v`, `vloxseg3ei64.v`, `vloxseg3ei8.v`, `vloxseg4ei16.v`, `vloxseg4ei32.v`, `vloxseg4ei64.v`, `vloxseg4ei8.v`, `vloxseg5ei16.v`, `vloxseg5ei32.v`, `vloxseg5ei64.v`, `vloxseg5ei8.v`
`vloxseg6ei16.v`, `vloxseg6ei32.v`, `vloxseg6ei64.v`, `vloxseg6ei8.v`, `vloxseg7ei16.v`, `vloxseg7ei32.v`, `vloxseg7ei64.v`, `vloxseg7ei8.v`, `vloxseg8ei16.v`, `vloxseg8ei32.v`, `vloxseg8ei64.v`, `vloxseg8ei8.v`
`vlse16.v`, `vlse32.v`, `vlse64.v`, `vlse8.v`, `vlseg2e16.v`, `vlseg2e16ff.v`, `vlseg2e32.v`, `vlseg2e32ff.v`, `vlseg2e64.v`, `vlseg2e64ff.v`, `vlseg2e8.v`, `vlseg2e8ff.v`
`vlseg3e16.v`, `vlseg3e16ff.v`, `vlseg3e32.v`, `vlseg3e32ff.v`, `vlseg3e64.v`, `vlseg3e64ff.v`, `vlseg3e8.v`, `vlseg3e8ff.v`, `vlseg4e16.v`, `vlseg4e16ff.v`, `vlseg4e32.v`, `vlseg4e32ff.v`
`vlseg4e64.v`, `vlseg4e64ff.v`, `vlseg4e8.v`, `vlseg4e8ff.v`, `vlseg5e16.v`, `vlseg5e16ff.v`, `vlseg5e32.v`, `vlseg5e32ff.v`, `vlseg5e64.v`, `vlseg5e64ff.v`, `vlseg5e8.v`, `vlseg5e8ff.v`
`vlseg6e16.v`, `vlseg6e16ff.v`, `vlseg6e32.v`, `vlseg6e32ff.v`, `vlseg6e64.v`, `vlseg6e64ff.v`, `vlseg6e8.v`, `vlseg6e8ff.v`, `vlseg7e16.v`, `vlseg7e16ff.v`, `vlseg7e32.v`, `vlseg7e32ff.v`
`vlseg7e64.v`, `vlseg7e64ff.v`, `vlseg7e8.v`, `vlseg7e8ff.v`, `vlseg8e16.v`, `vlseg8e16ff.v`, `vlseg8e32.v`, `vlseg8e32ff.v`, `vlseg8e64.v`, `vlseg8e64ff.v`, `vlseg8e8.v`, `vlseg8e8ff.v`
`vlsseg2e16.v`, `vlsseg2e32.v`, `vlsseg2e64.v`, `vlsseg2e8.v`, `vlsseg3e16.v`, `vlsseg3e32.v`, `vlsseg3e64.v`, `vlsseg3e8.v`, `vlsseg4e16.v`, `vlsseg4e32.v`, `vlsseg4e64.v`, `vlsseg4e8.v`
`vlsseg5e16.v`, `vlsseg5e32.v`, `vlsseg5e64.v`, `vlsseg5e8.v`, `vlsseg6e16.v`, `vlsseg6e32.v`, `vlsseg6e64.v`, `vlsseg6e8.v`, `vlsseg7e16.v`, `vlsseg7e32.v`, `vlsseg7e64.v`, `vlsseg7e8.v`
`vlsseg8e16.v`, `vlsseg8e32.v`, `vlsseg8e64.v`, `vlsseg8e8.v`, `vluxei16.v`, `vluxei32.v`, `vluxei64.v`, `vluxei8.v`, `vluxseg2ei16.v`, `vluxseg2ei32.v`, `vluxseg2ei64.v`, `vluxseg2ei8.v`
`vluxseg3ei16.v`, `vluxseg3ei32.v`, `vluxseg3ei64.v`, `vluxseg3ei8.v`, `vluxseg4ei16.v`, `vluxseg4ei32.v`, `vluxseg4ei64.v`, `vluxseg4ei8.v`, `vluxseg5ei16.v`, `vluxseg5ei32.v`, `vluxseg5ei64.v`, `vluxseg5ei8.v`
`vluxseg6ei16.v`, `vluxseg6ei32.v`, `vluxseg6ei64.v`, `vluxseg6ei8.v`, `vluxseg7ei16.v`, `vluxseg7ei32.v`, `vluxseg7ei64.v`, `vluxseg7ei8.v`, `vluxseg8ei16.v`, `vluxseg8ei32.v`, `vluxseg8ei64.v`, `vluxseg8ei8.v`
`vmacc.vv`, `vmacc.vx`, `vmadc.vi`, `vmadc.vim`, `vmadc.vv`, `vmadc.vvm`, `vmadc.vx`, `vmadc.vxm`, `vmadd.vv`, `vmadd.vx`, `vmand.mm`, `vmandn.mm`
`vmax.vv`, `vmax.vx`, `vmaxu.vv`, `vmaxu.vx`, `vmerge.vim`, `vmerge.vvm`, `vmerge.vxm`, `vmfeq.vf`, `vmfeq.vv`, `vmfge.vf`, `vmfgt.vf`, `vmfle.vf`
`vmfle.vv`, `vmflt.vf`, `vmflt.vv`, `vmfne.vf`, `vmfne.vv`, `vmin.vv`, `vmin.vx`, `vminu.vv`, `vminu.vx`, `vmnand.mm`, `vmnor.mm`, `vmor.mm`
`vmorn.mm`, `vmsbc.vv`, `vmsbc.vvm`, `vmsbc.vx`, `vmsbc.vxm`, `vmsbf.m`, `vmseq.vi`, `vmseq.vv`, `vmseq.vx`, `vmsgt.vi`, `vmsgt.vx`, `vmsgtu.vi`
`vmsgtu.vx`, `vmsif.m`, `vmsle.vi`, `vmsle.vv`, `vmsle.vx`, `vmsleu.vi`, `vmsleu.vv`, `vmsleu.vx`, `vmslt.vv`, `vmslt.vx`, `vmsltu.vv`, `vmsltu.vx`
`vmsne.vi`, `vmsne.vv`, `vmsne.vx`, `vmsof.m`, `vmul.vv`, `vmul.vx`, `vmulh.vv`, `vmulh.vx`, `vmulhsu.vv`, `vmulhsu.vx`, `vmulhu.vv`, `vmulhu.vx`
`vmv.s.x`, `vmv.v.i`, `vmv.v.v`, `vmv.v.x`, `vmv.x.s`, `vmv1r.v`, `vmv2r.v`, `vmv4r.v`, `vmv8r.v`, `vmxnor.mm`, `vmxor.mm`, `vnclip.wi`
`vnclip.wv`, `vnclip.wx`, `vnclipu.wi`, `vnclipu.wv`, `vnclipu.wx`, `vnmsac.vv`, `vnmsac.vx`, `vnmsub.vv`, `vnmsub.vx`, `vnsra.wi`, `vnsra.wv`, `vnsra.wx`
`vnsrl.wi`, `vnsrl.wv`, `vnsrl.wx`, `vor.vi`, `vor.vv`, `vor.vx`, `vredand.vs`, `vredmax.vs`, `vredmaxu.vs`, `vredmin.vs`, `vredminu.vs`, `vredor.vs`
`vredsum.vs`, `vredxor.vs`, `vrem.vv`, `vrem.vx`, `vremu.vv`, `vremu.vx`, `vrev8.v`, `vrgather.vi`, `vrgather.vv`, `vrgather.vx`, `vrgatherei16.vv`, `vrol.vv`
`vrol.vx`, `vror.vi`, `vror.vv`, `vror.vx`, `vrsub.vi`, `vrsub.vx`, `vs1r.v`, `vs2r.v`, `vs4r.v`, `vs8r.v`, `vsadd.vi`, `vsadd.vv`
`vsadd.vx`, `vsaddu.vi`, `vsaddu.vv`, `vsaddu.vx`, `vsbc.vvm`, `vsbc.vxm`, `vse16.v`, `vse32.v`, `vse64.v`, `vse8.v`, `vsetivli`, `vsetvl`
`vsetvli`, `vsext.vf2`, `vsext.vf4`, `vsext.vf8`, `vsha2ch.vv`, `vsha2cl.vv`, `vsha2ms.vv`, `vslide1down.vx`, `vslide1up.vx`, `vslidedown.vi`, `vslidedown.vx`, `vslideup.vi`
`vslideup.vx`, `vsll.vi`, `vsll.vv`, `vsll.vx`, `vsm.v`, `vsm3c.vi`, `vsm3me.vv`, `vsm4k.vi`, `vsm4r.vs`, `vsm4r.vv`, `vsmul.vv`, `vsmul.vx`
`vsoxei16.v`, `vsoxei32.v`, `vsoxei64.v`, `vsoxei8.v`, `vsoxseg2ei16.v`, `vsoxseg2ei32.v`, `vsoxseg2ei64.v`, `vsoxseg2ei8.v`, `vsoxseg3ei16.v`, `vsoxseg3ei32.v`, `vsoxseg3ei64.v`, `vsoxseg3ei8.v`
`vsoxseg4ei16.v`, `vsoxseg4ei32.v`, `vsoxseg4ei64.v`, `vsoxseg4ei8.v`, `vsoxseg5ei16.v`, `vsoxseg5ei32.v`, `vsoxseg5ei64.v`, `vsoxseg5ei8.v`, `vsoxseg6ei16.v`, `vsoxseg6ei32.v`, `vsoxseg6ei64.v`, `vsoxseg6ei8.v`
`vsoxseg7ei16.v`, `vsoxseg7ei32.v`, `vsoxseg7ei64.v`, `vsoxseg7ei8.v`, `vsoxseg8ei16.v`, `vsoxseg8ei32.v`, `vsoxseg8ei64.v`, `vsoxseg8ei8.v`, `vsra.vi`, `vsra.vv`, `vsra.vx`, `vsrl.vi`
`vsrl.vv`, `vsrl.vx`, `vsse16.v`, `vsse32.v`, `vsse64.v`, `vsse8.v`, `vsseg2e16.v`, `vsseg2e32.v`, `vsseg2e64.v`, `vsseg2e8.v`, `vsseg3e16.v`, `vsseg3e32.v`
`vsseg3e64.v`, `vsseg3e8.v`, `vsseg4e16.v`, `vsseg4e32.v`, `vsseg4e64.v`, `vsseg4e8.v`, `vsseg5e16.v`, `vsseg5e32.v`, `vsseg5e64.v`, `vsseg5e8.v`, `vsseg6e16.v`, `vsseg6e32.v`
`vsseg6e64.v`, `vsseg6e8.v`, `vsseg7e16.v`, `vsseg7e32.v`, `vsseg7e64.v`, `vsseg7e8.v`, `vsseg8e16.v`, `vsseg8e32.v`, `vsseg8e64.v`, `vsseg8e8.v`, `vssra.vi`, `vssra.vv`
`vssra.vx`, `vssrl.vi`, `vssrl.vv`, `vssrl.vx`, `vssseg2e16.v`, `vssseg2e32.v`, `vssseg2e64.v`, `vssseg2e8.v`, `vssseg3e16.v`, `vssseg3e32.v`, `vssseg3e64.v`, `vssseg3e8.v`
`vssseg4e16.v`, `vssseg4e32.v`, `vssseg4e64.v`, `vssseg4e8.v`, `vssseg5e16.v`, `vssseg5e32.v`, `vssseg5e64.v`, `vssseg5e8.v`, `vssseg6e16.v`, `vssseg6e32.v`, `vssseg6e64.v`, `vssseg6e8.v`
`vssseg7e16.v`, `vssseg7e32.v`, `vssseg7e64.v`, `vssseg7e8.v`, `vssseg8e16.v`, `vssseg8e32.v`, `vssseg8e64.v`, `vssseg8e8.v`, `vssub.vv`, `vssub.vx`, `vssubu.vv`, `vssubu.vx`
`vsub.vv`, `vsub.vx`, `vsuxei16.v`, `vsuxei32.v`, `vsuxei64.v`, `vsuxei8.v`, `vsuxseg2ei16.v`, `vsuxseg2ei32.v`, `vsuxseg2ei64.v`, `vsuxseg2ei8.v`, `vsuxseg3ei16.v`, `vsuxseg3ei32.v`
`vsuxseg3ei64.v`, `vsuxseg3ei8.v`, `vsuxseg4ei16.v`, `vsuxseg4ei32.v`, `vsuxseg4ei64.v`, `vsuxseg4ei8.v`, `vsuxseg5ei16.v`, `vsuxseg5ei32.v`, `vsuxseg5ei64.v`, `vsuxseg5ei8.v`, `vsuxseg6ei16.v`, `vsuxseg6ei32.v`
`vsuxseg6ei64.v`, `vsuxseg6ei8.v`, `vsuxseg7ei16.v`, `vsuxseg7ei32.v`, `vsuxseg7ei64.v`, `vsuxseg7ei8.v`, `vsuxseg8ei16.v`, `vsuxseg8ei32.v`, `vsuxseg8ei64.v`, `vsuxseg8ei8.v`, `vwadd.vv`, `vwadd.vx`
`vwadd.wv`, `vwadd.wx`, `vwaddu.vv`, `vwaddu.vx`, `vwaddu.wv`, `vwaddu.wx`, `vwmacc.vv`, `vwmacc.vx`, `vwmaccsu.vv`, `vwmaccsu.vx`, `vwmaccu.vv`, `vwmaccu.vx`
`vwmaccus.vx`, `vwmul.vv`, `vwmul.vx`, `vwmulsu.vv`, `vwmulsu.vx`, `vwmulu.vv`, `vwmulu.vx`, `vwredsum.vs`, `vwredsumu.vs`, `vwsll.vi`, `vwsll.vv`, `vwsll.vx`
`vwsub.vv`, `vwsub.vx`, `vwsub.wv`, `vwsub.wx`, `vwsubu.vv`, `vwsubu.vx`, `vwsubu.wv`, `vwsubu.wx`, `vxor.vi`, `vxor.vv`, `vxor.vx`, `vzext.vf2`
`vzext.vf4`, `vzext.vf8`, `xnor`, `xor`, `xori`, `xperm4`, `xperm8`, `zext.h`, `zip`


### `fix_add_uw_missing_operands`

Affected instructions: `1`

`add.uw`


### `fix_aes64ks1i_rnum_range`

Affected instructions: `1`

`aes64ks1i`


### `fix_c_mop_n_instruction`

Affected instructions: `1`

`c.mop.n`


### `fix_clui_instruction`

Affected instructions: `1`

`c.lui`


### `fix_cm_instructions_reg_list_stack_adj`

Affected instructions: `4`

`cm.pop`, `cm.popret`, `cm.popretz`, `cm.push`


### `fix_cm_mvsa01_instruction`

Affected instructions: `1`

`cm.mvsa01`


### `fix_compressed_stack_adjustment_instructions`

Affected instructions: `2`

`c.addi16sp`, `c.addi4spn`


### `fix_fli_instruction_operands`

Affected instructions: `4`

`fli.d`, `fli.h`, `fli.q`, `fli.s`


### `fix_floating_point_load_store_addressing`

Affected instructions: `1`

`flq`


### `fix_floating_point_register_errors`

Affected instructions: `5`

`c.fld`, `c.flw`, `c.fsd`, `c.fsw`, `fltq.q`


### `fix_hypervisor_load_store_instructions`

Affected instructions: `13`

`hlv.b`, `hlv.bu`, `hlv.d`, `hlv.h`, `hlv.hu`, `hlv.w`, `hlv.wu`, `hlvx.hu`, `hlvx.wu`, `hsv.b`, `hsv.d`, `hsv.h`
`hsv.w`


### `fix_isabase_error_instructions`

Affected instructions: `2`

`ssamoswap.d`, `ssamoswap.w`


### `fix_round_mode_removal`

Affected instructions: `12`

`fcvt.d.h`, `fcvt.d.s`, `fcvt.d.w`, `fcvt.d.wu`, `fcvt.q.d`, `fcvt.q.h`, `fcvt.q.s`, `fcvt.q.w`, `fcvt.q.wu`, `fcvt.s.bf16`, `fcvt.s.h`, `fcvtmod.w.d`


### `fix_sp_should_not_in_final_syntax_operands`

Affected instructions: `10`

`c.addi16sp`, `c.addi4spn`, `c.fldsp`, `c.flwsp`, `c.fsdsp`, `c.fswsp`, `c.ldsp`, `c.lwsp`, `c.sdsp`, `c.swsp`


### `fix_uimm_instead_of_imm`

Affected instructions: `44`

`auipc`, `c.addi4spn`, `c.fld`, `c.fldsp`, `c.flw`, `c.flwsp`, `c.fsd`, `c.fsdsp`, `c.fsw`, `c.fswsp`, `c.lbu`, `c.ld`
`c.ldsp`, `c.lh`, `c.lhu`, `c.lw`, `c.lwsp`, `c.sb`, `c.sd`, `c.sdsp`, `c.sh`, `c.sw`, `c.swsp`, `csrrwi`
`lpad`, `lui`, `vaeskf1.vi`, `vaeskf2.vi`, `vnclip.wi`, `vnclipu.wi`, `vnsra.wi`, `vnsrl.wi`, `vrgather.vi`, `vror.vi`, `vslidedown.vi`, `vslideup.vi`
`vsll.vi`, `vsm3c.vi`, `vsm4k.vi`, `vsra.vi`, `vsrl.vi`, `vssra.vi`, `vssrl.vi`, `vwsll.vi`


### `fix_vector_register_errors_wrapper`

Affected instructions: `1`

`vcpop.m`


### `fix_vector_v0_hardcoded_operands`

Affected instructions: `14`

`vadc.vim`, `vadc.vvm`, `vadc.vxm`, `vfmerge.vfm`, `vmadc.vim`, `vmadc.vvm`, `vmadc.vxm`, `vmerge.vim`, `vmerge.vvm`, `vmerge.vxm`, `vmsbc.vvm`, `vmsbc.vxm`
`vsbc.vvm`, `vsbc.vxm`


### `fix_vsetvli_operand_names`

Affected instructions: `1`

`vsetvli`


### `generate_assembly_syntax`

Affected instructions: `1149`

`add`, `add.uw`, `addi`, `addiw`, `addw`, `aes32dsi`, `aes32dsmi`, `aes32esi`, `aes32esmi`, `aes64ds`, `aes64dsm`, `aes64es`
`aes64esm`, `aes64im`, `aes64ks1i`, `aes64ks2`, `amoadd.b`, `amoadd.d`, `amoadd.h`, `amoadd.w`, `amoand.b`, `amoand.d`, `amoand.h`, `amoand.w`
`amocas.b`, `amocas.d`, `amocas.h`, `amocas.q`, `amocas.w`, `amomax.b`, `amomax.d`, `amomax.h`, `amomax.w`, `amomaxu.b`, `amomaxu.d`, `amomaxu.h`
`amomaxu.w`, `amomin.b`, `amomin.d`, `amomin.h`, `amomin.w`, `amominu.b`, `amominu.d`, `amominu.h`, `amominu.w`, `amoor.b`, `amoor.d`, `amoor.h`
`amoor.w`, `amoswap.b`, `amoswap.d`, `amoswap.h`, `amoswap.w`, `amoxor.b`, `amoxor.d`, `amoxor.h`, `amoxor.w`, `and`, `andi`, `andn`
`auipc`, `bclr`, `bclri`, `beq`, `bext`, `bexti`, `bge`, `bgeu`, `binv`, `binvi`, `blt`, `bltu`
`bne`, `brev8`, `bset`, `bseti`, `c.add`, `c.addi`, `c.addi16sp`, `c.addi4spn`, `c.addiw`, `c.addw`, `c.and`, `c.andi`
`c.beqz`, `c.bnez`, `c.ebreak`, `c.fld`, `c.fldsp`, `c.flw`, `c.flwsp`, `c.fsd`, `c.fsdsp`, `c.fsw`, `c.fswsp`, `c.j`
`c.jal`, `c.jalr`, `c.jr`, `c.lbu`, `c.ld`, `c.ldsp`, `c.lh`, `c.lhu`, `c.li`, `c.lui`, `c.lw`, `c.lwsp`
`c.mop.n`, `c.mul`, `c.mv`, `c.nop`, `c.not`, `c.or`, `c.sb`, `c.sd`, `c.sdsp`, `c.sext.b`, `c.sext.h`, `c.sh`
`c.slli`, `c.srai`, `c.srli`, `c.sub`, `c.subw`, `c.sw`, `c.swsp`, `c.xor`, `c.zext.b`, `c.zext.h`, `c.zext.w`, `cbo.clean`
`cbo.flush`, `cbo.inval`, `cbo.zero`, `clmul`, `clmulh`, `clmulr`, `clz`, `clzw`, `cm.mva01s`, `cm.mvsa01`, `cm.pop`, `cm.popret`
`cm.popretz`, `cm.push`, `cpop`, `cpopw`, `csrrc`, `csrrci`, `csrrs`, `csrrsi`, `csrrw`, `csrrwi`, `ctz`, `ctzw`
`czero.eqz`, `czero.nez`, `div`, `divu`, `divuw`, `divw`, `dret`, `ebreak`, `ecall`, `fadd.d`, `fadd.h`, `fadd.q`
`fadd.s`, `fclass.d`, `fclass.h`, `fclass.q`, `fclass.s`, `fcvt.bf16.s`, `fcvt.d.h`, `fcvt.d.l`, `fcvt.d.lu`, `fcvt.d.q`, `fcvt.d.s`, `fcvt.d.w`
`fcvt.d.wu`, `fcvt.h.d`, `fcvt.h.l`, `fcvt.h.lu`, `fcvt.h.q`, `fcvt.h.s`, `fcvt.h.w`, `fcvt.h.wu`, `fcvt.l.d`, `fcvt.l.h`, `fcvt.l.q`, `fcvt.l.s`
`fcvt.lu.d`, `fcvt.lu.h`, `fcvt.lu.q`, `fcvt.lu.s`, `fcvt.q.d`, `fcvt.q.h`, `fcvt.q.l`, `fcvt.q.lu`, `fcvt.q.s`, `fcvt.q.w`, `fcvt.q.wu`, `fcvt.s.bf16`
`fcvt.s.d`, `fcvt.s.h`, `fcvt.s.l`, `fcvt.s.lu`, `fcvt.s.q`, `fcvt.s.w`, `fcvt.s.wu`, `fcvt.w.d`, `fcvt.w.h`, `fcvt.w.q`, `fcvt.w.s`, `fcvt.wu.d`
`fcvt.wu.h`, `fcvt.wu.q`, `fcvt.wu.s`, `fcvtmod.w.d`, `fdiv.d`, `fdiv.h`, `fdiv.q`, `fdiv.s`, `fence`, `fence.i`, `fence.tso`, `feq.d`
`feq.h`, `feq.q`, `feq.s`, `fld`, `fle.d`, `fle.h`, `fle.q`, `fle.s`, `fleq.d`, `fleq.h`, `fleq.q`, `fleq.s`
`flh`, `fli.d`, `fli.h`, `fli.q`, `fli.s`, `flq`, `flt.d`, `flt.h`, `flt.q`, `flt.s`, `fltq.d`, `fltq.h`
`fltq.q`, `fltq.s`, `flw`, `fmadd.d`, `fmadd.h`, `fmadd.q`, `fmadd.s`, `fmax.d`, `fmax.h`, `fmax.q`, `fmax.s`, `fmaxm.d`
`fmaxm.h`, `fmaxm.q`, `fmaxm.s`, `fmin.d`, `fmin.h`, `fmin.q`, `fmin.s`, `fminm.d`, `fminm.h`, `fminm.q`, `fminm.s`, `fmsub.d`
`fmsub.h`, `fmsub.q`, `fmsub.s`, `fmul.d`, `fmul.h`, `fmul.q`, `fmul.s`, `fmv.d.x`, `fmv.h.x`, `fmv.w.x`, `fmv.x.d`, `fmv.x.h`
`fmv.x.w`, `fmvh.x.d`, `fmvh.x.q`, `fmvp.d.x`, `fmvp.q.x`, `fnmadd.d`, `fnmadd.h`, `fnmadd.q`, `fnmadd.s`, `fnmsub.d`, `fnmsub.h`, `fnmsub.q`
`fnmsub.s`, `fround.d`, `fround.h`, `fround.q`, `fround.s`, `froundnx.d`, `froundnx.h`, `froundnx.q`, `froundnx.s`, `fsd`, `fsgnj.d`, `fsgnj.h`
`fsgnj.q`, `fsgnj.s`, `fsgnjn.d`, `fsgnjn.h`, `fsgnjn.q`, `fsgnjn.s`, `fsgnjx.d`, `fsgnjx.h`, `fsgnjx.q`, `fsgnjx.s`, `fsh`, `fsq`
`fsqrt.d`, `fsqrt.h`, `fsqrt.q`, `fsqrt.s`, `fsub.d`, `fsub.h`, `fsub.q`, `fsub.s`, `fsw`, `hfence.gvma`, `hfence.vvma`, `hinval.gvma`
`hinval.vvma`, `hlv.b`, `hlv.bu`, `hlv.d`, `hlv.h`, `hlv.hu`, `hlv.w`, `hlv.wu`, `hlvx.hu`, `hlvx.wu`, `hsv.b`, `hsv.d`
`hsv.h`, `hsv.w`, `jal`, `jalr`, `lb`, `lb.aq`, `lbu`, `ld`, `ld.aq`, `lh`, `lh.aq`, `lhu`
`lpad`, `lr.d`, `lr.w`, `lui`, `lw`, `lw.aq`, `lwu`, `max`, `maxu`, `min`, `minu`, `mnret`
`mop.r.n`, `mop.rr.n`, `mret`, `mul`, `mulh`, `mulhsu`, `mulhu`, `mulw`, `or`, `orc.b`, `ori`, `orn`
`pack`, `packh`, `packw`, `rem`, `remu`, `remuw`, `remw`, `rev8`, `rol`, `rolw`, `ror`, `rori`
`roriw`, `rorw`, `sb`, `sb.rl`, `sc.d`, `sc.w`, `sctrclr`, `sd`, `sd.rl`, `sext.b`, `sext.h`, `sfence.inval.ir`
`sfence.vma`, `sfence.w.inval`, `sh`, `sh.rl`, `sh1add`, `sh1add.uw`, `sh2add`, `sh2add.uw`, `sh3add`, `sh3add.uw`, `sha256sig0`, `sha256sig1`
`sha256sum0`, `sha256sum1`, `sha512sig0`, `sha512sig0h`, `sha512sig0l`, `sha512sig1`, `sha512sig1h`, `sha512sig1l`, `sha512sum0`, `sha512sum0r`, `sha512sum1`, `sha512sum1r`
`sinval.vma`, `sll`, `slli`, `slli.uw`, `slliw`, `sllw`, `slt`, `slti`, `sltiu`, `sltu`, `sm3p0`, `sm3p1`
`sm4ed`, `sm4ks`, `sra`, `srai`, `sraiw`, `sraw`, `sret`, `srl`, `srli`, `srliw`, `srlw`, `ssamoswap.d`
`ssamoswap.w`, `sspopchk.x1`, `sspopchk.x5`, `sspush.x1`, `sspush.x5`, `ssrdp`, `sub`, `subw`, `sw`, `sw.rl`, `unzip`, `vaadd.vv`
`vaadd.vx`, `vaaddu.vv`, `vaaddu.vx`, `vadc.vim`, `vadc.vvm`, `vadc.vxm`, `vadd.vi`, `vadd.vv`, `vadd.vx`, `vaesdf.vs`, `vaesdf.vv`, `vaesdm.vs`
`vaesdm.vv`, `vaesef.vs`, `vaesef.vv`, `vaesem.vs`, `vaesem.vv`, `vaeskf1.vi`, `vaeskf2.vi`, `vaesz.vs`, `vand.vi`, `vand.vv`, `vand.vx`, `vandn.vv`
`vandn.vx`, `vasub.vv`, `vasub.vx`, `vasubu.vv`, `vasubu.vx`, `vbrev.v`, `vbrev8.v`, `vclmul.vv`, `vclmul.vx`, `vclmulh.vv`, `vclmulh.vx`, `vclz.v`
`vcompress.vm`, `vcpop.m`, `vcpop.v`, `vctz.v`, `vdiv.vv`, `vdiv.vx`, `vdivu.vv`, `vdivu.vx`, `vfadd.vf`, `vfadd.vv`, `vfclass.v`, `vfcvt.f.x.v`
`vfcvt.f.xu.v`, `vfcvt.rtz.x.f.v`, `vfcvt.rtz.xu.f.v`, `vfcvt.x.f.v`, `vfcvt.xu.f.v`, `vfdiv.vf`, `vfdiv.vv`, `vfirst.m`, `vfmacc.vf`, `vfmacc.vv`, `vfmadd.vf`, `vfmadd.vv`
`vfmax.vf`, `vfmax.vv`, `vfmerge.vfm`, `vfmin.vf`, `vfmin.vv`, `vfmsac.vf`, `vfmsac.vv`, `vfmsub.vf`, `vfmsub.vv`, `vfmul.vf`, `vfmul.vv`, `vfmv.f.s`
`vfmv.s.f`, `vfmv.v.f`, `vfncvt.f.f.w`, `vfncvt.f.x.w`, `vfncvt.f.xu.w`, `vfncvt.rod.f.f.w`, `vfncvt.rtz.x.f.w`, `vfncvt.rtz.xu.f.w`, `vfncvt.x.f.w`, `vfncvt.xu.f.w`, `vfncvtbf16.f.f.w`, `vfnmacc.vf`
`vfnmacc.vv`, `vfnmadd.vf`, `vfnmadd.vv`, `vfnmsac.vf`, `vfnmsac.vv`, `vfnmsub.vf`, `vfnmsub.vv`, `vfrdiv.vf`, `vfrec7.v`, `vfredmax.vs`, `vfredmin.vs`, `vfredosum.vs`
`vfredusum.vs`, `vfrsqrt7.v`, `vfrsub.vf`, `vfsgnj.vf`, `vfsgnj.vv`, `vfsgnjn.vf`, `vfsgnjn.vv`, `vfsgnjx.vf`, `vfsgnjx.vv`, `vfslide1down.vf`, `vfslide1up.vf`, `vfsqrt.v`
`vfsub.vf`, `vfsub.vv`, `vfwadd.vf`, `vfwadd.vv`, `vfwadd.wf`, `vfwadd.wv`, `vfwcvt.f.f.v`, `vfwcvt.f.x.v`, `vfwcvt.f.xu.v`, `vfwcvt.rtz.x.f.v`, `vfwcvt.rtz.xu.f.v`, `vfwcvt.x.f.v`
`vfwcvt.xu.f.v`, `vfwcvtbf16.f.f.v`, `vfwmacc.vf`, `vfwmacc.vv`, `vfwmaccbf16.vf`, `vfwmaccbf16.vv`, `vfwmsac.vf`, `vfwmsac.vv`, `vfwmul.vf`, `vfwmul.vv`, `vfwnmacc.vf`, `vfwnmacc.vv`
`vfwnmsac.vf`, `vfwnmsac.vv`, `vfwredosum.vs`, `vfwredusum.vs`, `vfwsub.vf`, `vfwsub.vv`, `vfwsub.wf`, `vfwsub.wv`, `vghsh.vv`, `vgmul.vv`, `vid.v`, `viota.m`
`vl1re16.v`, `vl1re32.v`, `vl1re64.v`, `vl1re8.v`, `vl2re16.v`, `vl2re32.v`, `vl2re64.v`, `vl2re8.v`, `vl4re16.v`, `vl4re32.v`, `vl4re64.v`, `vl4re8.v`
`vl8re16.v`, `vl8re32.v`, `vl8re64.v`, `vl8re8.v`, `vle16.v`, `vle16ff.v`, `vle32.v`, `vle32ff.v`, `vle64.v`, `vle64ff.v`, `vle8.v`, `vle8ff.v`
`vlm.v`, `vloxei16.v`, `vloxei32.v`, `vloxei64.v`, `vloxei8.v`, `vloxseg2ei16.v`, `vloxseg2ei32.v`, `vloxseg2ei64.v`, `vloxseg2ei8.v`, `vloxseg3ei16.v`, `vloxseg3ei32.v`, `vloxseg3ei64.v`
`vloxseg3ei8.v`, `vloxseg4ei16.v`, `vloxseg4ei32.v`, `vloxseg4ei64.v`, `vloxseg4ei8.v`, `vloxseg5ei16.v`, `vloxseg5ei32.v`, `vloxseg5ei64.v`, `vloxseg5ei8.v`, `vloxseg6ei16.v`, `vloxseg6ei32.v`, `vloxseg6ei64.v`
`vloxseg6ei8.v`, `vloxseg7ei16.v`, `vloxseg7ei32.v`, `vloxseg7ei64.v`, `vloxseg7ei8.v`, `vloxseg8ei16.v`, `vloxseg8ei32.v`, `vloxseg8ei64.v`, `vloxseg8ei8.v`, `vlse16.v`, `vlse32.v`, `vlse64.v`
`vlse8.v`, `vlseg2e16.v`, `vlseg2e16ff.v`, `vlseg2e32.v`, `vlseg2e32ff.v`, `vlseg2e64.v`, `vlseg2e64ff.v`, `vlseg2e8.v`, `vlseg2e8ff.v`, `vlseg3e16.v`, `vlseg3e16ff.v`, `vlseg3e32.v`
`vlseg3e32ff.v`, `vlseg3e64.v`, `vlseg3e64ff.v`, `vlseg3e8.v`, `vlseg3e8ff.v`, `vlseg4e16.v`, `vlseg4e16ff.v`, `vlseg4e32.v`, `vlseg4e32ff.v`, `vlseg4e64.v`, `vlseg4e64ff.v`, `vlseg4e8.v`
`vlseg4e8ff.v`, `vlseg5e16.v`, `vlseg5e16ff.v`, `vlseg5e32.v`, `vlseg5e32ff.v`, `vlseg5e64.v`, `vlseg5e64ff.v`, `vlseg5e8.v`, `vlseg5e8ff.v`, `vlseg6e16.v`, `vlseg6e16ff.v`, `vlseg6e32.v`
`vlseg6e32ff.v`, `vlseg6e64.v`, `vlseg6e64ff.v`, `vlseg6e8.v`, `vlseg6e8ff.v`, `vlseg7e16.v`, `vlseg7e16ff.v`, `vlseg7e32.v`, `vlseg7e32ff.v`, `vlseg7e64.v`, `vlseg7e64ff.v`, `vlseg7e8.v`
`vlseg7e8ff.v`, `vlseg8e16.v`, `vlseg8e16ff.v`, `vlseg8e32.v`, `vlseg8e32ff.v`, `vlseg8e64.v`, `vlseg8e64ff.v`, `vlseg8e8.v`, `vlseg8e8ff.v`, `vlsseg2e16.v`, `vlsseg2e32.v`, `vlsseg2e64.v`
`vlsseg2e8.v`, `vlsseg3e16.v`, `vlsseg3e32.v`, `vlsseg3e64.v`, `vlsseg3e8.v`, `vlsseg4e16.v`, `vlsseg4e32.v`, `vlsseg4e64.v`, `vlsseg4e8.v`, `vlsseg5e16.v`, `vlsseg5e32.v`, `vlsseg5e64.v`
`vlsseg5e8.v`, `vlsseg6e16.v`, `vlsseg6e32.v`, `vlsseg6e64.v`, `vlsseg6e8.v`, `vlsseg7e16.v`, `vlsseg7e32.v`, `vlsseg7e64.v`, `vlsseg7e8.v`, `vlsseg8e16.v`, `vlsseg8e32.v`, `vlsseg8e64.v`
`vlsseg8e8.v`, `vluxei16.v`, `vluxei32.v`, `vluxei64.v`, `vluxei8.v`, `vluxseg2ei16.v`, `vluxseg2ei32.v`, `vluxseg2ei64.v`, `vluxseg2ei8.v`, `vluxseg3ei16.v`, `vluxseg3ei32.v`, `vluxseg3ei64.v`
`vluxseg3ei8.v`, `vluxseg4ei16.v`, `vluxseg4ei32.v`, `vluxseg4ei64.v`, `vluxseg4ei8.v`, `vluxseg5ei16.v`, `vluxseg5ei32.v`, `vluxseg5ei64.v`, `vluxseg5ei8.v`, `vluxseg6ei16.v`, `vluxseg6ei32.v`, `vluxseg6ei64.v`
`vluxseg6ei8.v`, `vluxseg7ei16.v`, `vluxseg7ei32.v`, `vluxseg7ei64.v`, `vluxseg7ei8.v`, `vluxseg8ei16.v`, `vluxseg8ei32.v`, `vluxseg8ei64.v`, `vluxseg8ei8.v`, `vmacc.vv`, `vmacc.vx`, `vmadc.vi`
`vmadc.vim`, `vmadc.vv`, `vmadc.vvm`, `vmadc.vx`, `vmadc.vxm`, `vmadd.vv`, `vmadd.vx`, `vmand.mm`, `vmandn.mm`, `vmax.vv`, `vmax.vx`, `vmaxu.vv`
`vmaxu.vx`, `vmerge.vim`, `vmerge.vvm`, `vmerge.vxm`, `vmfeq.vf`, `vmfeq.vv`, `vmfge.vf`, `vmfgt.vf`, `vmfle.vf`, `vmfle.vv`, `vmflt.vf`, `vmflt.vv`
`vmfne.vf`, `vmfne.vv`, `vmin.vv`, `vmin.vx`, `vminu.vv`, `vminu.vx`, `vmnand.mm`, `vmnor.mm`, `vmor.mm`, `vmorn.mm`, `vmsbc.vv`, `vmsbc.vvm`
`vmsbc.vx`, `vmsbc.vxm`, `vmsbf.m`, `vmseq.vi`, `vmseq.vv`, `vmseq.vx`, `vmsgt.vi`, `vmsgt.vx`, `vmsgtu.vi`, `vmsgtu.vx`, `vmsif.m`, `vmsle.vi`
`vmsle.vv`, `vmsle.vx`, `vmsleu.vi`, `vmsleu.vv`, `vmsleu.vx`, `vmslt.vv`, `vmslt.vx`, `vmsltu.vv`, `vmsltu.vx`, `vmsne.vi`, `vmsne.vv`, `vmsne.vx`
`vmsof.m`, `vmul.vv`, `vmul.vx`, `vmulh.vv`, `vmulh.vx`, `vmulhsu.vv`, `vmulhsu.vx`, `vmulhu.vv`, `vmulhu.vx`, `vmv.s.x`, `vmv.v.i`, `vmv.v.v`
`vmv.v.x`, `vmv.x.s`, `vmv1r.v`, `vmv2r.v`, `vmv4r.v`, `vmv8r.v`, `vmxnor.mm`, `vmxor.mm`, `vnclip.wi`, `vnclip.wv`, `vnclip.wx`, `vnclipu.wi`
`vnclipu.wv`, `vnclipu.wx`, `vnmsac.vv`, `vnmsac.vx`, `vnmsub.vv`, `vnmsub.vx`, `vnsra.wi`, `vnsra.wv`, `vnsra.wx`, `vnsrl.wi`, `vnsrl.wv`, `vnsrl.wx`
`vor.vi`, `vor.vv`, `vor.vx`, `vredand.vs`, `vredmax.vs`, `vredmaxu.vs`, `vredmin.vs`, `vredminu.vs`, `vredor.vs`, `vredsum.vs`, `vredxor.vs`, `vrem.vv`
`vrem.vx`, `vremu.vv`, `vremu.vx`, `vrev8.v`, `vrgather.vi`, `vrgather.vv`, `vrgather.vx`, `vrgatherei16.vv`, `vrol.vv`, `vrol.vx`, `vror.vi`, `vror.vv`
`vror.vx`, `vrsub.vi`, `vrsub.vx`, `vs1r.v`, `vs2r.v`, `vs4r.v`, `vs8r.v`, `vsadd.vi`, `vsadd.vv`, `vsadd.vx`, `vsaddu.vi`, `vsaddu.vv`
`vsaddu.vx`, `vsbc.vvm`, `vsbc.vxm`, `vse16.v`, `vse32.v`, `vse64.v`, `vse8.v`, `vsetivli`, `vsetvl`, `vsetvli`, `vsext.vf2`, `vsext.vf4`
`vsext.vf8`, `vsha2ch.vv`, `vsha2cl.vv`, `vsha2ms.vv`, `vslide1down.vx`, `vslide1up.vx`, `vslidedown.vi`, `vslidedown.vx`, `vslideup.vi`, `vslideup.vx`, `vsll.vi`, `vsll.vv`
`vsll.vx`, `vsm.v`, `vsm3c.vi`, `vsm3me.vv`, `vsm4k.vi`, `vsm4r.vs`, `vsm4r.vv`, `vsmul.vv`, `vsmul.vx`, `vsoxei16.v`, `vsoxei32.v`, `vsoxei64.v`
`vsoxei8.v`, `vsoxseg2ei16.v`, `vsoxseg2ei32.v`, `vsoxseg2ei64.v`, `vsoxseg2ei8.v`, `vsoxseg3ei16.v`, `vsoxseg3ei32.v`, `vsoxseg3ei64.v`, `vsoxseg3ei8.v`, `vsoxseg4ei16.v`, `vsoxseg4ei32.v`, `vsoxseg4ei64.v`
`vsoxseg4ei8.v`, `vsoxseg5ei16.v`, `vsoxseg5ei32.v`, `vsoxseg5ei64.v`, `vsoxseg5ei8.v`, `vsoxseg6ei16.v`, `vsoxseg6ei32.v`, `vsoxseg6ei64.v`, `vsoxseg6ei8.v`, `vsoxseg7ei16.v`, `vsoxseg7ei32.v`, `vsoxseg7ei64.v`
`vsoxseg7ei8.v`, `vsoxseg8ei16.v`, `vsoxseg8ei32.v`, `vsoxseg8ei64.v`, `vsoxseg8ei8.v`, `vsra.vi`, `vsra.vv`, `vsra.vx`, `vsrl.vi`, `vsrl.vv`, `vsrl.vx`, `vsse16.v`
`vsse32.v`, `vsse64.v`, `vsse8.v`, `vsseg2e16.v`, `vsseg2e32.v`, `vsseg2e64.v`, `vsseg2e8.v`, `vsseg3e16.v`, `vsseg3e32.v`, `vsseg3e64.v`, `vsseg3e8.v`, `vsseg4e16.v`
`vsseg4e32.v`, `vsseg4e64.v`, `vsseg4e8.v`, `vsseg5e16.v`, `vsseg5e32.v`, `vsseg5e64.v`, `vsseg5e8.v`, `vsseg6e16.v`, `vsseg6e32.v`, `vsseg6e64.v`, `vsseg6e8.v`, `vsseg7e16.v`
`vsseg7e32.v`, `vsseg7e64.v`, `vsseg7e8.v`, `vsseg8e16.v`, `vsseg8e32.v`, `vsseg8e64.v`, `vsseg8e8.v`, `vssra.vi`, `vssra.vv`, `vssra.vx`, `vssrl.vi`, `vssrl.vv`
`vssrl.vx`, `vssseg2e16.v`, `vssseg2e32.v`, `vssseg2e64.v`, `vssseg2e8.v`, `vssseg3e16.v`, `vssseg3e32.v`, `vssseg3e64.v`, `vssseg3e8.v`, `vssseg4e16.v`, `vssseg4e32.v`, `vssseg4e64.v`
`vssseg4e8.v`, `vssseg5e16.v`, `vssseg5e32.v`, `vssseg5e64.v`, `vssseg5e8.v`, `vssseg6e16.v`, `vssseg6e32.v`, `vssseg6e64.v`, `vssseg6e8.v`, `vssseg7e16.v`, `vssseg7e32.v`, `vssseg7e64.v`
`vssseg7e8.v`, `vssseg8e16.v`, `vssseg8e32.v`, `vssseg8e64.v`, `vssseg8e8.v`, `vssub.vv`, `vssub.vx`, `vssubu.vv`, `vssubu.vx`, `vsub.vv`, `vsub.vx`, `vsuxei16.v`
`vsuxei32.v`, `vsuxei64.v`, `vsuxei8.v`, `vsuxseg2ei16.v`, `vsuxseg2ei32.v`, `vsuxseg2ei64.v`, `vsuxseg2ei8.v`, `vsuxseg3ei16.v`, `vsuxseg3ei32.v`, `vsuxseg3ei64.v`, `vsuxseg3ei8.v`, `vsuxseg4ei16.v`
`vsuxseg4ei32.v`, `vsuxseg4ei64.v`, `vsuxseg4ei8.v`, `vsuxseg5ei16.v`, `vsuxseg5ei32.v`, `vsuxseg5ei64.v`, `vsuxseg5ei8.v`, `vsuxseg6ei16.v`, `vsuxseg6ei32.v`, `vsuxseg6ei64.v`, `vsuxseg6ei8.v`, `vsuxseg7ei16.v`
`vsuxseg7ei32.v`, `vsuxseg7ei64.v`, `vsuxseg7ei8.v`, `vsuxseg8ei16.v`, `vsuxseg8ei32.v`, `vsuxseg8ei64.v`, `vsuxseg8ei8.v`, `vwadd.vv`, `vwadd.vx`, `vwadd.wv`, `vwadd.wx`, `vwaddu.vv`
`vwaddu.vx`, `vwaddu.wv`, `vwaddu.wx`, `vwmacc.vv`, `vwmacc.vx`, `vwmaccsu.vv`, `vwmaccsu.vx`, `vwmaccu.vv`, `vwmaccu.vx`, `vwmaccus.vx`, `vwmul.vv`, `vwmul.vx`
`vwmulsu.vv`, `vwmulsu.vx`, `vwmulu.vv`, `vwmulu.vx`, `vwredsum.vs`, `vwredsumu.vs`, `vwsll.vi`, `vwsll.vv`, `vwsll.vx`, `vwsub.vv`, `vwsub.vx`, `vwsub.wv`
`vwsub.wx`, `vwsubu.vv`, `vwsubu.vx`, `vwsubu.wv`, `vwsubu.wx`, `vxor.vi`, `vxor.vv`, `vxor.vx`, `vzext.vf2`, `vzext.vf4`, `vzext.vf8`, `wfi`
`wrs.nto`, `wrs.sto`, `xnor`, `xor`, `xori`, `xperm4`, `xperm8`, `zext.h`, `zip`


### `reconcile_operand_names`

Affected instructions: `217`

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


## Changed Instruction Details

### `cbo.zero`

- Initial assembly syntax: `Format("(xs1)")`
- Initial syntax operands: `xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("(xs1)") -> Format("cbo.zero ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}]

### `c.sh`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, imm(xs1)") -> RustCode("format!(\"c.sh {xs2}, 0({xs1})\")")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:Unsigned Integer bits{RV32=1,RV64=1} restr{multiple_of=2}; xs2:Integer Register bits{RV32=3,RV64=3}; xs1:Integer Register bits{RV32=3,RV64=3}]

### `c.mul`

- Initial assembly syntax: `Format("xd, xs2")`
- Initial syntax operands: `xd, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=3,RV64=3}; rs2:? bits{RV32=3,RV64=3}] -> [xd:? bits{RV32=3,RV64=3}; xs2:? bits{RV32=3,RV64=3}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2") -> Format("c.mul {xd}, {xs2}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=3,RV64=3}; xs2:? bits{RV32=3,RV64=3}] -> [xd:Integer Register bits{RV32=3,RV64=3}; xs2:Integer Register bits{RV32=3,RV64=3}]

### `c.lhu`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> RustCode("format!(\"c.lhu {xd}, 0({xs1})\")")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:Unsigned Integer bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:Integer Register bits{RV32=3,RV64=3}; xs1:Integer Register bits{RV32=3,RV64=3}]

### `c.zext.h`

- Initial assembly syntax: `Format("xd")`
- Initial syntax operands: `xd`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=3,RV64=3}] -> [xd:? bits{RV32=3,RV64=3}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd") -> Format("c.zext.h {xd}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=3,RV64=3}] -> [xd:Integer Register bits{RV32=3,RV64=3}]

### `c.sext.b`

- Initial assembly syntax: `Format("xd")`
- Initial syntax operands: `xd`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=3,RV64=3}] -> [xd:? bits{RV32=3,RV64=3}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd") -> Format("c.sext.b {xd}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=3,RV64=3}] -> [xd:Integer Register bits{RV32=3,RV64=3}]

### `c.zext.b`

- Initial assembly syntax: `Format("xd")`
- Initial syntax operands: `xd`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=3,RV64=3}] -> [xd:? bits{RV32=3,RV64=3}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd") -> Format("c.zext.b {xd}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=3,RV64=3}] -> [xd:Integer Register bits{RV32=3,RV64=3}]

### `c.sext.h`

- Initial assembly syntax: `Format("xd")`
- Initial syntax operands: `xd`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=3,RV64=3}] -> [xd:? bits{RV32=3,RV64=3}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd") -> Format("c.sext.h {xd}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=3,RV64=3}] -> [xd:Integer Register bits{RV32=3,RV64=3}]

### `c.lh`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> RustCode("format!(\"c.lh {xd}, 0({xs1})\")")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:Unsigned Integer bits{RV32=1,RV64=1} restr{multiple_of=2}; xd:Integer Register bits{RV32=3,RV64=3}; xs1:Integer Register bits{RV32=3,RV64=3}]

### `c.sb`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, imm(xs1)") -> Format("c.sb {xs2}, {uimm}({xs1})")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=2,RV64=2}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:Unsigned Integer bits{RV32=2,RV64=2}; xs2:Integer Register bits{RV32=3,RV64=3}; xs1:Integer Register bits{RV32=3,RV64=3}]

### `c.zext.w`

- Initial assembly syntax: `Format("xd")`
- Initial syntax operands: `xd`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV64=3}] -> [xd:? bits{RV64=3}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd") -> Format("c.zext.w {xd}")

#### `assign_operand_types`

- operands: [xd:? bits{RV64=3}] -> [xd:Integer Register bits{RV64=3}]

### `c.lbu`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> Format("c.lbu {xd}, {uimm}({xs1})")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=2,RV64=2}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:Unsigned Integer bits{RV32=2,RV64=2}; xd:Integer Register bits{RV32=3,RV64=3}; xs1:Integer Register bits{RV32=3,RV64=3}]

### `c.not`

- Initial assembly syntax: `Format("xd")`
- Initial syntax operands: `xd`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=3,RV64=3}] -> [xd:? bits{RV32=3,RV64=3}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd") -> Format("c.not {xd}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=3,RV64=3}] -> [xd:Integer Register bits{RV32=3,RV64=3}]

### `lpad`

- Initial assembly syntax: `Format("imm")`
- Initial syntax operands: `imm`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("imm") -> Format("lpad {uimm}")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=20,RV64=20} restr{multiple_of=4096}] -> [uimm:Unsigned Integer bits{RV32=20,RV64=20} restr{multiple_of=4096}]

### `unzip`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("unzip {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5}; xd:? bits{RV32=5}] -> [xs1:Integer Register bits{RV32=5}; xd:Integer Register bits{RV32=5}]

### `packh`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("packh {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `brev8`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("brev8 {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `pack`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("pack {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `packw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("packw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `zip`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("zip {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5}; xd:? bits{RV32=5}] -> [xs1:Integer Register bits{RV32=5}; xd:Integer Register bits{RV32=5}]

### `vsm3me.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vsm3me.vv {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsm4r.vv`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vsm4r.vv {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsm4k.vi`

- Initial assembly syntax: `Format("vd, vs2, imm")`
- Initial syntax operands: `imm, vd, vs2`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm") -> Format("vsm4k.vi {vd}, {vs2}, {uimm}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsm4r.vs`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vsm4r.vs {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsm3c.vi`

- Initial assembly syntax: `Format("vd, vs2, imm")`
- Initial syntax operands: `imm, vd, vs2`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm") -> Format("vsm3c.vi {vd}, {vs2}, {uimm}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vror.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vror.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vandn.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vandn.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vrol.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vrol.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vclz.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vclz.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vror.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vror.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwsll.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwsll.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vror.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vror.vi {vd}, {vs2}, {uimm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=6,RV64=6}; vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [uimm:Unsigned Integer bits{RV32=6,RV64=6}; vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwsll.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwsll.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vcpop.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vcpop.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vrol.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vrol.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vbrev.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vbrev.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vrev8.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vrev8.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwsll.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwsll.vi {vd}, {vs2}, {uimm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vandn.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vandn.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vbrev8.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vbrev8.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vctz.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vctz.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `sm3p0`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("sm3p0 {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sm3p1`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("sm3p1 {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sm4ks`

- Initial assembly syntax: `Format("xd, xs1, xs2, bs")`
- Initial syntax operands: `bs, xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [bs:? bits{RV32=2,RV64=2}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [bs:? bits{RV32=2,RV64=2}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2, bs") -> Format("sm4ks {xd}, {xs1}, {xs2}, {bs}")

#### `assign_operand_types`

- operands: [bs:? bits{RV32=2,RV64=2}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [bs:Unsigned Integer bits{RV32=2,RV64=2}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sm4ed`

- Initial assembly syntax: `Format("xd, xs1, xs2, bs")`
- Initial syntax operands: `bs, xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [bs:? bits{RV32=2,RV64=2}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [bs:? bits{RV32=2,RV64=2}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2, bs") -> Format("sm4ed {xd}, {xs1}, {xs2}, {bs}")

#### `assign_operand_types`

- operands: [bs:? bits{RV32=2,RV64=2}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [bs:Unsigned Integer bits{RV32=2,RV64=2}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sret`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("sret")

### `sfence.vma`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2") -> Format("sfence.vma {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `aes64es`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("aes64es {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `aes64esm`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("aes64esm {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `aes32esmi`

- Initial assembly syntax: `Format("xd, xs1, xs2, bs")`
- Initial syntax operands: `bs, xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [bs:? bits{RV32=2}; rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [bs:? bits{RV32=2}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2, bs") -> Format("aes32esmi {xd}, {xs1}, {xs2}, {bs}")

#### `assign_operand_types`

- operands: [bs:? bits{RV32=2}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}] -> [bs:Unsigned Integer bits{RV32=2}; xs2:Integer Register bits{RV32=5}; xs1:Integer Register bits{RV32=5}; xd:Integer Register bits{RV32=5}]

### `aes32esi`

- Initial assembly syntax: `Format("xd, xs1, xs2, bs")`
- Initial syntax operands: `bs, xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [bs:? bits{RV32=2}; rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [bs:? bits{RV32=2}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2, bs") -> Format("aes32esi {xd}, {xs1}, {xs2}, {bs}")

#### `assign_operand_types`

- operands: [bs:? bits{RV32=2}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}] -> [bs:Unsigned Integer bits{RV32=2}; xs2:Integer Register bits{RV32=5}; xs1:Integer Register bits{RV32=5}; xd:Integer Register bits{RV32=5}]

### `add.uw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `fix_add_uw_missing_operands`

- operands: [] -> [xd:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xs2:Integer Register bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("add.uw {xd}, {xs1}, {xs2}")

### `sh2add.uw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sh2add.uw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `sh3add.uw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sh3add.uw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `sh1add.uw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sh1add.uw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `sh1add`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sh1add {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sh2add`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sh2add {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `slli.uw`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [shamt:? bits{RV64=6}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [shamt:? bits{RV64=6}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, shamt") -> Format("slli.uw {xd}, {xs1}, {shamt}")

#### `assign_operand_types`

- operands: [shamt:? bits{RV64=6}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [shamt:Unsigned Integer bits{RV64=6}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `sh3add`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sh3add {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fence.i`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("fence.i")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sha512sig1l`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sha512sig1l {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}] -> [xs2:Integer Register bits{RV32=5}; xs1:Integer Register bits{RV32=5}; xd:Integer Register bits{RV32=5}]

### `sha256sig0`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("sha256sig0 {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sha512sum1r`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sha512sum1r {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}] -> [xs2:Integer Register bits{RV32=5}; xs1:Integer Register bits{RV32=5}; xd:Integer Register bits{RV32=5}]

### `sha512sig1h`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sha512sig1h {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}] -> [xs2:Integer Register bits{RV32=5}; xs1:Integer Register bits{RV32=5}; xd:Integer Register bits{RV32=5}]

### `sha512sig0`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("sha512sig0 {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `sha512sig1`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("sha512sig1 {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `sha512sum1`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("sha512sum1 {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `sha512sig0h`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sha512sig0h {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}] -> [xs2:Integer Register bits{RV32=5}; xs1:Integer Register bits{RV32=5}; xd:Integer Register bits{RV32=5}]

### `sha256sig1`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("sha256sig1 {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sha256sum1`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("sha256sum1 {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sha512sig0l`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sha512sig0l {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}] -> [xs2:Integer Register bits{RV32=5}; xs1:Integer Register bits{RV32=5}; xd:Integer Register bits{RV32=5}]

### `sha512sum0`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("sha512sum0 {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `sha256sum0`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("sha256sum0 {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sha512sum0r`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sha512sum0r {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}] -> [xs2:Integer Register bits{RV32=5}; xs1:Integer Register bits{RV32=5}; xd:Integer Register bits{RV32=5}]

### `sspopchk.x1`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("sspopchk x1")

### `ssrdp`

- Initial assembly syntax: `Format("xd")`
- Initial syntax operands: `xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd") -> Format("ssrdp {xd}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [xd:Integer Register bits{RV32=5,RV64=5} restr{forbidden=[0]}]

### `sspush.x1`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("sspush x1")

### `sspopchk.x5`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("sspopchk x5")

### `ssamoswap.d`

- Initial assembly syntax: `Format("xd, xs2, xs1")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `4`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `fix_isabase_error_instructions`

- isa_bases: RV32|RV64 -> RV64
- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, xs1") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"ssamoswap.d{suffix} {xd}, {xs2}, 0({xs1})\")\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [aq:Unsigned Integer bits{RV64=1}; rl:Unsigned Integer bits{RV64=1}; xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `ssamoswap.w`

- Initial assembly syntax: `Format("xd, xs2, xs1")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `4`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `fix_isabase_error_instructions`

- isa_bases: RV32|RV64 -> RV32
- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1}; rl:? bits{RV32=1}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, xs1") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"ssamoswap.w{suffix} {xd}, {xs2}, 0({xs1})\")\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1}; rl:? bits{RV32=1}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}] -> [aq:Unsigned Integer bits{RV32=1}; rl:Unsigned Integer bits{RV32=1}; xs2:Integer Register bits{RV32=5}; xs1:Integer Register bits{RV32=5}; xd:Integer Register bits{RV32=5}]

### `sspush.x5`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("sspush x5")

### `mop.rr.n`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> RustCode("format!(\"mop.rr.{} {xd}, {xs1}, {xs2}\", n)")

#### `assign_operand_types`

- operands: [n:? bits{RV32=3,RV64=3}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [n:Unsigned Integer bits{RV32=3,RV64=3}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `mop.r.n`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> RustCode("format!(\"mop.r.{} {xd}, {xs1}\", n)")

#### `assign_operand_types`

- operands: [n:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [n:Unsigned Integer bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amomaxu.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amomaxu.b{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amomin.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amomin.h{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amoor.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoor.b{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amoand.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoand.b{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amocas.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amocas.b{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amomin.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amomin.b{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amomax.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amomax.b{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amoswap.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoswap.h{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amoor.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoor.h{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amoadd.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoadd.h{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amocas.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amocas.h{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amoxor.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoxor.h{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amominu.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amominu.b{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amomaxu.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amomaxu.h{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amoswap.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoswap.b{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amoand.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoand.h{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amoxor.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoxor.b{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amomax.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amomax.h{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amominu.h`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amominu.h{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amoadd.b`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoadd.b{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `mul`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("mul {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `remuw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("remuw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `mulhu`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("mulhu {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `mulh`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("mulh {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `rem`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("rem {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `remw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("remw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `divu`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("divu {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `mulw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("mulw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `divuw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("divuw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `remu`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("remu {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `divw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("divw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `div`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("div {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `mulhsu`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("mulhsu {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `aes64ks2`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("aes64ks2 {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `aes64ks1i`

- Initial assembly syntax: `Format("xd, xs1, rnum")`
- Initial syntax operands: `rnum, xd, xs1`
- Changed steps: `4`

#### `reconcile_operand_names`

- operands: [rnum:? bits{RV64=4}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [rnum:? bits{RV64=4}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `fix_aes64ks1i_rnum_range`

- operands: [rnum:? bits{RV64=4}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [rnum:? bits{RV64=4} restr{range=0..10}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, rnum") -> Format("aes64ks1i {xd}, {xs1}, {rnum}")

#### `assign_operand_types`

- operands: [rnum:? bits{RV64=4} restr{range=0..10}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [rnum:Unsigned Integer bits{RV64=4} restr{range=0..10}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `froundnx.d`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("froundnx.d {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fnmadd.d`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fnmadd.d {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.wu.d`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.wu.d {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fmadd.d`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fmadd.d {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsd`

- Initial assembly syntax: `Format("fs2, imm(xs1)")`
- Initial syntax operands: `fs2, imm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fs2, imm(xs1)") -> Format("fsd {fs2}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; fs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; fs2:Floating Point Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `fmv.x.d`

- Initial assembly syntax: `Format("xd, fs1")`
- Initial syntax operands: `fs1, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1") -> Format("fmv.x.d {xd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [fs1:Floating Point Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `fmin.d`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fmin.d {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fclass.d`

- Initial assembly syntax: `Format("xd, fs1")`
- Initial syntax operands: `fs1, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1") -> Format("fclass.d {xd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fround.d`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fround.d {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fli.d`

- Initial assembly syntax: `Format("fd, xs1")`
- Initial syntax operands: `fd, xs1`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1") -> Format("fli.d {fd}, {uimm}")

#### `assign_operand_types`

- operands: [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fnmsub.d`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fnmsub.d {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `flt.d`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("flt.d {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fleq.d`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("fleq.d {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fminm.d`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fminm.d {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsgnjn.d`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fsgnjn.d {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmvp.d.x`

- Initial assembly syntax: `Format("fd, xs1, xs2")`
- Initial syntax operands: `fd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, xs2") -> Format("fmvp.d.x {fd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; fd:? bits{RV32=5}] -> [xs2:Integer Register bits{RV32=5}; xs1:Integer Register bits{RV32=5}; fd:Floating Point Register bits{RV32=5}]

### `fcvtmod.w.d`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvtmod.w.d {xd}, {fs1}, rtz")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fcvt.lu.d`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.lu.d {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV64=5}; rm:? bits{RV64=3}; xd:? bits{RV64=5}] -> [fs1:Floating Point Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; xd:Integer Register bits{RV64=5}]

### `feq.d`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("feq.d {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fcvt.l.d`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.l.d {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV64=5}; rm:? bits{RV64=3}; xd:? bits{RV64=5}] -> [fs1:Floating Point Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; xd:Integer Register bits{RV64=5}]

### `fcvt.d.lu`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.d.lu {fd}, {xs1}, {rm}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; rm:? bits{RV64=3}; fd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; fd:Floating Point Register bits{RV64=5}]

### `fcvt.s.d`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fcvt.s.d {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmv.d.x`

- Initial assembly syntax: `Format("fd, xs1")`
- Initial syntax operands: `fd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1") -> Format("fmv.d.x {fd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; fd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; fd:Floating Point Register bits{RV64=5}]

### `fld`

- Initial assembly syntax: `Format("fd, imm(xs1)")`
- Initial syntax operands: `fd, imm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, imm(xs1)") -> Format("fld {fd}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.d.w`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.d.w {fd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fle.d`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("fle.d {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fsgnj.d`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fsgnj.d {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.d.l`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.d.l {fd}, {xs1}, {rm}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; rm:? bits{RV64=3}; fd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; fd:Floating Point Register bits{RV64=5}]

### `fsqrt.d`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fsqrt.d {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsub.d`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fsub.d {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmul.d`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fmul.d {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fadd.d`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fadd.d {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmvh.x.d`

- Initial assembly syntax: `Format("xd, fs1")`
- Initial syntax operands: `fs1, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1") -> Format("fmvh.x.d {xd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5}; xd:? bits{RV32=5}] -> [fs1:Floating Point Register bits{RV32=5}; xd:Integer Register bits{RV32=5}]

### `fmsub.d`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fmsub.d {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.d.s`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fcvt.d.s {fd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fltq.d`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("fltq.d {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fmaxm.d`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fmaxm.d {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.d.wu`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.d.wu {fd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmax.d`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fmax.d {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fdiv.d`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fdiv.d {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsgnjx.d`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fsgnjx.d {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.w.d`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.w.d {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fmaxm.h`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fmaxm.h {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsgnj.h`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fsgnj.h {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmul.h`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fmul.h {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsgnjn.h`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fsgnjn.h {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fclass.h`

- Initial assembly syntax: `Format("xd, fs1")`
- Initial syntax operands: `fs1, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1") -> Format("fclass.h {xd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fmv.x.h`

- Initial assembly syntax: `Format("xd, fs1")`
- Initial syntax operands: `fs1, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1") -> Format("fmv.x.h {xd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fmadd.h`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fmadd.h {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `froundnx.h`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("froundnx.h {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fle.h`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("fle.h {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fmin.h`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fmin.h {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmv.h.x`

- Initial assembly syntax: `Format("fd, xs1")`
- Initial syntax operands: `fd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1") -> Format("fmv.h.x {fd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmsub.h`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fmsub.h {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fli.h`

- Initial assembly syntax: `Format("fd, xs1")`
- Initial syntax operands: `fd, xs1`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1") -> Format("fli.h {fd}, {uimm}")

#### `assign_operand_types`

- operands: [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fnmadd.h`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fnmadd.h {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.s.h`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fcvt.s.h {fd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.h.w`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.h.w {fd}, {xs1}, {rm}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fltq.h`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("fltq.h {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fcvt.l.h`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.l.h {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV64=5}; rm:? bits{RV64=3}; xd:? bits{RV64=5}] -> [fs1:Floating Point Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; xd:Integer Register bits{RV64=5}]

### `fcvt.h.s`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fcvt.h.s {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsqrt.h`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fsqrt.h {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fleq.h`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("fleq.h {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `flt.h`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("flt.h {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fcvt.h.wu`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.h.wu {fd}, {xs1}, {rm}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.h.d`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fcvt.h.d {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fminm.h`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fminm.h {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.d.h`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fcvt.d.h {fd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fround.h`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fround.h {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmax.h`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fmax.h {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.lu.h`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.lu.h {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV64=5}; rm:? bits{RV64=3}; xd:? bits{RV64=5}] -> [fs1:Floating Point Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; xd:Integer Register bits{RV64=5}]

### `fcvt.h.l`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.h.l {fd}, {xs1}, {rm}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; rm:? bits{RV64=3}; fd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; fd:Floating Point Register bits{RV64=5}]

### `fsub.h`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fsub.h {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.h.lu`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.h.lu {fd}, {xs1}, {rm}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; rm:? bits{RV64=3}; fd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; fd:Floating Point Register bits{RV64=5}]

### `feq.h`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("feq.h {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fadd.h`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fadd.h {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsgnjx.h`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fsgnjx.h {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsh`

- Initial assembly syntax: `Format("fs2, imm(xs1)")`
- Initial syntax operands: `fs2, imm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fs2, imm(xs1)") -> Format("fsh {fs2}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}]

### `fdiv.h`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fdiv.h {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `flh`

- Initial assembly syntax: `Format("fd, imm(xs1)")`
- Initial syntax operands: `fd, imm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, imm(xs1)") -> Format("flh {fd}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.wu.h`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.wu.h {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fcvt.w.h`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.w.h {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fnmsub.h`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fnmsub.h {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `c.fsd`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `5`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, imm(xs1)") -> Format("c.fsd {fs2}, {uimm}({xs1})")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; fs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:Unsigned Integer bits{RV32=5,RV64=5} restr{multiple_of=8}; fs2:Floating Point Register bits{RV32=3,RV64=3}; xs1:Integer Register bits{RV32=3,RV64=3}]

### `c.fldsp`

- Initial assembly syntax: `Format("fd, imm(sp)")`
- Initial syntax operands: `fd, imm, sp`
- Changed steps: `5`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, imm(sp)") -> Format("c.fldsp {fd}, {uimm}(sp)")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=6,RV64=6} restr{multiple_of=8}; fd:? bits{RV32=5,RV64=5}] -> [uimm:Unsigned Integer bits{RV32=6,RV64=6} restr{multiple_of=8}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `c.fsdsp`

- Initial assembly syntax: `Format("fs2, imm(sp)")`
- Initial syntax operands: `fs2, imm, sp`
- Changed steps: `5`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fs2, imm(sp)") -> Format("c.fsdsp {fs2}, {uimm}(sp)")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=6,RV64=6} restr{multiple_of=8}; fs2:? bits{RV32=5,RV64=5}] -> [uimm:Unsigned Integer bits{RV32=6,RV64=6} restr{multiple_of=8}; fs2:Floating Point Register bits{RV32=5,RV64=5}]

### `c.fld`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `5`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> Format("c.fld {fd}, {uimm}({xs1})")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=8}; fd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:Unsigned Integer bits{RV32=5,RV64=5} restr{multiple_of=8}; fd:Floating Point Register bits{RV32=3,RV64=3}; xs1:Integer Register bits{RV32=3,RV64=3}]

### `cpopw`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("cpopw {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `sext.h`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("sext.h {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `clzw`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("clzw {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `min`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("min {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `zext.h`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xd:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("zext.h {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xd:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `cpop`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("cpop {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `ctz`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("ctz {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `minu`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("minu {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `clz`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("clz {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `ctzw`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("ctzw {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `orc.b`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("orc.b {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `maxu`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("maxu {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `max`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("max {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sext.b`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("sext.b {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `dret`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("dret")

### `czero.eqz`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("czero.eqz {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `czero.nez`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("czero.nez {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `vaesdm.vs`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vaesdm.vs {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vaeskf1.vi`

- Initial assembly syntax: `Format("vd, vs2, imm")`
- Initial syntax operands: `imm, vd, vs2`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm") -> Format("vaeskf1.vi {vd}, {vs2}, {uimm}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vaesef.vs`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vaesef.vs {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vaesz.vs`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vaesz.vs {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vaesem.vv`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vaesem.vv {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vaesef.vv`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vaesef.vv {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vaesem.vs`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vaesem.vs {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vaesdf.vs`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vaesdf.vs {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vaeskf2.vi`

- Initial assembly syntax: `Format("vd, vs2, imm")`
- Initial syntax operands: `imm, vd, vs2`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm") -> Format("vaeskf2.vi {vd}, {vs2}, {uimm}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vaesdf.vv`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vaesdf.vv {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vaesdm.vv`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vaesdm.vv {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `xperm8`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("xperm8 {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `xperm4`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("xperm4 {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `vfncvtbf16.f.f.w`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfncvtbf16.f.f.w {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwcvtbf16.f.f.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwcvtbf16.f.f.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `c.flwsp`

- Initial assembly syntax: `Format("fd, imm(sp)")`
- Initial syntax operands: `fd, imm, sp`
- Changed steps: `5`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, imm(sp)") -> Format("c.flwsp {fd}, {uimm}(sp)")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=6} restr{multiple_of=4}; fd:? bits{RV32=5}] -> [uimm:Unsigned Integer bits{RV32=6} restr{multiple_of=4}; fd:Floating Point Register bits{RV32=5}]

### `c.fsw`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `5`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, imm(xs1)") -> Format("c.fsw {fs2}, {uimm}({xs1})")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=5} restr{multiple_of=4}; fs2:? bits{RV32=3}; xs1:? bits{RV32=3}] -> [uimm:Unsigned Integer bits{RV32=5} restr{multiple_of=4}; fs2:Floating Point Register bits{RV32=3}; xs1:Integer Register bits{RV32=3}]

### `c.flw`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `5`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> Format("c.flw {fd}, {uimm}({xs1})")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=5} restr{multiple_of=4}; fd:? bits{RV32=3}; xs1:? bits{RV32=3}] -> [uimm:Unsigned Integer bits{RV32=5} restr{multiple_of=4}; fd:Floating Point Register bits{RV32=3}; xs1:Integer Register bits{RV32=3}]

### `c.fswsp`

- Initial assembly syntax: `Format("fs2, imm(sp)")`
- Initial syntax operands: `fs2, imm, sp`
- Changed steps: `5`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fs2, imm(sp)") -> Format("c.fswsp {fs2}, {uimm}(sp)")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=6} restr{multiple_of=4}; fs2:? bits{RV32=5}] -> [uimm:Unsigned Integer bits{RV32=6} restr{multiple_of=4}; fs2:Floating Point Register bits{RV32=5}]

### `c.lw`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> Format("c.lw {xd}, {uimm}({xs1})")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=4}; xd:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:Unsigned Integer bits{RV32=5,RV64=5} restr{multiple_of=4}; xd:Integer Register bits{RV32=3,RV64=3}; xs1:Integer Register bits{RV32=3,RV64=3}]

### `c.ld`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> Format("c.ld {xd}, {uimm}({xs1})")

#### `assign_operand_types`

- operands: [uimm:? bits{RV64=5} restr{multiple_of=8}; xd:? bits{RV64=3}; xs1:? bits{RV64=3}] -> [uimm:Unsigned Integer bits{RV64=5} restr{multiple_of=8}; xd:Integer Register bits{RV64=3}; xs1:Integer Register bits{RV64=3}]

### `c.swsp`

- Initial assembly syntax: `Format("xs2, imm(sp)")`
- Initial syntax operands: `imm, sp, xs2`
- Changed steps: `5`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, imm(sp)") -> Format("c.swsp {xs2}, {uimm}(sp)")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=6,RV64=6} restr{multiple_of=4}; xs2:? bits{RV32=5,RV64=5}] -> [uimm:Unsigned Integer bits{RV32=6,RV64=6} restr{multiple_of=4}; xs2:Integer Register bits{RV32=5,RV64=5}]

### `c.addi4spn`

- Initial assembly syntax: `Format("xd, imm(sp)")`
- Initial syntax operands: `imm, sp, xd`
- Changed steps: `6`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(sp)") -> Format("c.addi4spn {xd}, sp, {uimm}")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=8,RV64=8} restr{multiple_of=4,forbidden=[0]}; xd:? bits{RV32=3,RV64=3}] -> [uimm:Unsigned Integer bits{RV32=8,RV64=8} restr{multiple_of=4,forbidden=[0]}; xd:Integer Register bits{RV32=3,RV64=3}]

### `c.sd`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, imm(xs1)") -> Format("c.sd {xs2}, {uimm}({xs1})")

#### `assign_operand_types`

- operands: [uimm:? bits{RV64=5} restr{multiple_of=8}; xs2:? bits{RV64=3}; xs1:? bits{RV64=3}] -> [uimm:Unsigned Integer bits{RV64=5} restr{multiple_of=8}; xs2:Integer Register bits{RV64=3}; xs1:Integer Register bits{RV64=3}]

### `c.lui`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm") -> RustCode("format!(\"c.lui {}, 0x{:x}\", xd, imm.get() as u32 & 0xfffff)")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=6,RV64=6} restr{range=-32..31,forbidden=[0]}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0, 2]}] -> [imm:Signed Integer bits{RV32=6,RV64=6} restr{range=-32..31,forbidden=[0]}; xd:Integer Register bits{RV32=5,RV64=5} restr{forbidden=[0, 2]}]

### `c.xor`

- Initial assembly syntax: `Format("xd, xs2")`
- Initial syntax operands: `xd, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2") -> Format("c.xor {xd}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=3,RV64=3}; xd:? bits{RV32=3,RV64=3}] -> [xs2:Integer Register bits{RV32=3,RV64=3}; xd:Integer Register bits{RV32=3,RV64=3}]

### `c.bnez`

- Initial assembly syntax: `Format("xs1, imm")`
- Initial syntax operands: `imm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, imm") -> Format("c.bnez {xs1}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=8,RV64=8} restr{multiple_of=2}; xs1:? bits{RV32=3,RV64=3}] -> [imm:Signed Integer bits{RV32=8,RV64=8} restr{multiple_of=2}; xs1:Integer Register bits{RV32=3,RV64=3}]

### `c.sdsp`

- Initial assembly syntax: `Format("xs2, imm(sp)")`
- Initial syntax operands: `imm, sp, xs2`
- Changed steps: `5`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, imm(sp)") -> Format("c.sdsp {xs2}, {uimm}(sp)")

#### `assign_operand_types`

- operands: [uimm:? bits{RV64=6} restr{multiple_of=8}; xs2:? bits{RV64=5}] -> [uimm:Unsigned Integer bits{RV64=6} restr{multiple_of=8}; xs2:Integer Register bits{RV64=5}]

### `c.lwsp`

- Initial assembly syntax: `Format("xd, imm(sp)")`
- Initial syntax operands: `imm, sp, xd`
- Changed steps: `5`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(sp)") -> Format("c.lwsp {xd}, {uimm}(sp)")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=6,RV64=6} restr{multiple_of=4}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [uimm:Unsigned Integer bits{RV32=6,RV64=6} restr{multiple_of=4}; xd:Integer Register bits{RV32=5,RV64=5} restr{forbidden=[0]}]

### `c.slli`

- Initial assembly syntax: `Format("xd, shamt")`
- Initial syntax operands: `shamt, xd`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}; rd:? bits{RV32=5,RV64=5}] -> [shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, shamt") -> Format("c.slli {xd}, {shamt}")

#### `assign_operand_types`

- operands: [shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}; xd:? bits{RV32=5,RV64=5}] -> [shamt:Unsigned Integer bits{RV32=5,RV64=6} restr{forbidden=[0]}; xd:Integer Register bits{RV32=5,RV64=5}]

### `c.or`

- Initial assembly syntax: `Format("xd, xs2")`
- Initial syntax operands: `xd, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2") -> Format("c.or {xd}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=3,RV64=3}; xd:? bits{RV32=3,RV64=3}] -> [xs2:Integer Register bits{RV32=3,RV64=3}; xd:Integer Register bits{RV32=3,RV64=3}]

### `c.ebreak`

- Initial assembly syntax: `Format(" ")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format(" ") -> Format("c.ebreak")

### `c.andi`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=6,RV64=6}; rd:? bits{RV32=3,RV64=3}] -> [imm:? bits{RV32=6,RV64=6}; xd:? bits{RV32=3,RV64=3}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm") -> Format("c.andi {xd}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=6,RV64=6}; xd:? bits{RV32=3,RV64=3}] -> [imm:Signed Integer bits{RV32=6,RV64=6}; xd:Integer Register bits{RV32=3,RV64=3}]

### `c.addi16sp`

- Initial assembly syntax: `Format("imm(sp)")`
- Initial syntax operands: `imm, sp`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("imm(sp)") -> Format("c.addi16sp sp, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=6,RV64=6} restr{multiple_of=16,forbidden=[0]}] -> [imm:Signed Integer bits{RV32=6,RV64=6} restr{multiple_of=16,forbidden=[0]}]

### `c.jr`

- Initial assembly syntax: `Format("xs1")`
- Initial syntax operands: `xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [xs1:? bits{RV32=5,RV64=5} restr{forbidden=[0]}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1") -> Format("c.jr {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [xs1:Integer Register bits{RV32=5,RV64=5} restr{forbidden=[0]}]

### `c.mv`

- Initial assembly syntax: `Format("xd, xs2")`
- Initial syntax operands: `xd, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2") -> Format("c.mv {xd}, {xs2}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}; xs2:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [xd:Integer Register bits{RV32=5,RV64=5} restr{forbidden=[0]}; xs2:Integer Register bits{RV32=5,RV64=5} restr{forbidden=[0]}]

### `c.ldsp`

- Initial assembly syntax: `Format("xd, imm(sp)")`
- Initial syntax operands: `imm, sp, xd`
- Changed steps: `5`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(sp)") -> Format("c.ldsp {xd}, {uimm}(sp)")

#### `assign_operand_types`

- operands: [uimm:? bits{RV64=6} restr{multiple_of=8}; xd:? bits{RV64=5} restr{forbidden=[0]}] -> [uimm:Unsigned Integer bits{RV64=6} restr{multiple_of=8}; xd:Integer Register bits{RV64=5} restr{forbidden=[0]}]

### `c.subw`

- Initial assembly syntax: `Format("xd, xs2")`
- Initial syntax operands: `xd, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2") -> Format("c.subw {xd}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=3}; xd:? bits{RV64=3}] -> [xs2:Integer Register bits{RV64=3}; xd:Integer Register bits{RV64=3}]

### `c.j`

- Initial assembly syntax: `Format("imm")`
- Initial syntax operands: `imm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("imm") -> Format("c.j {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=11,RV64=11} restr{multiple_of=2}] -> [imm:Signed Integer bits{RV32=11,RV64=11} restr{multiple_of=2}]

### `c.beqz`

- Initial assembly syntax: `Format("xs1, imm")`
- Initial syntax operands: `imm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, imm") -> Format("c.beqz {xs1}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=8,RV64=8} restr{multiple_of=2}; xs1:? bits{RV32=3,RV64=3}] -> [imm:Signed Integer bits{RV32=8,RV64=8} restr{multiple_of=2}; xs1:Integer Register bits{RV32=3,RV64=3}]

### `c.addiw`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV64=6}; rd:? bits{RV64=5} restr{forbidden=[0]}] -> [imm:? bits{RV64=6}; xd:? bits{RV64=5} restr{forbidden=[0]}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm") -> Format("c.addiw {xd}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV64=6}; xd:? bits{RV64=5} restr{forbidden=[0]}] -> [imm:Signed Integer bits{RV64=6}; xd:Integer Register bits{RV64=5} restr{forbidden=[0]}]

### `c.jal`

- Initial assembly syntax: `Format("imm")`
- Initial syntax operands: `imm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("imm") -> Format("c.jal {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=11} restr{multiple_of=2}] -> [imm:Signed Integer bits{RV32=11} restr{multiple_of=2}]

### `c.sub`

- Initial assembly syntax: `Format("xd, xs2")`
- Initial syntax operands: `xd, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2") -> Format("c.sub {xd}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=3,RV64=3}; xd:? bits{RV32=3,RV64=3}] -> [xs2:Integer Register bits{RV32=3,RV64=3}; xd:Integer Register bits{RV32=3,RV64=3}]

### `c.add`

- Initial assembly syntax: `Format("xd, xs2")`
- Initial syntax operands: `xd, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2") -> Format("c.add {xd}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5} restr{forbidden=[0]}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [xs2:Integer Register bits{RV32=5,RV64=5} restr{forbidden=[0]}; xd:Integer Register bits{RV32=5,RV64=5} restr{forbidden=[0]}]

### `c.li`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=6,RV64=6}; rd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [imm:? bits{RV32=6,RV64=6}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm") -> Format("c.li {xd}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=6,RV64=6}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [imm:Signed Integer bits{RV32=6,RV64=6}; xd:Integer Register bits{RV32=5,RV64=5} restr{forbidden=[0]}]

### `c.nop`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("c.nop")

### `c.addw`

- Initial assembly syntax: `Format("xd, xs2")`
- Initial syntax operands: `xd, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2") -> Format("c.addw {xd}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=3}; xd:? bits{RV64=3}] -> [xs2:Integer Register bits{RV64=3}; xd:Integer Register bits{RV64=3}]

### `c.addi`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [imm:? bits{RV32=6,RV64=6} restr{forbidden=[0]}; rd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [imm:? bits{RV32=6,RV64=6} restr{forbidden=[0]}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm") -> Format("c.addi {xd}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=6,RV64=6} restr{forbidden=[0]}; xd:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [imm:Signed Integer bits{RV32=6,RV64=6} restr{forbidden=[0]}; xd:Integer Register bits{RV32=5,RV64=5} restr{forbidden=[0]}]

### `c.srli`

- Initial assembly syntax: `Format("xd, shamt")`
- Initial syntax operands: `shamt, xd`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=3,RV64=3}; shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}] -> [xd:? bits{RV32=3,RV64=3}; shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, shamt") -> Format("c.srli {xd}, {shamt}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=3,RV64=3}; shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}] -> [xd:Integer Register bits{RV32=3,RV64=3}; shamt:Unsigned Integer bits{RV32=5,RV64=6} restr{forbidden=[0]}]

### `c.jalr`

- Initial assembly syntax: `Format("xs1")`
- Initial syntax operands: `xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [xs1:? bits{RV32=5,RV64=5} restr{forbidden=[0]}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1") -> Format("c.jalr {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5} restr{forbidden=[0]}] -> [xs1:Integer Register bits{RV32=5,RV64=5} restr{forbidden=[0]}]

### `c.sw`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `4`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, imm(xs1)") -> Format("c.sw {xs2}, {uimm}({xs1})")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=5,RV64=5} restr{multiple_of=4}; xs2:? bits{RV32=3,RV64=3}; xs1:? bits{RV32=3,RV64=3}] -> [uimm:Unsigned Integer bits{RV32=5,RV64=5} restr{multiple_of=4}; xs2:Integer Register bits{RV32=3,RV64=3}; xs1:Integer Register bits{RV32=3,RV64=3}]

### `c.srai`

- Initial assembly syntax: `Format("xd, shamt")`
- Initial syntax operands: `shamt, xd`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}; rd:? bits{RV32=3,RV64=3}] -> [shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}; xd:? bits{RV32=3,RV64=3}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, shamt") -> Format("c.srai {xd}, {shamt}")

#### `assign_operand_types`

- operands: [shamt:? bits{RV32=5,RV64=6} restr{forbidden=[0]}; xd:? bits{RV32=3,RV64=3}] -> [shamt:Unsigned Integer bits{RV32=5,RV64=6} restr{forbidden=[0]}; xd:Integer Register bits{RV32=3,RV64=3}]

### `c.and`

- Initial assembly syntax: `Format("xd, xs2")`
- Initial syntax operands: `xd, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2") -> Format("c.and {xd}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=3,RV64=3}; xd:? bits{RV32=3,RV64=3}] -> [xs2:Integer Register bits{RV32=3,RV64=3}; xd:Integer Register bits{RV32=3,RV64=3}]

### `hlv.d`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `4`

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


#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("hlv.d {xd}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `hlv.wu`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `4`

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


#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("hlv.wu {xd}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `hsv.d`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Changed steps: `4`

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


#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2") -> Format("hsv.d {xs2}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}]

### `hlvx.wu`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `4`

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


#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("hlvx.wu {xd}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `hlv.hu`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `4`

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


#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("hlv.hu {xd}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `hsv.w`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Changed steps: `4`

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


#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2") -> Format("hsv.w {xs2}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `hlv.b`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `4`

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


#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("hlv.b {xd}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `hsv.h`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Changed steps: `4`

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


#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2") -> Format("hsv.h {xs2}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `hlvx.hu`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `4`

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


#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("hlvx.hu {xd}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `hlv.h`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `4`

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


#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("hlv.h {xd}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `hlv.bu`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `4`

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


#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("hlv.bu {xd}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `hlv.w`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `4`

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


#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("hlv.w {xd}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `hsv.b`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Changed steps: `4`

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


#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2") -> Format("hsv.b {xs2}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `hfence.gvma`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2") -> Format("hfence.gvma {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `hfence.vvma`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2") -> Format("hfence.vvma {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `clmulr`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("clmulr {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amoxor.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoxor.w{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amomin.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amomin.w{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amomax.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amomax.w{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amoor.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoor.d{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [aq:Unsigned Integer bits{RV64=1}; rl:Unsigned Integer bits{RV64=1}; xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `amoswap.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoswap.w{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amomin.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amomin.d{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [aq:Unsigned Integer bits{RV64=1}; rl:Unsigned Integer bits{RV64=1}; xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `amoor.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoor.w{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amoand.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoand.w{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amominu.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amominu.d{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [aq:Unsigned Integer bits{RV64=1}; rl:Unsigned Integer bits{RV64=1}; xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `amominu.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amominu.w{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amoand.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoand.d{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [aq:Unsigned Integer bits{RV64=1}; rl:Unsigned Integer bits{RV64=1}; xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `amoadd.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoadd.w{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amomax.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amomax.d{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [aq:Unsigned Integer bits{RV64=1}; rl:Unsigned Integer bits{RV64=1}; xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `amoxor.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoxor.d{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [aq:Unsigned Integer bits{RV64=1}; rl:Unsigned Integer bits{RV64=1}; xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `amomaxu.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amomaxu.d{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [aq:Unsigned Integer bits{RV64=1}; rl:Unsigned Integer bits{RV64=1}; xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `amoswap.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoswap.d{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [aq:Unsigned Integer bits{RV64=1}; rl:Unsigned Integer bits{RV64=1}; xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `amoadd.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amoadd.d{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [aq:Unsigned Integer bits{RV64=1}; rl:Unsigned Integer bits{RV64=1}; xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `amomaxu.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amomaxu.w{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `csrrc`

- Initial assembly syntax: `Format("xd, csr, xs1")`
- Initial syntax operands: `csr, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, csr, xs1") -> Format("csrrc {xd}, {csr}, {xs1}")

#### `assign_operand_types`

- operands: [csr:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [csr:CSR Address bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `csrrci`

- Initial assembly syntax: `Format("xd, csr, uimm")`
- Initial syntax operands: `csr, uimm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, csr, uimm") -> Format("csrrci {xd}, {csr}, {uimm}")

#### `assign_operand_types`

- operands: [csr:? bits{RV32=12,RV64=12}; uimm:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [csr:CSR Address bits{RV32=12,RV64=12}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `csrrw`

- Initial assembly syntax: `Format("xd, csr, xs1")`
- Initial syntax operands: `csr, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, csr, xs1") -> Format("csrrw {xd}, {csr}, {xs1}")

#### `assign_operand_types`

- operands: [csr:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [csr:CSR Address bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `csrrsi`

- Initial assembly syntax: `Format("xd, csr, uimm")`
- Initial syntax operands: `csr, uimm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, csr, uimm") -> Format("csrrsi {xd}, {csr}, {uimm}")

#### `assign_operand_types`

- operands: [csr:? bits{RV32=12,RV64=12}; uimm:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [csr:CSR Address bits{RV32=12,RV64=12}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `csrrs`

- Initial assembly syntax: `Format("xd, csr, xs1")`
- Initial syntax operands: `csr, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, csr, xs1") -> Format("csrrs {xd}, {csr}, {xs1}")

#### `assign_operand_types`

- operands: [csr:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [csr:CSR Address bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `csrrwi`

- Initial assembly syntax: `Format("xd, csr, imm")`
- Initial syntax operands: `csr, imm, xd`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, csr, imm") -> Format("csrrwi {xd}, {csr}, {uimm}")

#### `assign_operand_types`

- operands: [csr:? bits{RV32=12,RV64=12}; uimm:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [csr:CSR Address bits{RV32=12,RV64=12}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fcvt.bf16.s`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fcvt.bf16.s {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.s.bf16`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fcvt.s.bf16 {fd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `c.mop.n`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `3`

#### `fix_c_mop_n_instruction`

- operands: [n:? bits{RV32=3,RV64=3}] -> [n:? bits{RV32=3,RV64=3} restr{odd_only=true}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> RustCode("format!(\"c.mop.{}\", n)")

#### `assign_operand_types`

- operands: [n:? bits{RV32=3,RV64=3} restr{odd_only=true}] -> [n:Unsigned Integer bits{RV32=3,RV64=3} restr{odd_only=true}]

### `sfence.w.inval`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("sfence.w.inval")

### `hinval.vvma`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2") -> Format("hinval.vvma {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `hinval.gvma`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2") -> Format("hinval.gvma {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `sinval.vma`

- Initial assembly syntax: `Format("xs1, xs2")`
- Initial syntax operands: `xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2") -> Format("sinval.vma {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `sfence.inval.ir`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("sfence.inval.ir")

### `mnret`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("mnret")

### `amocas.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amocas.w{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `amocas.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=5,RV64=5} restr{multiple_of=2}; rs2:? bits{RV32=5,RV64=5} restr{multiple_of=2}; rs1:? bits{RV32=5,RV64=5}; aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}] -> [xd:? bits{RV32=5,RV64=5} restr{multiple_of=2}; xs2:? bits{RV32=5,RV64=5} restr{multiple_of=2}; xs1:? bits{RV32=5,RV64=5}; aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amocas.d{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=5,RV64=5} restr{multiple_of=2}; xs2:? bits{RV32=5,RV64=5} restr{multiple_of=2}; xs1:? bits{RV32=5,RV64=5}; aq:? bits{RV32=1,RV64=1}; rl:? bits{RV32=1,RV64=1}] -> [xd:Integer Register bits{RV32=5,RV64=5} restr{multiple_of=2}; xs2:Integer Register bits{RV32=5,RV64=5} restr{multiple_of=2}; xs1:Integer Register bits{RV32=5,RV64=5}; aq:Unsigned Integer bits{RV32=1,RV64=1}; rl:Unsigned Integer bits{RV32=1,RV64=1}]

### `amocas.q`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; rs2:? bits{RV64=5} restr{multiple_of=2}; rs1:? bits{RV64=5}; rd:? bits{RV64=5} restr{multiple_of=2}] -> [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5} restr{multiple_of=2}; xs1:? bits{RV64=5}; xd:? bits{RV64=5} restr{multiple_of=2}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"amocas.q{suffix} {xd}, {xs2}, ({xs1})\", )\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5} restr{multiple_of=2}; xs1:? bits{RV64=5}; xd:? bits{RV64=5} restr{multiple_of=2}] -> [aq:Unsigned Integer bits{RV64=1}; rl:Unsigned Integer bits{RV64=1}; xs2:Integer Register bits{RV64=5} restr{multiple_of=2}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5} restr{multiple_of=2}]

### `vclmul.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vclmul.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vclmulh.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vclmulh.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vclmulh.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vclmulh.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vclmul.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vclmul.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `lw.aq`

- Initial assembly syntax: `Format("xd, (xs1)")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, (xs1)") -> Format("lw.aq {xd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `lb.aq`

- Initial assembly syntax: `Format("xd, (xs1)")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, (xs1)") -> Format("lb.aq {xd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sb.rl`

- Initial assembly syntax: `Format("xs2, (xs1)")`
- Initial syntax operands: `xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, (xs1)") -> Format("sb.rl {xs2}, ({xs1})")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `sd.rl`

- Initial assembly syntax: `Format("xs2, (xs1)")`
- Initial syntax operands: `xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, (xs1)") -> Format("sd.rl {xs2}, ({xs1})")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `lh.aq`

- Initial assembly syntax: `Format("xd, (xs1)")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, (xs1)") -> Format("lh.aq {xd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sh.rl`

- Initial assembly syntax: `Format("xs2, (xs1)")`
- Initial syntax operands: `xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, (xs1)") -> Format("sh.rl {xs2}, ({xs1})")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `sw.rl`

- Initial assembly syntax: `Format("xs2, (xs1)")`
- Initial syntax operands: `xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, (xs1)") -> Format("sw.rl {xs2}, ({xs1})")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `ld.aq`

- Initial assembly syntax: `Format("xd, (xs1)")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, (xs1)") -> Format("ld.aq {xd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `cbo.inval`

- Initial assembly syntax: `Format("(xs1)")`
- Initial syntax operands: `xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("(xs1)") -> Format("cbo.inval ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}]

### `cbo.flush`

- Initial assembly syntax: `Format("(xs1)")`
- Initial syntax operands: `xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("(xs1)") -> Format("cbo.flush ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}]

### `cbo.clean`

- Initial assembly syntax: `Format("(xs1)")`
- Initial syntax operands: `xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("(xs1)") -> Format("cbo.clean ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}]

### `aes32dsi`

- Initial assembly syntax: `Format("xd, xs1, xs2, bs")`
- Initial syntax operands: `bs, xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [bs:? bits{RV32=2}; rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [bs:? bits{RV32=2}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2, bs") -> Format("aes32dsi {xd}, {xs1}, {xs2}, {bs}")

#### `assign_operand_types`

- operands: [bs:? bits{RV32=2}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}] -> [bs:Unsigned Integer bits{RV32=2}; xs2:Integer Register bits{RV32=5}; xs1:Integer Register bits{RV32=5}; xd:Integer Register bits{RV32=5}]

### `aes64dsm`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("aes64dsm {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `aes64im`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("aes64im {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `aes64ds`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("aes64ds {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `aes32dsmi`

- Initial assembly syntax: `Format("xd, xs1, xs2, bs")`
- Initial syntax operands: `bs, xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [bs:? bits{RV32=2}; rs2:? bits{RV32=5}; rs1:? bits{RV32=5}; rd:? bits{RV32=5}] -> [bs:? bits{RV32=2}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2, bs") -> Format("aes32dsmi {xd}, {xs1}, {xs2}, {bs}")

#### `assign_operand_types`

- operands: [bs:? bits{RV32=2}; xs2:? bits{RV32=5}; xs1:? bits{RV32=5}; xd:? bits{RV32=5}] -> [bs:Unsigned Integer bits{RV32=2}; xs2:Integer Register bits{RV32=5}; xs1:Integer Register bits{RV32=5}; xd:Integer Register bits{RV32=5}]

### `wrs.nto`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("wrs.nto")

### `wrs.sto`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("wrs.sto")

### `vfslide1up.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfslide1up.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwmaccus.vx`

- Initial assembly syntax: `Format("vd, xs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, xs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwmaccus.vx {vd}, {xs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg4e64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg4e64.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vor.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vor.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwmaccsu.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwmaccsu.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg7e16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg7e16.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vmsltu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsltu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg3e64.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg3e64.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwsub.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwsub.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg7ei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg7ei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vwaddu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwaddu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vadd.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vadd.vi {vd}, {vs2}, {imm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg7ei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg7ei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsseg6e8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg6e8.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfwcvt.f.xu.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwcvt.f.xu.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg6ei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg6ei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfmadd.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfmadd.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vslideup.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vslideup.vi {vd}, {vs2}, {uimm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg2e8.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg2e8.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vnsrl.wi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnsrl.wi {vd}, {vs2}, {uimm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vdivu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vdivu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg2e64ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg2e64ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg4e64.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg4e64.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg3ei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg3ei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfnmsac.vf`

- Initial assembly syntax: `Format("vd, fs1, vs2, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfnmsac.vf {vd}, {fs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwmaccu.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwmaccu.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsgt.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsgt.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg7e16.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg7e16.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg8ei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg8ei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg4e64.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg4e64.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsseg2e32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg2e32.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg5ei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg5ei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vnsrl.wx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnsrl.wx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vl2re64.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl2re64.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vnsra.wv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnsra.wv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg4e8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg4e8.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg4e16.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg4e16.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg3e32.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg3e32.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsgtu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsgtu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg7ei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg7ei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg4e16.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg4e16.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfmacc.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfmacc.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vrem.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vrem.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg8e16.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg8e16.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vdiv.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vdiv.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwmul.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwmul.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwredsum.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwredsum.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg2ei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg2ei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsrl.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsrl.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg2ei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg2ei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg8ei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg8ei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmxnor.mm`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vmxnor.mm {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg6e64.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg6e64.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg7ei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg7ei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg4ei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg4ei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfnmadd.vf`

- Initial assembly syntax: `Format("vd, fs1, vs2, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfnmadd.vf {vd}, {fs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg5ei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg5ei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlse32.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlse32.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vredxor.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vredxor.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg8e64.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg8e64.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg5ei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg5ei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwmulu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwmulu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg6e16.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg6e16.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vand.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vand.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsra.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsra.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmerge.vfm`

- Initial assembly syntax: `Format("vd, vs2, fs1, v0")`
- Initial syntax operands: `fs1, v0, vd, vs2`
- Changed steps: `3`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [fs1, v0, vd, vs2] -> [fs1, vd, vs2]
Before syntax operands: `fs1, v0, vd, vs2`
After syntax operands: `fs1, vd, vs2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, v0") -> Format("vfmerge.vfm {vd}, {vs2}, {fs1}, v0")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmulhsu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmulhsu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsll.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsll.vi {vd}, {vs2}, {uimm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmacc.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmacc.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg6ei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg6ei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg7ei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg7ei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg7ei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg7ei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vand.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vand.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlse64.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlse64.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg5ei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg5ei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vluxei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg2ei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg2ei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vredmaxu.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vredmaxu.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwsub.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwsub.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmv.v.i`

- Initial assembly syntax: `Format("vd, imm")`
- Initial syntax operands: `imm, vd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, imm") -> Format("vmv.v.i {vd}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg3ei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg3ei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg8ei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg8ei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vssseg5e64.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg5e64.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vwadd.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwadd.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsrl.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsrl.vi {vd}, {vs2}, {uimm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmv4r.v`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vmv4r.v {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmslt.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmslt.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg7e16ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg7e16ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsbc.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1")`
- Initial syntax operands: `vd, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1") -> Format("vmsbc.vx {vd}, {vs2}, {xs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg2e32ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg2e32ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg5ei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg5ei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vnmsub.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnmsub.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfcvt.rtz.xu.f.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfcvt.rtz.xu.f.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vrgatherei16.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vrgatherei16.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg7ei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg7ei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vwredsumu.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwredsumu.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmv.v.f`

- Initial assembly syntax: `Format("vd, fs1")`
- Initial syntax operands: `fs1, vd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1") -> Format("vfmv.v.f {vd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsse32.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsse32.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vmfle.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmfle.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg4ei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg4ei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssra.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssra.vi {vd}, {vs2}, {uimm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsetvl`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("vsetvl {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `vfwmacc.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwmacc.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vl1re32.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl1re32.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vzext.vf2`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vzext.vf2 {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg3e16.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg3e16.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vmv2r.v`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vmv2r.v {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwnmsac.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwnmsac.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmadc.vi`

- Initial assembly syntax: `Format("vd, vs2, imm")`
- Initial syntax operands: `imm, vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm") -> Format("vmadc.vi {vd}, {vs2}, {imm}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vadc.vim`

- Initial assembly syntax: `Format("vd, vs2, imm, v0")`
- Initial syntax operands: `imm, v0, vd, vs2`
- Changed steps: `3`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [imm, v0, vd, vs2] -> [imm, vd, vs2]
Before syntax operands: `imm, v0, vd, vs2`
After syntax operands: `imm, vd, vs2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, v0") -> Format("vadc.vim {vd}, {vs2}, {imm}, v0")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsbc.vxm`

- Initial assembly syntax: `Format("vd, vs2, xs1, v0")`
- Initial syntax operands: `v0, vd, vs2, xs1`
- Changed steps: `3`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs2, xs1] -> [vd, vs2, xs1]
Before syntax operands: `v0, vd, vs2, xs1`
After syntax operands: `vd, vs2, xs1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, v0") -> Format("vmsbc.vxm {vd}, {vs2}, {xs1}, v0")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vslidedown.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vslidedown.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg8e16.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg8e16.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg6e16ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg6e16ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vaaddu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vaaddu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg3ei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg3ei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vand.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vand.vi {vd}, {vs2}, {imm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsmul.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsmul.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg5e8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg5e8.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg3ei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg3ei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsoxei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vs8r.v`

- Initial assembly syntax: `Format("vs3, xs1")`
- Initial syntax operands: `vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, xs1") -> Format("vs8r.v {vs3}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg7ei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg7ei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg2ei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg2ei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `viota.m`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"viota.m {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vnsra.wx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnsra.wx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfncvt.x.f.w`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfncvt.x.f.w {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwsubu.wv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwsubu.wv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vmsgt.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsgt.vi {vd}, {vs2}, {imm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg2e8.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg2e8.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vwsubu.wx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwsubu.wx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg8ei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg8ei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsadd.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsadd.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg4ei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg4ei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsse8.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsse8.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vwadd.wv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwadd.wv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwcvt.rtz.xu.f.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwcvt.rtz.xu.f.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vasubu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vasubu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmadc.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vmadc.vv {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmv.s.x`

- Initial assembly syntax: `Format("vd, xs1")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, xs1") -> Format("vmv.s.x {vd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg6ei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg6ei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vmv.x.s`

- Initial assembly syntax: `Format("xd, vs2")`
- Initial syntax operands: `vs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, vs2") -> Format("vmv.x.s {xd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `vsseg6e64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg6e64.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vssrl.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssrl.vi {vd}, {vs2}, {uimm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg6ei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg6ei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vdivu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vdivu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vl4re32.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl4re32.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vle32ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vle32ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfclass.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfclass.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwadd.wf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwadd.wf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg4e8ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg4e8ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg8ei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg8ei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg3e16.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg3e16.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmnor.mm`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vmnor.mm {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vcpop.m`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vcpop.m {xd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `vlseg5e32.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg5e32.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg8ei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg8ei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vredsum.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vredsum.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg5e8.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg5e8.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg6e8ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg6e8ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg8ei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg8ei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg6ei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg6ei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfrsub.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfrsub.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmax.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfmax.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmfeq.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmfeq.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsne.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsne.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vremu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vremu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmulhsu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmulhsu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfsgnj.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfsgnj.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfsgnjx.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfsgnjx.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg7ei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg7ei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vor.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vor.vi {vd}, {vs2}, {imm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfredosum.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfredosum.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsext.vf4`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsext.vf4 {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwmulu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwmulu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg5e16.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg5e16.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vnmsac.vx`

- Initial assembly syntax: `Format("vd, xs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, xs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnmsac.vx {vd}, {xs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmv.v.x`

- Initial assembly syntax: `Format("vd, xs1")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, xs1") -> Format("vmv.v.x {vd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwsubu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwsubu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg6ei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg6ei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsbc.vvm`

- Initial assembly syntax: `Format("vd, vs2, vs1, v0")`
- Initial syntax operands: `v0, vd, vs1, vs2`
- Changed steps: `3`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs1, vs2] -> [vd, vs1, vs2]
Before syntax operands: `v0, vd, vs1, vs2`
After syntax operands: `vd, vs1, vs2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, v0") -> Format("vmsbc.vvm {vd}, {vs2}, {vs1}, v0")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vnclip.wx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnclip.wx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfrec7.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfrec7.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vl1re16.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl1re16.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg2ei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg2ei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlseg3e8ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg3e8ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsse16.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsse16.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg6ei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg6ei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vwmulsu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwmulsu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg8ei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg8ei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlseg2e64.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg2e64.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg5ei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg5ei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsne.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsne.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vse16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vse16.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vssseg7e16.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg7e16.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vmsif.m`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsif.m {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfdiv.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfdiv.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vadc.vxm`

- Initial assembly syntax: `Format("vd, vs2, xs1, v0")`
- Initial syntax operands: `v0, vd, vs2, xs1`
- Changed steps: `3`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs2, xs1] -> [vd, vs2, xs1]
Before syntax operands: `v0, vd, vs2, xs1`
After syntax operands: `vd, vs2, xs1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, v0") -> Format("vadc.vxm {vd}, {vs2}, {xs1}, v0")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vaadd.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vaadd.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg3e64.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg3e64.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vslide1down.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vslide1down.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmsub.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfmsub.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg8e32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg8e32.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlseg5e32ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg5e32ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg5ei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg5ei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vssseg4e8.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg4e8.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsll.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsll.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsra.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsra.vi {vd}, {vs2}, {uimm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg8e8.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg8e8.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfslide1down.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfslide1down.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfsgnj.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfsgnj.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vrsub.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vrsub.vi {vd}, {vs2}, {imm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg7e32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg7e32.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg6e16.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg6e16.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsext.vf8`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsext.vf8 {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vnmsub.vx`

- Initial assembly syntax: `Format("vd, xs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, xs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnmsub.vx {vd}, {xs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlseg7e8ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg7e8ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwcvt.x.f.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwcvt.x.f.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vnclipu.wx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnclipu.wx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmflt.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmflt.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsgtu.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsgtu.vi {vd}, {vs2}, {imm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg3ei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg3ei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vxor.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vxor.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg6e16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg6e16.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg4ei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg4ei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg4ei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg4ei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwmacc.vf`

- Initial assembly syntax: `Format("vd, fs1, vs2, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwmacc.vf {vd}, {fs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg2ei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg2ei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg3ei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg3ei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vslide1up.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vslide1up.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vle8ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vle8ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmadc.vvm`

- Initial assembly syntax: `Format("vd, vs2, vs1, v0")`
- Initial syntax operands: `v0, vd, vs1, vs2`
- Changed steps: `3`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs1, vs2] -> [vd, vs1, vs2]
Before syntax operands: `v0, vd, vs1, vs2`
After syntax operands: `vd, vs1, vs2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, v0") -> Format("vmadc.vvm {vd}, {vs2}, {vs1}, v0")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vzext.vf8`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vzext.vf8 {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmax.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmax.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg7e32.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg7e32.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwadd.wv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwadd.wv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vl2re8.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl2re8.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsoxei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vssseg7e32.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg7e32.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsuxei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vle32.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vle32.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg3ei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg3ei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfnmadd.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfnmadd.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg2ei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg2ei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwsub.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwsub.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssra.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssra.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vaadd.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vaadd.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg6e32ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg6e32ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vle64ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vle64ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vminu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vminu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vl8re16.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl8re16.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsll.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsll.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg2ei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg2ei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg7ei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg7ei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsuxei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlseg7e32ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg7e32ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vasub.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vasub.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg3ei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg3ei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmadd.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmadd.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vasubu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vasubu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vredand.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vredand.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwsub.wv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwsub.wv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg3ei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg3ei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg4ei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg4ei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfwmsac.vf`

- Initial assembly syntax: `Format("vd, fs1, vs2, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwmsac.vf {vd}, {fs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg4e64ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg4e64ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg4e16.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg4e16.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg8e8.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg8e8.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vl1re8.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl1re8.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfncvt.f.x.w`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfncvt.f.x.w {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vrsub.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vrsub.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfncvt.f.xu.w`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfncvt.f.xu.w {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg8e16ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg8e16ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg4ei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg4ei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg4ei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg4ei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vssseg6e32.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg6e32.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vl2re32.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl2re32.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg6ei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg6ei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vse8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vse8.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vle16.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vle16.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg6e8.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg6e8.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg5ei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg5ei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vrgather.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vrgather.vi {vd}, {vs2}, {uimm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vredmin.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vredmin.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vremu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vremu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg3ei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg3ei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsltu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsltu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vasub.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vasub.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsse64.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsse64.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vdiv.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vdiv.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg5e64ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg5e64ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg2e16.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg2e16.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg5e16ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg5e16ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfsqrt.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfsqrt.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwcvt.f.x.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwcvt.f.x.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmfne.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmfne.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwredosum.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwredosum.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssubu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssubu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg8e8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg8e8.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vredminu.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vredminu.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg4e32ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg4e32ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfncvt.rod.f.f.w`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfncvt.rod.f.f.w {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsra.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsra.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vminu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vminu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwadd.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwadd.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwmacc.vx`

- Initial assembly syntax: `Format("vd, xs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, xs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwmacc.vx {vd}, {xs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmacc.vf`

- Initial assembly syntax: `Format("vd, fs1, vs2, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfmacc.vf {vd}, {fs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsext.vf2`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsext.vf2 {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg7e64ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg7e64ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmaxu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmaxu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg3e32.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg3e32.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg5ei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg5ei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwmaccsu.vx`

- Initial assembly syntax: `Format("vd, xs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, xs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwmaccsu.vx {vd}, {xs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vle64.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vle64.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg2ei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg2ei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg8ei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg8ei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vl8re64.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl8re64.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg8e16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg8e16.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlseg6e64.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg6e64.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg3ei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg3ei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg2e64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg2e64.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsseg7e64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg7e64.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfmsub.vf`

- Initial assembly syntax: `Format("vd, fs1, vs2, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfmsub.vf {vd}, {fs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg3ei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg3ei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vssub.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssub.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsetivli`

- Initial assembly syntax: `Format("xd, uimm, vtypei")`
- Initial syntax operands: `uimm, vtypei, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, uimm, vtypei") -> Format("vsetivli {xd}, {uimm}, {vtypei}")

#### `assign_operand_types`

- operands: [vtypei:? bits{RV32=10,RV64=10}; uimm:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [vtypei:Unsigned Integer bits{RV32=10,RV64=10}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `vlsseg8e16.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg8e16.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg3e64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg3e64.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg4ei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg4ei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfredusum.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfredusum.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwmulsu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwmulsu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmadc.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1")`
- Initial syntax operands: `vd, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1") -> Format("vmadc.vx {vd}, {vs2}, {xs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg6e8.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg6e8.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssra.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssra.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vs4r.v`

- Initial assembly syntax: `Format("vs3, xs1")`
- Initial syntax operands: `vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, xs1") -> Format("vs4r.v {vs3}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsrl.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsrl.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vs2r.v`

- Initial assembly syntax: `Format("vs3, xs1")`
- Initial syntax operands: `vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, xs1") -> Format("vs2r.v {vs3}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg2ei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg2ei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsle.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsle.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmfne.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmfne.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmfge.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmfge.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmv.f.s`

- Initial assembly syntax: `Format("fd, vs2")`
- Initial syntax operands: `fd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, vs2") -> Format("vfmv.f.s {fd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `vluxseg8ei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg8ei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsaddu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsaddu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg3e32ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg3e32ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg8e32ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg8e32ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfrdiv.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfrdiv.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwmsac.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwmsac.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vs1r.v`

- Initial assembly syntax: `Format("vs3, xs1")`
- Initial syntax operands: `vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, xs1") -> Format("vs1r.v {vs3}, 0({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vmadd.vx`

- Initial assembly syntax: `Format("vd, xs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, xs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmadd.vx {vd}, {xs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmxor.mm`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vmxor.mm {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfirst.m`

- Initial assembly syntax: `Format("xd, vs2, vm")`
- Initial syntax operands: `vm, vs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfirst.m {xd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `vluxseg8ei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg8ei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vredmax.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vredmax.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg3ei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg3ei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vloxei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg5ei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg5ei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfwnmacc.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwnmacc.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsleu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsleu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg6ei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg6ei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsle.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsle.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmulh.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmulh.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfcvt.xu.f.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfcvt.xu.f.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfncvt.rtz.x.f.w`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfncvt.rtz.x.f.w {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmadd.vf`

- Initial assembly syntax: `Format("vd, fs1, vs2, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfmadd.vf {vd}, {fs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmv.s.f`

- Initial assembly syntax: `Format("vd, fs1")`
- Initial syntax operands: `fs1, vd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1") -> Format("vfmv.s.f {vd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg2e8ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg2e8ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg6ei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg6ei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmulh.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmulh.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmul.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfmul.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg4ei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg4ei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmseq.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmseq.vi {vd}, {vs2}, {imm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vslideup.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vslideup.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg5ei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg5ei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmin.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmin.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg4ei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg4ei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfnmsub.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfnmsub.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vl8re8.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl8re8.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmandn.mm`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vmandn.mm {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg7e16.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg7e16.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg7e8.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg7e8.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg3e8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg3e8.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vssseg5e8.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg5e8.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vluxei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwcvt.xu.f.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwcvt.xu.f.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg4ei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg4ei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsbc.vxm`

- Initial assembly syntax: `Format("vd, vs2, xs1, v0")`
- Initial syntax operands: `v0, vd, vs2, xs1`
- Changed steps: `3`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs2, xs1] -> [vd, vs2, xs1]
Before syntax operands: `v0, vd, vs2, xs1`
After syntax operands: `vd, vs2, xs1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, v0") -> Format("vsbc.vxm {vd}, {vs2}, {xs1}, v0")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfredmin.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfredmin.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsleu.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsleu.vi {vd}, {vs2}, {imm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg4e8.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg4e8.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg6ei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg6ei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmv1r.v`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vmv1r.v {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg3e16.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg3e16.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmadc.vim`

- Initial assembly syntax: `Format("vd, vs2, imm, v0")`
- Initial syntax operands: `imm, v0, vd, vs2`
- Changed steps: `3`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [imm, v0, vd, vs2] -> [imm, vd, vs2]
Before syntax operands: `imm, v0, vd, vs2`
After syntax operands: `imm, vd, vs2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, v0") -> Format("vmadc.vim {vd}, {vs2}, {imm}, v0")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg2e64.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg2e64.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg2ei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg2ei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg5e16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg5e16.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlseg4e8.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg4e8.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwsub.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwsub.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsne.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsne.vi {vd}, {vs2}, {imm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vl4re16.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl4re16.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg2e32.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg2e32.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmulhu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmulhu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg3e16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg3e16.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfcvt.f.xu.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfcvt.f.xu.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsbc.vvm`

- Initial assembly syntax: `Format("vd, vs2, vs1, v0")`
- Initial syntax operands: `v0, vd, vs1, vs2`
- Changed steps: `3`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs1, vs2] -> [vd, vs1, vs2]
Before syntax operands: `v0, vd, vs1, vs2`
After syntax operands: `vd, vs1, vs2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, v0") -> Format("vsbc.vvm {vd}, {vs2}, {vs1}, v0")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmin.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfmin.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vl4re8.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl4re8.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfsgnjn.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfsgnjn.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmin.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfmin.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssub.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssub.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vid.v`

- Initial assembly syntax: `Format("vd, vm")`
- Initial syntax operands: `vd, vm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vid.v {vd}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vadc.vvm`

- Initial assembly syntax: `Format("vd, vs2, vs1, v0")`
- Initial syntax operands: `v0, vd, vs1, vs2`
- Changed steps: `3`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs1, vs2] -> [vd, vs1, vs2]
Before syntax operands: `v0, vd, vs1, vs2`
After syntax operands: `vd, vs1, vs2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, v0") -> Format("vadc.vvm {vd}, {vs2}, {vs1}, v0")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmul.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmul.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwmul.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwmul.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vse32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vse32.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlseg2e16.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg2e16.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmseq.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmseq.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmslt.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmslt.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg3ei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg3ei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg6ei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg6ei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlseg5e8ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg5e8ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsaddu.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsaddu.vi {vd}, {vs2}, {imm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vnmsac.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnmsac.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg5e64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg5e64.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vl4re64.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl4re64.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwsubu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwsubu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfnmsub.vf`

- Initial assembly syntax: `Format("vd, fs1, vs2, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfnmsub.vf {vd}, {fs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg7ei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg7ei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg2ei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg2ei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlseg8e32.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg8e32.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg3e8.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg3e8.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg2ei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg2ei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vaaddu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vaaddu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsetvli`

- Initial assembly syntax: `Format("xd, xs1, vtypei")`
- Initial syntax operands: `vtypei, xd, xs1`
- Changed steps: `3`

#### `fix_vsetvli_operand_names`

- operands: [xs1:? bits{RV32=11,RV64=11}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [vtypei:? bits{RV32=11,RV64=11}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, vtypei") -> Format("vsetvli {xd}, {xs1}, {vtypei}")

#### `assign_operand_types`

- operands: [vtypei:? bits{RV32=11,RV64=11}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [vtypei:Unsigned Integer bits{RV32=11,RV64=11}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `vssrl.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssrl.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vrem.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vrem.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vnsra.wi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnsra.wi {vd}, {vs2}, {uimm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfredmax.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfredmax.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg7e64.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg7e64.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmv.v.v`

- Initial assembly syntax: `Format("vd, vs1")`
- Initial syntax operands: `vd, vs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1") -> Format("vmv.v.v {vd}, {vs1}")

#### `assign_operand_types`

- operands: [vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg3e8.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg3e8.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg4e16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg4e16.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfncvt.rtz.xu.f.w`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfncvt.rtz.xu.f.w {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg3e16ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg3e16ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg4e64.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg4e64.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg2e16ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg2e16ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmsac.vf`

- Initial assembly syntax: `Format("vd, fs1, vs2, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfmsac.vf {vd}, {fs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg5ei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg5ei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vssseg6e8.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg6e8.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlseg3e64ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg3e64ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfcvt.rtz.x.f.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfcvt.rtz.x.f.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg2e8.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg2e8.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfnmacc.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfnmacc.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vle16ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vle16ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg4e32.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg4e32.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfwredusum.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwredusum.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwadd.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwadd.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg4ei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg4ei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vl8re32.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl8re32.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg5ei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg5ei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg3ei32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg3ei32.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg2ei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg2ei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg6e16.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg6e16.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg3e8.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg3e8.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg6ei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg6ei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg5e16.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg5e16.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg8e8ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg8e8ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vor.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vor.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsaddu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsaddu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwmaccu.vx`

- Initial assembly syntax: `Format("vd, xs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, xs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwmaccu.vx {vd}, {xs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg2e16.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg2e16.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vmsbc.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vmsbc.vv {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vrgather.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vrgather.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg4ei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg4ei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vnclip.wv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnclip.wv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vredor.vs`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vredor.vs {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmsac.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfmsac.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vrgather.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vrgather.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg5e32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg5e32.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vssseg7e8.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg7e8.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vnsrl.wv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnsrl.wv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg3e64.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg3e64.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vmorn.mm`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vmorn.mm {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg2ei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg2ei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfwnmacc.vf`

- Initial assembly syntax: `Format("vd, fs1, vs2, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwnmacc.vf {vd}, {fs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfcvt.x.f.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfcvt.x.f.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsub.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsub.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg6e64.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg6e64.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg6ei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg6ei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vmerge.vvm`

- Initial assembly syntax: `Format("vd, vs2, vs1, v0")`
- Initial syntax operands: `v0, vd, vs1, vs2`
- Changed steps: `3`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs1, vs2] -> [vd, vs1, vs2]
Before syntax operands: `v0, vd, vs1, vs2`
After syntax operands: `vd, vs1, vs2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, v0") -> Format("vmerge.vvm {vd}, {vs2}, {vs1}, v0")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsbf.m`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsbf.m {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg8ei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg8ei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vwsub.wx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwsub.wx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmin.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmin.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg3e32.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg3e32.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vzext.vf4`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vzext.vf4 {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmand.mm`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vmand.mm {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfcvt.f.x.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfcvt.f.x.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vl2re16.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl2re16.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwaddu.wx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwaddu.wx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmflt.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmflt.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfnmsac.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfnmsac.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwaddu.wv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwaddu.wv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg7ei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg7ei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwaddu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwaddu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmax.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfmax.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vnclipu.wi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnclipu.wi {vd}, {vs2}, {uimm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssubu.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssubu.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsle.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsle.vi {vd}, {vs2}, {imm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vnclip.wi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnclip.wi {vd}, {vs2}, {uimm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwcvt.rtz.x.f.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwcvt.rtz.x.f.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfsub.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfsub.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg8e32.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg8e32.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmv8r.v`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vmv8r.v {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg6ei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg6ei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vslidedown.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vslidedown.vi {vd}, {vs2}, {uimm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; uimm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; uimm:Unsigned Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg2ei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg2ei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg8ei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg8ei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg2e64.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg2e64.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfsgnjn.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfsgnjn.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg3e32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg3e32.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vssseg8e32.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg8e32.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg5ei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg5ei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlm.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vlm.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfsgnjx.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfsgnjx.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmax.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmax.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg8ei8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg8ei8.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vle8.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vle8.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg4e32.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg4e32.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg3ei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg3ei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg8ei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg8ei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfsub.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfsub.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwsub.wf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwsub.wf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwmacc.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwmacc.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwcvt.f.f.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwcvt.f.f.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg4e16ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg4e16ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg2e32.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg2e32.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg8e64.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg8e64.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsub.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsub.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfncvt.f.f.w`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfncvt.f.f.w {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmfgt.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmfgt.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmseq.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmseq.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg7e32.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg7e32.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg7e64.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg7e64.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vxor.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vxor.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg6e32.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg6e32.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg7ei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg7ei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmnand.mm`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vmnand.mm {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg8e64.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg8e64.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg4ei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg4ei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vmacc.vx`

- Initial assembly syntax: `Format("vd, xs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, xs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmacc.vx {vd}, {xs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg5e8.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg5e8.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssrl.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssrl.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vxor.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vxor.vi {vd}, {vs2}, {imm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vl1re64.v`

- Initial assembly syntax: `Format("vd, (xs1)")`
- Initial syntax operands: `vd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1)") -> Format("vl1re64.v {vd}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg6ei8.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg6ei8.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwmul.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwmul.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsoxseg8ei16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsoxseg8ei16.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg7ei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg7ei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmerge.vxm`

- Initial assembly syntax: `Format("vd, vs2, xs1, v0")`
- Initial syntax operands: `v0, vd, vs2, xs1`
- Changed steps: `3`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs2, xs1] -> [vd, vs2, xs1]
Before syntax operands: `v0, vd, vs2, xs1`
After syntax operands: `vd, vs2, xs1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, v0") -> Format("vmerge.vxm {vd}, {vs2}, {xs1}, v0")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsadd.vi`

- Initial assembly syntax: `Format("vd, vs2, imm, vm")`
- Initial syntax operands: `imm, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsadd.vi {vd}, {vs2}, {imm}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsmul.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsmul.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg7e64.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg7e64.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg5e32.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg5e32.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwadd.wx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwadd.wx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg7e8.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg7e8.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg5e64.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg5e64.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vssseg5e16.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg5e16.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vssseg5e32.v`

- Initial assembly syntax: `Format("vs3, (xs1), xs2, vm")`
- Initial syntax operands: `vm, vs3, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vssseg5e32.v {vs3}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vmsleu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsleu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg5e64.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg5e64.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmulhu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmulhu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg6e64ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg6e64ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmadc.vxm`

- Initial assembly syntax: `Format("vd, vs2, xs1, v0")`
- Initial syntax operands: `v0, vd, vs2, xs1`
- Changed steps: `3`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [v0, vd, vs2, xs1] -> [vd, vs2, xs1]
Before syntax operands: `v0, vd, vs2, xs1`
After syntax operands: `vd, vs2, xs1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, v0") -> Format("vmadc.vxm {vd}, {vs2}, {xs1}, v0")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsuxseg7ei64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vs2, vm")`
- Initial syntax operands: `vm, vs2, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsuxseg7ei64.v {vs3}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsm.v`

- Initial assembly syntax: `Format("vs3, (xs1)")`
- Initial syntax operands: `vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1)") -> Format("vsm.v {vs3}, ({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlseg4e32.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg4e32.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg7e8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg7e8.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsseg2e8.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg2e8.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfrsqrt7.v`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfrsqrt7.v {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg6e32.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg6e32.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vadd.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vadd.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg5ei16.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg5ei16.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg8e8.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg8e8.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfadd.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfadd.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwsub.wv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwsub.wv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmsof.m`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmsof.m {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vadd.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vadd.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmaxu.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmaxu.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vcompress.vm`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vcompress.vm {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vnclipu.wv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vnclipu.wv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfadd.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfadd.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmfle.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmfle.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmul.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmul.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfncvt.xu.f.w`

- Initial assembly syntax: `Format("vd, vs2, vm")`
- Initial syntax operands: `vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfncvt.xu.f.w {vd}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmfeq.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vmfeq.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlse8.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlse8.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vmerge.vim`

- Initial assembly syntax: `Format("vd, vs2, imm, v0")`
- Initial syntax operands: `imm, v0, vd, vs2`
- Changed steps: `3`

#### `fix_vector_v0_hardcoded_operands`

- syntax_operands: [imm, v0, vd, vs2] -> [imm, vd, vs2]
Before syntax operands: `imm, v0, vd, vs2`
After syntax operands: `imm, vd, vs2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, imm, v0") -> Format("vmerge.vim {vd}, {vs2}, {imm}, v0")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; imm:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; imm:Signed Integer bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlseg8e64ff.v`

- Initial assembly syntax: `Format("vd, (xs1), vm")`
- Initial syntax operands: `vd, vm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlseg8e64ff.v {vd}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg2e16.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg2e16.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vsseg8e64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg8e64.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vse64.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vse64.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vmor.mm`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vmor.mm {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwadd.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwadd.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfmul.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfmul.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwnmsac.vf`

- Initial assembly syntax: `Format("vd, fs1, vs2, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwnmsac.vf {vd}, {fs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg5ei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg5ei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsadd.vx`

- Initial assembly syntax: `Format("vd, vs2, xs1, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, xs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsadd.vx {vd}, {vs2}, {xs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfdiv.vf`

- Initial assembly syntax: `Format("vd, vs2, fs1, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, fs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfdiv.vf {vd}, {vs2}, {fs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vlse16.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlse16.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vluxseg4ei64.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vluxseg4ei64.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vloxseg7ei32.v`

- Initial assembly syntax: `Format("vd, (xs1), vs2, vm")`
- Initial syntax operands: `vd, vm, vs2, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vloxseg7ei32.v {vd}, ({xs1}), {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg6e32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg6e32.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vlsseg2e32.v`

- Initial assembly syntax: `Format("vd, (xs1), xs2, vm")`
- Initial syntax operands: `vd, vm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, (xs1), xs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vlsseg2e32.v {vd}, ({xs1}), {xs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfnmacc.vf`

- Initial assembly syntax: `Format("vd, fs1, vs2, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfnmacc.vf {vd}, {fs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vwmul.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vwmul.vv {vd}, {vs2}, {vs1}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsseg4e32.v`

- Initial assembly syntax: `Format("vs3, (xs1), vm")`
- Initial syntax operands: `vm, vs3, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vs3, (xs1), vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vsseg4e32.v {vs3}, ({xs1}){vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; xs1:? bits{RV32=5,RV64=5}; vs3:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; xs1:Integer Register bits{RV32=5,RV64=5}; vs3:Vector Register bits{RV32=5,RV64=5}]

### `vfwmaccbf16.vv`

- Initial assembly syntax: `Format("vd, vs1, vs2, vm")`
- Initial syntax operands: `vd, vm, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwmaccbf16.vv {vd}, {vs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vfwmaccbf16.vf`

- Initial assembly syntax: `Format("vd, fs1, vs2, vm")`
- Initial syntax operands: `fs1, vd, vm, vs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, fs1, vs2, vm") -> RustCode("{\n    let vm_suffix = if *vm {\n        \"\"\n    } else {\n        \", v0.t\"\n    };\n    format!(\"vfwmaccbf16.vf {vd}, {fs1}, {vs2}{vm_suffix}\")\n}")

#### `assign_operand_types`

- operands: [vm:? bits{RV32=1,RV64=1}; vs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vm:Unsigned Integer bits{RV32=1,RV64=1}; vs2:Vector Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `sc.w`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"sc.w{suffix} {xd}, {xs2}, 0({xs1})\")\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1} restr{multiple_of=2}; rl:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1} restr{multiple_of=2}; rl:Unsigned Integer bits{RV32=1,RV64=1} restr{multiple_of=2}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sc.d`

- Initial assembly syntax: `Format("xd, xs2, (xs1)")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs2, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"sc.d{suffix} {xd}, {xs2}, 0({xs1})\")\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV64=1}; rl:? bits{RV64=1}; xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [aq:Unsigned Integer bits{RV64=1}; rl:Unsigned Integer bits{RV64=1}; xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `lr.w`

- Initial assembly syntax: `Format("xd, (xs1)")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [aq:? bits{RV32=1,RV64=1} restr{multiple_of=2}; rl:? bits{RV32=1,RV64=1} restr{multiple_of=2}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [aq:? bits{RV32=1,RV64=1} restr{multiple_of=2}; rl:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"lr.w{suffix} {xd}, 0({xs1})\")\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV32=1,RV64=1} restr{multiple_of=2}; rl:? bits{RV32=1,RV64=1} restr{multiple_of=2}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [aq:Unsigned Integer bits{RV32=1,RV64=1} restr{multiple_of=2}; rl:Unsigned Integer bits{RV32=1,RV64=1} restr{multiple_of=2}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `lr.d`

- Initial assembly syntax: `Format("xd, (xs1)")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, (xs1)") -> RustCode("{\n    let suffix = if *aq && *rl {\n        \".aqrl\"\n    } else if *aq {\n        \".aq\"\n    } else if *rl {\n        \".rl\"\n    } else {\n        \"\"\n    };\n    format!(\"lr.d{suffix} {xd}, 0({xs1})\")\n}")

#### `assign_operand_types`

- operands: [aq:? bits{RV64=1} restr{multiple_of=2}; rl:? bits{RV64=1} restr{multiple_of=2}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [aq:Unsigned Integer bits{RV64=1} restr{multiple_of=2}; rl:Unsigned Integer bits{RV64=1} restr{multiple_of=2}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `sctrclr`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("sctrclr")

### `bext`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("bext {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `bclri`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [shamt:? bits{RV32=5,RV64=6}; rd:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [shamt:? bits{RV32=5,RV64=6}; xd:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, shamt") -> Format("bclri {xd}, {xs1}, {shamt}")

#### `assign_operand_types`

- operands: [shamt:? bits{RV32=5,RV64=6}; xd:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [shamt:Unsigned Integer bits{RV32=5,RV64=6}; xd:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `binvi`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; rs1:? bits{RV32=5,RV64=5}] -> [xd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, shamt") -> Format("binvi {xd}, {xs1}, {shamt}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; xs1:? bits{RV32=5,RV64=5}] -> [xd:Integer Register bits{RV32=5,RV64=5}; shamt:Unsigned Integer bits{RV32=5,RV64=6}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `bexti`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}] -> [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, shamt") -> Format("bexti {xd}, {xs1}, {shamt}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}; shamt:Unsigned Integer bits{RV32=5,RV64=6}]

### `bclr`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("bclr {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `binv`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("binv {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `bseti`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; rs1:? bits{RV32=5,RV64=5}] -> [xd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, shamt") -> Format("bseti {xd}, {xs1}, {shamt}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; xs1:? bits{RV32=5,RV64=5}] -> [xd:Integer Register bits{RV32=5,RV64=5}; shamt:Unsigned Integer bits{RV32=5,RV64=6}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `bset`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("bset {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `cm.pop`

- Initial assembly syntax: `Format("reg_list, stack_adj")`
- Initial syntax operands: `reg_list, stack_adj`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("reg_list, stack_adj") -> RustCode("{\n    let reg_list_str = saved_reg_list_with_stack_adj.get_saved_reg_list_string();\n    let stack_adj = saved_reg_list_with_stack_adj.get_stack_adjustment();\n    format!(\"cm.pop {}, {}\", reg_list_str, stack_adj)\n}")

### `cm.push`

- Initial assembly syntax: `Format("reg_list, -stack_adj")`
- Initial syntax operands: `reg_list, stack_adj`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("reg_list, -stack_adj") -> RustCode("{\n    let reg_list_str = saved_reg_list_with_stack_adj.get_saved_reg_list_string();\n    let stack_adj = saved_reg_list_with_stack_adj.get_stack_adjustment();\n    format!(\"cm.push {}, -{}\", reg_list_str, stack_adj)\n}")

### `cm.mva01s`

- Initial assembly syntax: `Format("r1s, r2s")`
- Initial syntax operands: `r1s, r2s`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("r1s, r2s") -> Format("cm.mva01s {r1s}, {r2s}")

#### `assign_operand_types`

- operands: [r1s:? bits{RV32=3,RV64=3}; r2s:? bits{RV32=3,RV64=3}] -> [r1s:Saved Integer Register bits{RV32=3,RV64=3}; r2s:Saved Integer Register bits{RV32=3,RV64=3}]

### `cm.mvsa01`

- Initial assembly syntax: `Format("r1s, r2s")`
- Initial syntax operands: `r1s, r2s`
- Changed steps: `2`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("r1s, r2s") -> Format("cm.mvsa01 {ne_r1s_r2s}")

### `cm.popretz`

- Initial assembly syntax: `Format("reg_list, stack_adj")`
- Initial syntax operands: `reg_list, stack_adj`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("reg_list, stack_adj") -> RustCode("{\n    let reg_list_str = saved_reg_list_with_stack_adj.get_saved_reg_list_string();\n    let stack_adj = saved_reg_list_with_stack_adj.get_stack_adjustment();\n    format!(\"cm.popretz {}, {}\", reg_list_str, stack_adj)\n}")

### `cm.popret`

- Initial assembly syntax: `Format("reg_list, stack_adj")`
- Initial syntax operands: `reg_list, stack_adj`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("reg_list, stack_adj") -> RustCode("{\n    let reg_list_str = saved_reg_list_with_stack_adj.get_saved_reg_list_string();\n    let stack_adj = saved_reg_list_with_stack_adj.get_stack_adjustment();\n    format!(\"cm.popret {}, {}\", reg_list_str, stack_adj)\n}")

### `andi`

- Initial assembly syntax: `Format("xd, xs1, imm")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, imm") -> Format("andi {xd}, {xs1}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sltiu`

- Initial assembly syntax: `Format("xd, xs1, imm")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, imm") -> Format("sltiu {xd}, {xs1}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `addiw`

- Initial assembly syntax: `Format("xd, xs1, imm")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, imm") -> Format("addiw {xd}, {xs1}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV64=12}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [imm:Signed Integer bits{RV64=12}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `lbu`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> Format("lbu {xd}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sh`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, imm(xs1)") -> Format("sh {xs2}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `srliw`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, shamt") -> Format("srliw {xd}, {xs1}, {shamt}")

#### `assign_operand_types`

- operands: [shamt:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [shamt:Unsigned Integer bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `ecall`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("ecall")

### `lui`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm") -> Format("lui {xd}, {uimm}")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=20,RV64=20} restr{multiple_of=4096}; xd:? bits{RV32=5,RV64=5}] -> [uimm:Unsigned Integer bits{RV32=20,RV64=20} restr{multiple_of=4096}; xd:Integer Register bits{RV32=5,RV64=5}]

### `or`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("or {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `lwu`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> Format("lwu {xd}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV64=12}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [imm:Signed Integer bits{RV64=12}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `lw`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> Format("lw {xd}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `slti`

- Initial assembly syntax: `Format("xd, xs1, imm")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, imm") -> Format("slti {xd}, {xs1}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `jalr`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> Format("jalr {xd}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sw`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, imm(xs1)") -> Format("sw {xs2}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `lb`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> Format("lb {xd}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `blt`

- Initial assembly syntax: `Format("xs1, xs2, imm")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2, imm") -> Format("blt {xs1}, {xs2}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12} restr{multiple_of=2}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12} restr{multiple_of=2}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `srlw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("srlw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `sraiw`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, shamt") -> Format("sraiw {xd}, {xs1}, {shamt}")

#### `assign_operand_types`

- operands: [shamt:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [shamt:Unsigned Integer bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `slliw`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, shamt") -> Format("slliw {xd}, {xs1}, {shamt}")

#### `assign_operand_types`

- operands: [shamt:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [shamt:Unsigned Integer bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `mret`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("mret")

### `srli`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, shamt") -> Format("srli {xd}, {xs1}, {shamt}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; xs1:? bits{RV32=5,RV64=5}] -> [xd:Integer Register bits{RV32=5,RV64=5}; shamt:Unsigned Integer bits{RV32=5,RV64=6}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `bge`

- Initial assembly syntax: `Format("xs1, xs2, imm")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2, imm") -> Format("bge {xs1}, {xs2}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12} restr{multiple_of=2}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12} restr{multiple_of=2}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `sra`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sra {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `lh`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> Format("lh {xd}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sraw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sraw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `and`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("and {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `subw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("subw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `ld`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> Format("ld {xd}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV64=12}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [imm:Signed Integer bits{RV64=12}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `ori`

- Initial assembly syntax: `Format("xd, xs1, imm")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, imm") -> Format("ori {xd}, {xs1}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `addi`

- Initial assembly syntax: `Format("xd, xs1, imm")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, imm") -> Format("addi {xd}, {xs1}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `xori`

- Initial assembly syntax: `Format("xd, xs1, imm")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, imm") -> Format("xori {xd}, {xs1}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `srl`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("srl {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `slt`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("slt {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sub`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sub {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sb`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, imm(xs1)") -> Format("sb {xs2}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `sltu`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sltu {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `addw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("addw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `wfi`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("wfi")

### `xor`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("xor {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `add`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("add {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `bgeu`

- Initial assembly syntax: `Format("xs1, xs2, imm")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2, imm") -> Format("bgeu {xs1}, {xs2}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12} restr{multiple_of=2}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12} restr{multiple_of=2}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `slli`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, shamt") -> Format("slli {xd}, {xs1}, {shamt}")

#### `assign_operand_types`

- operands: [shamt:? bits{RV32=5,RV64=6}; xd:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [shamt:Unsigned Integer bits{RV32=5,RV64=6}; xd:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `sllw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sllw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `bne`

- Initial assembly syntax: `Format("xs1, xs2, imm")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2, imm") -> Format("bne {xs1}, {xs2}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12} restr{multiple_of=2}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12} restr{multiple_of=2}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `fence.tso`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("fence.tso")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `ebreak`

- Initial assembly syntax: `Format("")`
- Initial syntax operands: ``
- Changed steps: `1`

#### `generate_assembly_syntax`

- assembly_syntax: Format("") -> Format("ebreak")

### `beq`

- Initial assembly syntax: `Format("xs1, xs2, imm")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2, imm") -> Format("beq {xs1}, {xs2}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12} restr{multiple_of=2}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12} restr{multiple_of=2}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `auipc`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm") -> Format("auipc {xd}, {uimm}")

#### `assign_operand_types`

- operands: [uimm:? bits{RV32=20,RV64=20} restr{multiple_of=4096}; xd:? bits{RV32=5,RV64=5}] -> [uimm:Unsigned Integer bits{RV32=20,RV64=20} restr{multiple_of=4096}; xd:Integer Register bits{RV32=5,RV64=5}]

### `lhu`

- Initial assembly syntax: `Format("xd, imm(xs1)")`
- Initial syntax operands: `imm, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm(xs1)") -> Format("lhu {xd}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `bltu`

- Initial assembly syntax: `Format("xs1, xs2, imm")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs1, xs2, imm") -> Format("bltu {xs1}, {xs2}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12} restr{multiple_of=2}; xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12} restr{multiple_of=2}; xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `jal`

- Initial assembly syntax: `Format("xd, imm")`
- Initial syntax operands: `imm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, imm") -> Format("jal {xd}, {imm}")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=20,RV64=20} restr{multiple_of=2}; xd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=20,RV64=20} restr{multiple_of=2}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fence`

- Initial assembly syntax: `Format("pred, succ")`
- Initial syntax operands: `pred, succ`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("pred, succ") -> Format("fence {pred}, {succ}")

#### `assign_operand_types`

- operands: [fm:? bits{RV32=4,RV64=4}; pred:? bits{RV32=4,RV64=4}; succ:? bits{RV32=4,RV64=4}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fm:Unsigned Integer bits{RV32=4,RV64=4}; pred:Fence Mode bits{RV32=4,RV64=4}; succ:Fence Mode bits{RV32=4,RV64=4}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `sd`

- Initial assembly syntax: `Format("xs2, imm(xs1)")`
- Initial syntax operands: `imm, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, imm(xs1)") -> Format("sd {xs2}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV64=12}; xs1:? bits{RV64=5}; xs2:? bits{RV64=5}] -> [imm:Signed Integer bits{RV64=12}; xs1:Integer Register bits{RV64=5}; xs2:Integer Register bits{RV64=5}]

### `srai`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, shamt") -> Format("srai {xd}, {xs1}, {shamt}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}] -> [xd:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; shamt:Unsigned Integer bits{RV32=5,RV64=6}]

### `sll`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("sll {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `vghsh.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vghsh.vv {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vgmul.vv`

- Initial assembly syntax: `Format("vd, vs2")`
- Initial syntax operands: `vd, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2") -> Format("vgmul.vv {vd}, {vs2}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `clmul`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("clmul {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `rori`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; rs1:? bits{RV32=5,RV64=5}] -> [xd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, shamt") -> Format("rori {xd}, {xs1}, {shamt}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=5,RV64=5}; shamt:? bits{RV32=5,RV64=6}; xs1:? bits{RV32=5,RV64=5}] -> [xd:Integer Register bits{RV32=5,RV64=5}; shamt:Unsigned Integer bits{RV32=5,RV64=6}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `rorw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("rorw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `orn`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("orn {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `ror`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("ror {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `roriw`

- Initial assembly syntax: `Format("xd, xs1, shamt")`
- Initial syntax operands: `shamt, xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [shamt:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [shamt:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, shamt") -> Format("roriw {xd}, {xs1}, {shamt}")

#### `assign_operand_types`

- operands: [shamt:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [shamt:Unsigned Integer bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `rol`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("rol {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `clmulh`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("clmulh {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `rolw`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV64=5}; rs1:? bits{RV64=5}; rd:? bits{RV64=5}] -> [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("rolw {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `rev8`

- Initial assembly syntax: `Format("xd, xs1")`
- Initial syntax operands: `xd, xs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}] -> [xd:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1") -> Format("rev8 {xd}, {xs1}")

#### `assign_operand_types`

- operands: [xd:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [xd:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `andn`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("andn {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `xnor`

- Initial assembly syntax: `Format("xd, xs1, xs2")`
- Initial syntax operands: `xd, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rs2:? bits{RV32=5,RV64=5}; rs1:? bits{RV32=5,RV64=5}; rd:? bits{RV32=5,RV64=5}] -> [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, xs1, xs2") -> Format("xnor {xd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [xs2:Integer Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `froundnx.s`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("froundnx.s {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsqrt.s`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fsqrt.s {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsw`

- Initial assembly syntax: `Format("fs2, imm(xs1)")`
- Initial syntax operands: `fs2, imm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fs2, imm(xs1)") -> Format("fsw {fs2}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; fs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; fs2:Floating Point Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `fmax.s`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fmax.s {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.s.w`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.s.w {fd}, {xs1}, {rm}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fminm.s`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fminm.s {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmin.s`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fmin.s {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fltq.s`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("fltq.s {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fmul.s`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fmul.s {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmv.w.x`

- Initial assembly syntax: `Format("fd, xs1")`
- Initial syntax operands: `fd, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1") -> Format("fmv.w.x {fd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fdiv.s`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fdiv.s {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fle.s`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("fle.s {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fsgnjx.s`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fsgnjx.s {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fli.s`

- Initial assembly syntax: `Format("fd, xs1")`
- Initial syntax operands: `fd, xs1`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1") -> Format("fli.s {fd}, {uimm}")

#### `assign_operand_types`

- operands: [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmaxm.s`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fmaxm.s {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmsub.s`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fmsub.s {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsgnj.s`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fsgnj.s {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fclass.s`

- Initial assembly syntax: `Format("xd, fs1")`
- Initial syntax operands: `fs1, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1") -> Format("fclass.s {xd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fcvt.s.l`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.s.l {fd}, {xs1}, {rm}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; rm:? bits{RV64=3}; fd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; fd:Floating Point Register bits{RV64=5}]

### `fsub.s`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fsub.s {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.l.s`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.l.s {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV64=5}; rm:? bits{RV64=3}; xd:? bits{RV64=5}] -> [fs1:Floating Point Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; xd:Integer Register bits{RV64=5}]

### `fcvt.lu.s`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.lu.s {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV64=5}; rm:? bits{RV64=3}; xd:? bits{RV64=5}] -> [fs1:Floating Point Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; xd:Integer Register bits{RV64=5}]

### `fcvt.w.s`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.w.s {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fround.s`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fround.s {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.s.lu`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.s.lu {fd}, {xs1}, {rm}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; rm:? bits{RV64=3}; fd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; fd:Floating Point Register bits{RV64=5}]

### `flw`

- Initial assembly syntax: `Format("fd, imm(xs1)")`
- Initial syntax operands: `fd, imm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, imm(xs1)") -> Format("flw {fd}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fnmsub.s`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fnmsub.s {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.wu.s`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.wu.s {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; xd:Integer Register bits{RV32=5,RV64=5}]

### `feq.s`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("feq.s {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fnmadd.s`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fnmadd.s {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsgnjn.s`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fsgnjn.s {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fadd.s`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fadd.s {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmv.x.w`

- Initial assembly syntax: `Format("xd, fs1")`
- Initial syntax operands: `fs1, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1") -> Format("fmv.x.w {xd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `flt.s`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("flt.s {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fcvt.s.wu`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.s.wu {fd}, {xs1}, {rm}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fleq.s`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("fleq.s {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fmadd.s`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fmadd.s {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.q.d`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fcvt.q.d {fd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmax.q`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fmax.q {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsgnjn.q`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fsgnjn.q {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsgnj.q`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fsgnj.q {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.q.wu`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.q.wu {fd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmadd.q`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fmadd.q {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fround.q`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fround.q {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fadd.q`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fadd.q {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fminm.q`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fminm.q {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fli.q`

- Initial assembly syntax: `Format("fd, xs1")`
- Initial syntax operands: `fd, xs1`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1") -> Format("fli.q {fd}, {uimm}")

#### `assign_operand_types`

- operands: [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [uimm:FLI Constant bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmul.q`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fmul.q {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fdiv.q`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fdiv.q {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fclass.q`

- Initial assembly syntax: `Format("xd, fs1")`
- Initial syntax operands: `fs1, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1") -> Format("fclass.q {xd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fsgnjx.q`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fsgnjx.q {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmin.q`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fmin.q {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.q.h`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fcvt.q.h {fd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.w.q`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.w.q {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fmvp.q.x`

- Initial assembly syntax: `Format("fd, xs1, xs2")`
- Initial syntax operands: `fd, xs1, xs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, xs2") -> Format("fmvp.q.x {fd}, {xs1}, {xs2}")

#### `assign_operand_types`

- operands: [xs2:? bits{RV64=5}; xs1:? bits{RV64=5}; fd:? bits{RV64=5}] -> [xs2:Integer Register bits{RV64=5}; xs1:Integer Register bits{RV64=5}; fd:Floating Point Register bits{RV64=5}]

### `fmsub.q`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fmsub.q {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `froundnx.q`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("froundnx.q {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fltq.q`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fltq.q {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fcvt.wu.q`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.wu.q {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; xd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fcvt.d.q`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fcvt.d.q {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fleq.q`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("fleq.q {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fcvt.q.s`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fcvt.q.s {fd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fsq`

- Initial assembly syntax: `Format("fs2, imm(xs1)")`
- Initial syntax operands: `fs2, imm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fs2, imm(xs1)") -> Format("fsq {fs2}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; fs2:? bits{RV32=5,RV64=5}; xs1:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; fs2:Floating Point Register bits{RV32=5,RV64=5}; xs1:Integer Register bits{RV32=5,RV64=5}]

### `fcvt.q.lu`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.q.lu {fd}, {xs1}, {rm}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; rm:? bits{RV64=3}; fd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; fd:Floating Point Register bits{RV64=5}]

### `flq`

- Initial assembly syntax: `Format("fd, xs1, imm")`
- Initial syntax operands: `fd, imm, xs1`
- Changed steps: `3`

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


#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, imm") -> Format("flq {fd}, {imm}({xs1})")

#### `assign_operand_types`

- operands: [imm:? bits{RV32=12,RV64=12}; xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [imm:Signed Integer bits{RV32=12,RV64=12}; xs1:Integer Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.q.w`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `3`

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

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.q.w {fd}, {xs1}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmvh.x.q`

- Initial assembly syntax: `Format("xd, fs1")`
- Initial syntax operands: `fs1, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1") -> Format("fmvh.x.q {xd}, {fs1}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV64=5}; xd:? bits{RV64=5}] -> [fs1:Floating Point Register bits{RV64=5}; xd:Integer Register bits{RV64=5}]

### `feq.q`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("feq.q {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fcvt.l.q`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.l.q {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV64=5}; rm:? bits{RV64=3}; xd:? bits{RV64=5}] -> [fs1:Floating Point Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; xd:Integer Register bits{RV64=5}]

### `fsub.q`

- Initial assembly syntax: `Format("fd, fs1, fs2, rm")`
- Initial syntax operands: `fd, fs1, fs2, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, rm") -> Format("fsub.q {fd}, {fs1}, {fs2}, {rm}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.lu.q`

- Initial assembly syntax: `Format("xd, fs1, rm")`
- Initial syntax operands: `fs1, rm, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, rm") -> Format("fcvt.lu.q {xd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV64=5}; rm:? bits{RV64=3}; xd:? bits{RV64=5}] -> [fs1:Floating Point Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; xd:Integer Register bits{RV64=5}]

### `fnmsub.q`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fnmsub.q {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.q.l`

- Initial assembly syntax: `Format("fd, xs1, rm")`
- Initial syntax operands: `fd, rm, xs1`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, xs1, rm") -> Format("fcvt.q.l {fd}, {xs1}, {rm}")

#### `assign_operand_types`

- operands: [xs1:? bits{RV64=5}; rm:? bits{RV64=3}; fd:? bits{RV64=5}] -> [xs1:Integer Register bits{RV64=5}; rm:Round Mode bits{RV64=3}; fd:Floating Point Register bits{RV64=5}]

### `fsqrt.q`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fsqrt.q {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fcvt.s.q`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fcvt.s.q {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fmaxm.q`

- Initial assembly syntax: `Format("fd, fs1, fs2")`
- Initial syntax operands: `fd, fs1, fs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2") -> Format("fmaxm.q {fd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; fd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `fle.q`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("fle.q {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fnmadd.q`

- Initial assembly syntax: `Format("fd, fs1, fs2, fs3, rm")`
- Initial syntax operands: `fd, fs1, fs2, fs3, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, fs2, fs3, rm") -> Format("fnmadd.q {fd}, {fs1}, {fs2}, {fs3}, {rm}")

#### `assign_operand_types`

- operands: [fs3:? bits{RV32=5,RV64=5}; fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs3:Floating Point Register bits{RV32=5,RV64=5}; fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `flt.q`

- Initial assembly syntax: `Format("xd, fs1, fs2")`
- Initial syntax operands: `fs1, fs2, xd`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("xd, fs1, fs2") -> Format("flt.q {xd}, {fs1}, {fs2}")

#### `assign_operand_types`

- operands: [fs2:? bits{RV32=5,RV64=5}; fs1:? bits{RV32=5,RV64=5}; xd:? bits{RV32=5,RV64=5}] -> [fs2:Floating Point Register bits{RV32=5,RV64=5}; fs1:Floating Point Register bits{RV32=5,RV64=5}; xd:Integer Register bits{RV32=5,RV64=5}]

### `fcvt.h.q`

- Initial assembly syntax: `Format("fd, fs1, rm")`
- Initial syntax operands: `fd, fs1, rm`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("fd, fs1, rm") -> Format("fcvt.h.q {fd}, {fs1}, {rm}")

#### `assign_operand_types`

- operands: [fs1:? bits{RV32=5,RV64=5}; rm:? bits{RV32=3,RV64=3}; fd:? bits{RV32=5,RV64=5}] -> [fs1:Floating Point Register bits{RV32=5,RV64=5}; rm:Round Mode bits{RV32=3,RV64=3}; fd:Floating Point Register bits{RV32=5,RV64=5}]

### `ld`

- Initial assembly syntax: `Format("rd, offset(rs1)")`
- Initial syntax operands: `offset, rd, rs1`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [rd:? bits{RV32=5,RV64=5} restr{multiple_of=2}; rs1:? bits{RV32=5,RV64=5}; imm:? bits{RV32=12,RV64=12}] -> [rd:? bits{RV32=5,RV64=5} restr{multiple_of=2}; rs1:? bits{RV32=5,RV64=5}; offset:? bits{RV32=12,RV64=12}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("rd, offset(rs1)") -> Format("ld {rd}, {offset}({rs1})")

#### `assign_operand_types`

- operands: [rd:? bits{RV32=5,RV64=5} restr{multiple_of=2}; rs1:? bits{RV32=5,RV64=5}; offset:? bits{RV32=12,RV64=12}] -> [rd:Integer Register bits{RV32=5,RV64=5} restr{multiple_of=2}; rs1:Integer Register bits{RV32=5,RV64=5}; offset:Signed Integer bits{RV32=12,RV64=12}]

### `sd`

- Initial assembly syntax: `Format("xs2, offset(xs1)")`
- Initial syntax operands: `offset, xs1, xs2`
- Changed steps: `3`

#### `reconcile_operand_names`

- operands: [xs1:? bits{RV32=5,RV64=5}; xs2:? bits{RV32=5,RV64=5} restr{multiple_of=2}; imm:? bits{RV32=12,RV64=12}] -> [xs1:? bits{RV32=5,RV64=5}; xs2:? bits{RV32=5,RV64=5} restr{multiple_of=2}; offset:? bits{RV32=12,RV64=12}]

#### `generate_assembly_syntax`

- assembly_syntax: Format("xs2, offset(xs1)") -> Format("sd {xs2}, {offset}({xs1})")

#### `assign_operand_types`

- operands: [xs1:? bits{RV32=5,RV64=5}; xs2:? bits{RV32=5,RV64=5} restr{multiple_of=2}; offset:? bits{RV32=12,RV64=12}] -> [xs1:Integer Register bits{RV32=5,RV64=5}; xs2:Integer Register bits{RV32=5,RV64=5} restr{multiple_of=2}; offset:Signed Integer bits{RV32=12,RV64=12}]

### `vsha2cl.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vsha2cl.vv {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsha2ms.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vsha2ms.vv {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

### `vsha2ch.vv`

- Initial assembly syntax: `Format("vd, vs2, vs1")`
- Initial syntax operands: `vd, vs1, vs2`
- Changed steps: `2`

#### `generate_assembly_syntax`

- assembly_syntax: Format("vd, vs2, vs1") -> Format("vsha2ch.vv {vd}, {vs2}, {vs1}")

#### `assign_operand_types`

- operands: [vs2:? bits{RV32=5,RV64=5}; vs1:? bits{RV32=5,RV64=5}; vd:? bits{RV32=5,RV64=5}] -> [vs2:Vector Register bits{RV32=5,RV64=5}; vs1:Vector Register bits{RV32=5,RV64=5}; vd:Vector Register bits{RV32=5,RV64=5}]

