//! Constraint and metadata repair rules.
//! 约束与元数据修复规则。
//!
//! These rules do not mainly change syntax spelling. Instead they repair
//! operand restrictions, ISA bases, missing operands, and final operand types.
//! 这些规则主要不是为了改语法文本，而是修复 operand 约束、ISA base、
//! 缺失 operand，以及最终的 operand 类型。

use crate::types::*;
use std::collections::HashMap;

/// `c.mop.n` requires odd-only `n`, which is easier to express as a restriction
/// than by baking the rule into every downstream consumer.
/// `c.mop.n` 的 `n` 必须为奇数，这里直接写成 restriction，
/// 比让每个下游消费者都重复内嵌这条规则更可靠。
pub(super) fn fix_c_mop_n_instruction(instruction: &mut Instruction) {
    if instruction.name == "c.mop.n" {
        instruction
            .operands
            .iter_mut()
            .find(|op| op.name == "n")
            .map(|op| {
                op.restrictions = Some(OperandRestriction {
                    multiple_of: None,
                    min_max: None,
                    odd_only: Some(true),
                    forbidden_values: Vec::with_capacity(0),
                });
            });
    }
}

/// Some upstream entries for `add.uw` arrive without any operand list at all.
/// 某些 `add.uw` 的上游条目会直接缺失整个 operand 列表。
pub(super) fn fix_add_uw_missing_operands(instruction: &mut Instruction) {
    if instruction.name == "add.uw" && instruction.operands.is_empty() {
        instruction.operands.push(Operand {
            name: "xd".to_string(),
            operand_type: Some(OperandType::IntegerRegister),
            bit_lengths: HashMap::from([(ISABase::RV32, 5), (ISABase::RV64, 5)]),
            restrictions: None,
        });

        instruction.operands.push(Operand {
            name: "xs1".to_string(),
            operand_type: Some(OperandType::IntegerRegister),
            bit_lengths: HashMap::from([(ISABase::RV32, 5), (ISABase::RV64, 5)]),
            restrictions: None,
        });

        instruction.operands.push(Operand {
            name: "xs2".to_string(),
            operand_type: Some(OperandType::IntegerRegister),
            bit_lengths: HashMap::from([(ISABase::RV32, 5), (ISABase::RV64, 5)]),
            restrictions: None,
        });
    }
}

/// Fill in missing operand kinds after all name repairs have stabilized.
/// 在所有命名修复稳定后，为缺失类型的 operand 补齐种类。
pub(crate) fn assign_operand_types(instruction: &mut Instruction) {
    for operand in instruction.operands.iter_mut() {
        if operand.operand_type.is_none() {
            operand.operand_type = Some(determine_operand_type(&operand.name));
        }
    }
}

/// Infer a reasonable default operand type from the repaired operand name.
/// 根据修复后的 operand 名称推断一个合理的默认类型。
///
/// This is intentionally a final fallback layer. Earlier rules should already
/// have handled the weird cases explicitly.
/// 这一步刻意只是“最后兜底层”。更奇怪的特例应该已经在前面的规则里显式处理掉。
fn determine_operand_type(operand_name: &str) -> OperandType {
    match operand_name {
        "xd" | "xs1" | "xs2" | "rd" | "rs1" | "rs2" | "rs3" => OperandType::IntegerRegister,
        "fd" | "fs1" | "fs2" | "fs3" | "qd" | "qs1" | "qs2" | "qs3" | "hd" | "dd" => {
            OperandType::FloatingPointRegister
        }
        "vd" | "vs1" | "vs2" | "vs3" => OperandType::VectorRegister,
        "csr" => OperandType::CSRAddress,
        "rm" | "frm" => OperandType::RoundMode,
        "uimm" | "shamt" | "n" | "rnum" | "fm" | "vtypei" | "vm" | "aq" | "rl" | "bs" => {
            OperandType::UnsignedInteger
        }
        "imm" | "imm12" | "offset" => OperandType::SignedInteger,
        "pred" | "succ" => OperandType::FenceMode,
        "r1s" | "r2s" => OperandType::SavedIntegerRegister,
        "ne_r1s_r2s" => OperandType::NotEqualCompressedSavedIntegerRegisterPair,
        _ => {
            if operand_name.starts_with('x') {
                OperandType::IntegerRegister
            } else if operand_name.starts_with('f')
                || operand_name.starts_with('q')
                || operand_name.starts_with('h')
            {
                OperandType::FloatingPointRegister
            } else if operand_name.starts_with('v') {
                OperandType::VectorRegister
            } else if operand_name.contains("imm") || operand_name.contains("offset") {
                OperandType::SignedInteger
            } else {
                OperandType::UnsignedInteger
            }
        }
    }
}

/// Repair known ISA-base mistakes that would otherwise leak into bit widths and
/// downstream codegen.
/// 修复已知的 ISA base 错误，避免把错误继续传播到位宽和下游代码生成。
pub(super) fn fix_isabase_error_instructions(instruction: &mut Instruction) {
    if instruction.extension.as_str() == "Zcf" {
        instruction.isa_bases = vec![ISABase::RV32];
        instruction.operands.iter_mut().for_each(|op| {
            op.bit_lengths.remove(&ISABase::RV64);
        });
        return;
    }

    if instruction.name == "ssamoswap.d" {
        instruction.isa_bases = vec![ISABase::RV64];
        instruction.operands.iter_mut().for_each(|op| {
            op.bit_lengths.remove(&ISABase::RV32);
        });
    }

    if instruction.name == "ssamoswap.w" {
        instruction.isa_bases = vec![ISABase::RV32];
        instruction.operands.iter_mut().for_each(|op| {
            op.bit_lengths.remove(&ISABase::RV64);
        });
    }
}

/// Prefetch instructions require 32-byte alignment on their immediate offset.
/// Prefetch 指令的 offset 需要满足 32 字节对齐。
pub(super) fn fix_prefetch_offset_alignment(instruction: &mut Instruction) {
    if !matches!(
        instruction.name.as_str(),
        "prefetch.i" | "prefetch.r" | "prefetch.w"
    ) {
        return;
    }

    if let Some(imm_operand) = instruction.operands.iter_mut().find(|op| op.name == "imm") {
        let restriction = imm_operand
            .restrictions
            .get_or_insert_with(OperandRestriction::default);
        restriction.multiple_of = Some(32);
    }
}

/// `amocas.*` pair registers must be even-aligned and stay within the legal
/// architectural range.
/// `amocas.*` 的寄存器对必须从偶数寄存器开始，并落在合法架构范围内。
pub(super) fn fix_amocas_pair_register_constraints(instruction: &mut Instruction) {
    if !(instruction.name.starts_with("amocas.d") || instruction.name.starts_with("amocas.q")) {
        return;
    }

    for operand_name in ["xd", "xs2"] {
        if let Some(operand) = instruction
            .operands
            .iter_mut()
            .find(|operand| operand.name == operand_name)
        {
            let restriction = operand
                .restrictions
                .get_or_insert_with(OperandRestriction::default);
            restriction.multiple_of = Some(2);
            restriction.min_max = Some((0, 30));
            restriction.forbidden_values.clear();
        }
    }
}

/// Zclsd pair-register forms reuse the same even-register constraint.
/// Zclsd 的寄存器对形式也需要复用同样的偶数寄存器约束。
pub(super) fn fix_zclsd_pair_register_constraints(instruction: &mut Instruction) {
    let operand_name = match instruction.name.as_str() {
        "c.ldsp" => "xd",
        "c.sdsp" => "xs2",
        _ => return,
    };

    if let Some(operand) = instruction
        .operands
        .iter_mut()
        .find(|operand| operand.name == operand_name)
    {
        let restriction = operand
            .restrictions
            .get_or_insert_with(OperandRestriction::default);
        restriction.multiple_of = Some(2);
    }
}

/// `aes64ks1i` accepts only round numbers 0..=10.
/// `aes64ks1i` 的 `rnum` 只允许 0..=10。
pub(super) fn fix_aes64ks1i_rnum_range(instruction: &mut Instruction) {
    if instruction.name != "aes64ks1i" {
        return;
    }

    instruction
        .operands
        .iter_mut()
        .find(|op| op.name == "rnum")
        .map(|op| {
            op.restrictions = Some(OperandRestriction {
                multiple_of: None,
                min_max: Some((0, 10)),
                forbidden_values: vec![],
                odd_only: None,
            });
        });
}
