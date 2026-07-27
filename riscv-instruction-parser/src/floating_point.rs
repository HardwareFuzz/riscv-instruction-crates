//! Fixed and vector-SEW-dependent formats for scalar floating-point register operands.
//!
//! Unified DB currently exposes register banks and mnemonic text, but not a normalized per-operand
//! H/BF16/S/D/Q format field. This pass runs after instruction repair, when names and operand banks
//! are stable, and refuses to serialize a floating-point register operand that it cannot classify.

use riscv_instruction_schema::{
    FloatingPointOperandFormat, Instruction, OperandKind, RegisterBank,
};
use std::{error::Error, fmt};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloatingPointAnnotationError {
    pub instruction: String,
    pub operand: String,
}

impl fmt::Display for FloatingPointAnnotationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "cannot infer floating-point format for instruction `{}` operand `{}`",
            self.instruction, self.operand
        )
    }
}

impl Error for FloatingPointAnnotationError {}

fn fixed_format_token(token: &str) -> Option<FloatingPointOperandFormat> {
    match token {
        "h" => Some(FloatingPointOperandFormat::Binary16),
        "bf16" => Some(FloatingPointOperandFormat::BFloat16),
        "s" => Some(FloatingPointOperandFormat::Binary32),
        "d" => Some(FloatingPointOperandFormat::Binary64),
        "q" => Some(FloatingPointOperandFormat::Binary128),
        _ => None,
    }
}

fn infer_floating_point_operand_format(
    instruction_name: &str,
    operand_name: &str,
) -> Option<FloatingPointOperandFormat> {
    if instruction_name.starts_with('v') {
        return Some(if instruction_name == "vfwmaccbf16.vf" {
            FloatingPointOperandFormat::BFloat16
        } else {
            FloatingPointOperandFormat::VectorSew
        });
    }

    match instruction_name {
        "flh" | "fsh" => return Some(FloatingPointOperandFormat::Binary16),
        "flw" | "fsw" | "c.flw" | "c.flwsp" | "c.fsw" | "c.fswsp" => {
            return Some(FloatingPointOperandFormat::Binary32);
        }
        "fld" | "fsd" | "c.fld" | "c.fldsp" | "c.fsd" | "c.fsdsp" => {
            return Some(FloatingPointOperandFormat::Binary64);
        }
        "flq" | "fsq" => return Some(FloatingPointOperandFormat::Binary128),
        "fmv.w.x" | "fmv.x.w" => return Some(FloatingPointOperandFormat::Binary32),
        _ => {}
    }

    let parts = instruction_name.split('.').collect::<Vec<_>>();
    if matches!(parts.first(), Some(&"fcvt") | Some(&"fcvtmod")) && parts.len() == 3 {
        return if operand_name.starts_with("fd") {
            fixed_format_token(parts[1])
        } else if operand_name.starts_with("fs") {
            fixed_format_token(parts[2])
        } else {
            None
        };
    }

    if matches!(parts.first(), Some(&"fmv") | Some(&"fmvp")) && parts.len() == 3 {
        return if operand_name.starts_with("fd") {
            fixed_format_token(parts[1])
        } else if operand_name.starts_with("fs") {
            fixed_format_token(parts[2])
        } else {
            None
        };
    }

    if parts.first() == Some(&"fmvh") && parts.len() == 3 && operand_name.starts_with("fs") {
        return fixed_format_token(parts[2]);
    }

    parts.last().and_then(|token| fixed_format_token(token))
}

pub fn annotate_floating_point_operand_formats(
    instructions: &mut [Instruction],
) -> Result<usize, FloatingPointAnnotationError> {
    let mut annotated_count = 0;
    for instruction in instructions {
        instruction.semantics.floating_point_operand_formats.clear();
        let floating_operands = instruction
            .operands
            .iter()
            .filter_map(|operand| match operand.kind {
                OperandKind::Register(register) if register.bank == RegisterBank::FloatingPoint => {
                    Some(operand.name.clone())
                }
                _ => None,
            })
            .collect::<Vec<_>>();

        for operand_name in floating_operands {
            let format = infer_floating_point_operand_format(&instruction.name, &operand_name)
                .ok_or_else(|| FloatingPointAnnotationError {
                    instruction: instruction.name.clone(),
                    operand: operand_name.clone(),
                })?;
            instruction
                .semantics
                .floating_point_operand_formats
                .insert(operand_name, format);
            annotated_count += 1;
        }
    }
    Ok(annotated_count)
}

#[cfg(test)]
mod tests {
    use super::infer_floating_point_operand_format;
    use riscv_instruction_schema::FloatingPointOperandFormat as Format;

    #[test]
    fn fixed_scalar_formats_distinguish_conversion_sources_and_destinations() {
        for (instruction, operand, expected) in [
            ("fadd.h", "fs1", Format::Binary16),
            ("fadd.s", "fd", Format::Binary32),
            ("fadd.d", "fs2", Format::Binary64),
            ("fadd.q", "fs1", Format::Binary128),
            ("fcvt.d.s", "fs1", Format::Binary32),
            ("fcvt.d.s", "fd", Format::Binary64),
            ("fcvt.s.bf16", "fs1", Format::BFloat16),
            ("fcvt.s.bf16", "fd", Format::Binary32),
            ("fcvt.bf16.s", "fs1", Format::Binary32),
            ("fcvt.bf16.s", "fd", Format::BFloat16),
            ("fmvp.q.x", "fd", Format::Binary128),
            ("fmv.x.w", "fs1", Format::Binary32),
            ("c.fsdsp", "fs2", Format::Binary64),
        ] {
            assert_eq!(
                infer_floating_point_operand_format(instruction, operand),
                Some(expected),
                "{instruction} {operand}"
            );
        }
    }

    #[test]
    fn vector_scalar_formats_are_explicitly_sew_dependent_except_bf16() {
        assert_eq!(
            infer_floating_point_operand_format("vfadd.vf", "fs1"),
            Some(Format::VectorSew)
        );
        assert_eq!(
            infer_floating_point_operand_format("vfmv.f.s", "fd"),
            Some(Format::VectorSew)
        );
        assert_eq!(
            infer_floating_point_operand_format("vfwmaccbf16.vf", "fs1"),
            Some(Format::BFloat16)
        );
    }
}
