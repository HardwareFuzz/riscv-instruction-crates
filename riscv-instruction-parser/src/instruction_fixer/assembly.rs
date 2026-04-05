//! Final assembly syntax reconstruction.
//! 最终汇编语法重建逻辑。
//!
//! All fixer rules mutate an intermediate "operands part + placeholder set"
//! representation first. Only after that state is stable do we rebuild the
//! exported `AssemblySyntax`.
//! 所有 fixer 规则都会先操作“operands_part + placeholder set”这层中间表示；
//! 只有等这层状态稳定之后，才在这里统一重建导出的 `AssemblySyntax`。

use riscv_instruction_schema::*;
use std::collections::HashSet;

/// Rebuild the final exported `AssemblySyntax` after all repair rules have
/// normalized operands, placeholders, and special-case instruction behavior.
/// 在所有修复规则完成后，重建最终导出的 `AssemblySyntax`。
///
/// Most instructions can go back to a plain `Format` string. A smaller set
/// needs `RustCode` because the rendered mnemonic or operands depend on runtime
/// operand values, such as aq/rl suffixes, vector mask suppression, or merged
/// compressed operands.
/// 大多数指令最终都可以退回简单的 `Format` 字符串。只有少数特例仍需
/// `RustCode`，因为它们的最终汇编文本依赖运行时 operand 值，例如 aq/rl
/// 后缀、vector mask 的省略输出，或者压缩指令里的合并 operand。
pub(crate) fn generate_assembly_syntax(
    name: &str,
    assembly_syntax: &str,
    syntax_operands: &HashSet<String>,
    instruction: &Instruction,
) -> AssemblySyntax {
    let operands_segment = wrap_operands_with_braces(assembly_syntax, syntax_operands);

    // `c.lui` prints an immediate that is transformed at render time, so a
    // static format string is not expressive enough.
    // `c.lui` 的立即数在渲染时需要额外变换，静态格式串不足以表达。
    if name == "c.lui" {
        AssemblySyntax::RustCode(
            "format!(\"c.lui {}, 0x{:x}\", xd, imm.get() as u32 & 0xfffff)".to_string(),
        )
    } else if name == "fcvtmod.w.d" {
        AssemblySyntax::Format(format!("fcvtmod.w.d {}, rtz", operands_segment))
    // The `cm.*` pop/push family consumes a merged synthetic operand and must
    // materialize the human-readable register list and stack adjustment.
    // `cm.*` 的 pop/push 家族使用了合成后的组合 operand，需要在最终输出时
    // 动态还原成人类可读的寄存器列表和栈调整量。
    } else if matches!(name, "cm.pop" | "cm.push" | "cm.popretz" | "cm.popret") {
        AssemblySyntax::RustCode(generate_cm_instruction_assembly_code(name))
    // Some compressed load/store encodings model the offset as a boolean-like
    // choice in IR, so the printed displacement must be reconstructed.
    // 某些压缩访存指令在 IR 中把 offset 建模成类似布尔选择，因此最终打印时
    // 需要重建真实位移文本。
    } else if matches!(name, "c.sh" | "c.lh" | "c.lhu") {
        AssemblySyntax::RustCode(generate_compressed_offset_assembly_code(
            name,
            &operands_segment,
        ))
    } else if matches!(name, "vs1r.v" | "vs2r.v" | "vs4r.v" | "vs8r.v") {
        AssemblySyntax::Format(format!("{} {{vs3}}, 0({{xs1}})", name))
    } else if is_aqrl_instruction(instruction) {
        AssemblySyntax::RustCode(generate_aqrl_assembly_code(
            name,
            &operands_segment,
            instruction,
        ))
    } else if is_mop_instruction(instruction) {
        AssemblySyntax::RustCode(generate_mop_assembly_code(name, &operands_segment))
    } else if is_vector_instruction_with_vm(instruction) {
        AssemblySyntax::RustCode(generate_vector_vm_assembly_code(name, &operands_segment))
    } else if matches!(
        name,
        "sspush.x1" | "sspush.x5" | "sspopchk.x1" | "sspopchk.x5"
    ) {
        AssemblySyntax::Format(name.replace('.', " "))
    } else {
        let final_assembly = if operands_segment.trim().is_empty() {
            name.to_string()
        } else {
            format!("{} {}", name, operands_segment)
        };
        AssemblySyntax::Format(final_assembly)
    }
}

/// Wrap placeholder names with braces so they can be reused as format slots.
/// 给占位符补上花括号，便于后续直接作为格式化槽位使用。
fn wrap_operands_with_braces(asm_without_name: &str, syntax_operands: &HashSet<String>) -> String {
    if asm_without_name.trim().is_empty() || syntax_operands.is_empty() {
        return asm_without_name.to_string();
    }

    let mut result = asm_without_name.to_string();

    for operand_name in syntax_operands {
        result = result.replace(operand_name, &format!("{{{}}}", operand_name));
    }

    result
}

fn is_aqrl_instruction(instruction: &Instruction) -> bool {
    instruction
        .operands
        .iter()
        .any(|operand| operand.name == "aq" || operand.name == "rl")
}

fn needs_address_wrapping(name: &str) -> bool {
    matches!(
        name,
        "ssamoswap.d" | "ssamoswap.w" | "sc.d" | "sc.w" | "lr.d" | "lr.w"
    )
}

/// Build runtime formatting code for instructions whose aq/rl suffix depends on
/// boolean operands rather than a fixed mnemonic spelling.
/// 为 aq/rl 后缀由布尔 operand 决定的指令生成运行时格式化代码。
fn generate_aqrl_assembly_code(
    name: &str,
    operands_segment: &str,
    instruction: &Instruction,
) -> String {
    let has_aq = instruction
        .operands
        .iter()
        .any(|operand| operand.name == "aq");
    let has_rl = instruction
        .operands
        .iter()
        .any(|operand| operand.name == "rl");

    if needs_address_wrapping(name) {
        let operands_without_braces = operands_segment.replace('{', "").replace('}', "");

        let operands: Vec<&str> = operands_without_braces
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();

        let (prefix_operands, last_operand) = if !operands.is_empty() {
            let last_idx = operands.len() - 1;
            let prefix = if last_idx > 0 {
                let prefix_with_braces: Vec<String> = operands[..last_idx]
                    .iter()
                    .map(|op| format!("{{{}}}", op))
                    .collect();
                format!(" {}, ", prefix_with_braces.join(", "))
            } else {
                " ".to_string()
            };
            (prefix, operands[last_idx])
        } else {
            (" ".to_string(), "")
        };

        let escaped_prefix = prefix_operands.replace('\\', "\\\\").replace('"', "\\\"");
        let last_operand = last_operand.replace('(', "").replace(')', "");

        match (has_aq, has_rl) {
            (true, true) => format!(
                r#"{{
    let suffix = if *aq && *rl {{
        ".aqrl"
    }} else if *aq {{
        ".aq"
    }} else if *rl {{
        ".rl"
    }} else {{
        ""
    }};
    format!("{name}{{suffix}}{escaped_prefix}0({{{last_operand}}})")
}}"#
            ),
            (true, false) => format!(
                r#"{{
    let suffix = if *aq {{
        ".aq"
    }} else {{
        ""
    }};
    format!("{name}{{suffix}}{escaped_prefix}0({{{last_operand}}})")
}}"#
            ),
            (false, true) => format!(
                r#"{{
    let suffix = if *rl {{
        ".rl"
    }} else {{
        ""
    }};
    format!("{name}{{suffix}}{escaped_prefix}0({{{last_operand}}})")
}}"#
            ),
            (false, false) => format!(r#"format!("{name}{escaped_prefix}0({{{last_operand}}})"#),
        }
    } else {
        let operands_part = if operands_segment.trim().is_empty() {
            String::new()
        } else {
            format!(" {}", operands_segment)
        };

        let escaped_operands = operands_part.replace('\\', "\\\\").replace('"', "\\\"");

        match (has_aq, has_rl) {
            (true, true) => format!(
                r#"{{
    let suffix = if *aq && *rl {{
        ".aqrl"
    }} else if *aq {{
        ".aq"
    }} else if *rl {{
        ".rl"
    }} else {{
        ""
    }};
    format!("{}{{suffix}}{}", )
}}"#,
                name, escaped_operands
            ),
            (true, false) => format!(
                r#"{{
    let suffix = if *aq {{
        ".aq"
    }} else {{
        ""
    }};
    format!("{}{{suffix}}{}", )
}}"#,
                name, escaped_operands
            ),
            (false, true) => format!(
                r#"{{
    let suffix = if *rl {{
        ".rl"
    }} else {{
        ""
    }};
    format!("{}{{suffix}}{}", )
}}"#,
                name, escaped_operands
            ),
            (false, false) => format!(r#"format!("{}{}", )"#, name, escaped_operands),
        }
    }
}

fn is_mop_instruction(instruction: &Instruction) -> bool {
    (instruction.name.starts_with("mop.") || instruction.name.starts_with("c.mop"))
        && instruction
            .operands
            .iter()
            .any(|operand| operand.name == "n")
}

/// `mop.*` and `c.mop.*` encode the printed mnemonic suffix from operand `n`.
/// `mop.*` 与 `c.mop.*` 的最终助记符后缀来自 operand `n` 的值。
fn generate_mop_assembly_code(name: &str, operands_segment: &str) -> String {
    let operands_part = if operands_segment.trim().is_empty() {
        String::new()
    } else {
        format!(" {}", operands_segment)
    };

    let escaped_operands = operands_part.replace('\\', "\\\\").replace('"', "\\\"");
    let name_prefix = if name.ends_with(".n") {
        &name[..name.len() - 2]
    } else {
        name
    };

    format!(r#"format!("{}.{{}}{}", n)"#, name_prefix, escaped_operands)
}

fn is_vector_instruction_with_vm(instruction: &Instruction) -> bool {
    instruction.name.starts_with('v')
        && instruction
            .operands
            .iter()
            .any(|operand| operand.name == "vm")
}

/// Vector instructions with `vm` print `, v0.t` only when masking is enabled.
/// 带 `vm` 的向量指令只会在启用 mask 时打印 `, v0.t`。
fn generate_vector_vm_assembly_code(name: &str, operands_segment: &str) -> String {
    let operands_without_vm = operands_segment
        .replace(", {vm}", "")
        .replace("{vm}, ", "")
        .replace("{vm}", "");

    let operands_part = if operands_without_vm.trim().is_empty() {
        String::new()
    } else {
        format!(" {}", operands_without_vm)
    };

    let escaped_operands = operands_part.replace('\\', "\\\\").replace('"', "\\\"");

    format!(
        r#"{{
    let vm_suffix = if *vm {{
        ""
    }} else {{
        ", v0.t"
    }};
    format!("{}{}{{vm_suffix}}")
}}"#,
        name, escaped_operands
    )
}

/// Reconstruct compressed offsets whose textual form is not directly stored in
/// the repaired syntax placeholder string.
/// 重建压缩访存指令的 offset 文本，这部分信息并不会直接完整保留在
/// 修复后的语法占位符字符串里。
fn generate_compressed_offset_assembly_code(name: &str, operands_segment: &str) -> String {
    let operands_without_braces = operands_segment.replace('{', "").replace('}', "");

    let operands: Vec<&str> = operands_without_braces
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    match name {
        "c.sh" => {
            if operands.len() >= 3 {
                let xs2 = operands[0];
                let xs1 = operands[2];
                format!(
                    r#"{{
    let offset = if *uimm {{
        "2"
    }} else {{
        "0"
    }};
    format!("{name} {{{xs2}}}, {{offset}}({{{xs1}}})")
}}"#
                )
            } else {
                format!(r#"format!("{name} {{xs2}}, 0({{xs1}})")"#)
            }
        }
        "c.lh" | "c.lhu" => {
            if operands.len() >= 3 {
                let xd = operands[0];
                let xs1 = operands[2];
                format!(
                    r#"{{
    let offset = if *uimm {{
        "2"
    }} else {{
        "0"
    }};
    format!("{name} {{{xd}}}, {{offset}}({{{xs1}}})")
}}"#
                )
            } else {
                format!(r#"format!("{name} {{xd}}, 0({{xs1}})")"#)
            }
        }
        _ => unreachable!(),
    }
}

/// Materialize the printable `cm.*` syntax from the merged synthetic operand.
/// 根据合并后的组合 operand，还原可打印的 `cm.*` 汇编语法。
fn generate_cm_instruction_assembly_code(name: &str) -> String {
    match name {
        "cm.pop" => r#"{
    let reg_list_str = saved_reg_list_with_stack_adj.get_saved_reg_list_string();
    let stack_adj = saved_reg_list_with_stack_adj.get_stack_adjustment();
    format!("cm.pop {}, {}", reg_list_str, stack_adj)
}"#
        .to_string(),
        "cm.push" => r#"{
    let reg_list_str = saved_reg_list_with_stack_adj.get_saved_reg_list_string();
    let stack_adj = saved_reg_list_with_stack_adj.get_stack_adjustment();
    format!("cm.push {}, -{}", reg_list_str, stack_adj)
}"#
        .to_string(),
        "cm.popretz" => r#"{
    let reg_list_str = saved_reg_list_with_stack_adj.get_saved_reg_list_string();
    let stack_adj = saved_reg_list_with_stack_adj.get_stack_adjustment();
    format!("cm.popretz {}, {}", reg_list_str, stack_adj)
}"#
        .to_string(),
        "cm.popret" => r#"{
    let reg_list_str = saved_reg_list_with_stack_adj.get_saved_reg_list_string();
    let stack_adj = saved_reg_list_with_stack_adj.get_stack_adjustment();
    format!("cm.popret {}, {}", reg_list_str, stack_adj)
}"#
        .to_string(),
        _ => unreachable!(),
    }
}
