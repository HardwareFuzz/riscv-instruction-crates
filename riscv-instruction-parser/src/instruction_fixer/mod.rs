//! Instruction fixer pipeline.
//! 指令修复流水线。
//!
//! The parser intentionally keeps the YAML-to-IR step close to unified-db.
//! This module is the normalization layer that repairs known upstream
//! inconsistencies before the data is exported to JSON and code-generated
//! into the final crates.
//! parser 会刻意让 YAML -> IR 这一步尽量贴近 unified-db 原始数据。
//! 这个模块则承担“规范化层”的职责，在导出 JSON、再代码生成最终 crate 之前，
//! 把目前已知的上游不一致、缺漏和命名错误集中修正掉。
//!
//! High-level flow for each instruction:
//! 每条指令的高层处理流程如下：
//! 1. Read the raw operand placeholders from the assembly syntax.
//!    从汇编语法字符串中提取原始占位符。
//! 2. Reconcile `instruction.operands` names with the syntax placeholders.
//!    先把 `instruction.operands` 的名字和语法占位符对齐。
//! 3. Apply a deterministic sequence of repair rules.
//!    按固定顺序执行一组修复规则。
//! 4. Rebuild the final `AssemblySyntax`.
//!    依据修复后的状态重建最终导出的 `AssemblySyntax`。
//! 5. Fill any still-missing operand kinds.
//!    最后补齐仍然缺失的 operand kind。

use crate::operand_extractor::extract_operands_from_asm_without_name;
use riscv_instruction_schema::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod assembly;
mod audit;
mod naming;
mod report;
mod rules;

pub use audit::{FixerAuditReport, FixerRuleStat, FixerStepAudit, InstructionFixAudit};
pub use report::GeneratedFixerReportPaths;

use assembly::generate_assembly_syntax;
use naming::reconcile_operand_names;
use report::write_timestamped_audit_reports;
use rules::{apply_special_rules, assign_operand_kinds};

pub(crate) use audit::{record_step, sorted_syntax_operands};

/// Capture the before/after state of one rule execution.
/// 捕获单条规则执行前后的状态快照。
///
/// The macro intentionally records only observable changes, so "no-op" rules
/// do not pollute the audit trail.
/// 这个宏只会记录真正可观察到的变化，因此不会让“空跑规则”污染审计结果。
macro_rules! audited_step {
    (
        $audit:expr,
        $instruction:expr,
        $operands_part:expr,
        $syntax_operands:expr,
        $step_name:expr,
        $body:block
    ) => {{
        let before_instruction = $instruction.clone();
        let before_operands_part = $operands_part.clone();
        let before_syntax_operands =
            $crate::instruction_fixer::sorted_syntax_operands(&$syntax_operands);
        $body
        let after_syntax_operands =
            $crate::instruction_fixer::sorted_syntax_operands(&$syntax_operands);
        $crate::instruction_fixer::record_step(
            $audit,
            $step_name,
            &before_instruction,
            $instruction,
            &before_operands_part,
            &$operands_part,
            before_syntax_operands,
            after_syntax_operands,
        );
    }};
}

pub(crate) use audited_step;

/// Apply the fixer pipeline without recording a per-step audit trail.
/// 执行 fixer 流水线，但不保留逐步审计信息。
pub fn fix_instructions(instructions: &mut [Instruction]) {
    for instruction in instructions.iter_mut() {
        fix_instruction_internal(instruction, false);
    }
}

/// Apply the fixer pipeline and collect a structured report of every change.
/// 执行 fixer 流水线，并收集每条指令、每个步骤的结构化变更报告。
pub fn fix_instructions_with_audit(instructions: &mut [Instruction]) -> FixerAuditReport {
    let mut instruction_audits = Vec::with_capacity(instructions.len());
    let mut rule_to_instructions: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for instruction in instructions.iter_mut() {
        if let Some(audit) = fix_instruction_internal(instruction, true) {
            for step in &audit.steps {
                rule_to_instructions
                    .entry(step.step.clone())
                    .or_default()
                    .insert(audit.instruction_name.clone());
            }
            instruction_audits.push(audit);
        }
    }

    let changed_instructions = instruction_audits
        .iter()
        .filter(|audit| audit.changed)
        .count();
    let total_instructions = instruction_audits.len();
    let unchanged_instructions = total_instructions.saturating_sub(changed_instructions);
    let rule_stats = rule_to_instructions
        .into_iter()
        .map(|(step, instruction_names)| FixerRuleStat {
            step,
            changed_instructions: instruction_names.len(),
            instruction_names: instruction_names.into_iter().collect(),
        })
        .collect();

    FixerAuditReport {
        total_instructions,
        changed_instructions,
        unchanged_instructions,
        rule_stats,
        instruction_audits,
    }
}

/// Apply the fixer pipeline and immediately write timestamped audit artifacts.
/// 执行 fixer 流水线，并立即把带时间戳的审计产物写到固定目录下。
pub fn fix_instructions_and_write_audit_reports<P: AsRef<Path>, Q: AsRef<Path>>(
    instructions: &mut [Instruction],
    input_path: P,
    output_root: Q,
) -> Result<(FixerAuditReport, GeneratedFixerReportPaths), Box<dyn std::error::Error>> {
    let report = fix_instructions_with_audit(instructions);
    let report_paths =
        write_timestamped_audit_reports(&report, input_path.as_ref(), output_root.as_ref())?;
    Ok((report, report_paths))
}

/// Run the full repair pipeline for a single instruction.
/// 对单条指令执行完整修复流水线。
fn fix_instruction_internal(
    instruction: &mut Instruction,
    capture_audit: bool,
) -> Option<InstructionFixAudit> {
    // Before this stage every instruction should still come directly from
    // unified-db conversion, so `Format` is the only expected syntax form.
    // 到这里为止，指令应该仍然是“刚从 unified-db 转出来”的状态，
    // 因此这里只接受 `Format`；如果已经是 `RustCode`，说明前置流程混入了
    // 不该发生的二次修复或提前代码生成。
    if matches!(instruction.assembly_syntax, AssemblySyntax::RustCode(_)) {
        panic!(
            "Unexpected RustCode syntax for instruction: {}",
            instruction.name
        );
    }

    let mut assembly_syntax = match &instruction.assembly_syntax {
        AssemblySyntax::Format(s) => s.clone(),
        AssemblySyntax::RustCode(_) => unreachable!(),
    };

    let mut syntax_operands = extract_operands_from_asm_without_name(&assembly_syntax);
    let initial_instruction = instruction.clone();
    let mut audit = capture_audit.then(|| InstructionFixAudit {
        instruction_name: instruction.name.clone(),
        changed: false,
        initial_instruction: initial_instruction.clone(),
        initial_operands_part: assembly_syntax.clone(),
        initial_syntax_operands: sorted_syntax_operands(&syntax_operands),
        steps: Vec::new(),
        final_instruction: initial_instruction,
    });

    // Step 1: align operand names with the placeholders already present in the
    // assembly syntax. Later rules assume these names are in sync.
    // 第一步先做命名对齐。后续大多数规则都默认 operand 名和语法占位符
    // 已经指向同一套语义对象，否则很容易出现“修了 operands 但没修 syntax”
    // 或者反过来的半修状态。
    audited_step!(
        &mut audit,
        instruction,
        assembly_syntax,
        syntax_operands,
        "reconcile_operand_names",
        {
            reconcile_operand_names(instruction, &syntax_operands);
        }
    );

    // Step 2: run ordered special-case rules. The order is intentional and
    // documented in `rules::apply_special_rules`.
    // 第二步执行按顺序排列的特例修复规则。这里不是“规则集合随便跑”，
    // 而是明确依赖前后状态的流水线，顺序写在 `rules::apply_special_rules` 里。
    apply_special_rules(
        &mut assembly_syntax,
        instruction,
        &mut syntax_operands,
        &mut audit,
    );

    // Step 3: after all mutations to operands/syntax placeholders are done,
    // rebuild the final exported assembly syntax.
    // 第三步统一重建导出的汇编语法。之所以放到这里，是因为前面的规则
    // 可能同时改了 operand 列表、占位符集合、甚至某些需要特殊格式化的指令；
    // 过早生成会把旧状态固化进最终产物。
    audited_step!(
        &mut audit,
        instruction,
        assembly_syntax,
        syntax_operands,
        "generate_assembly_syntax",
        {
            instruction.assembly_syntax = generate_assembly_syntax(
                &instruction.name,
                &assembly_syntax,
                &syntax_operands,
                instruction,
            );
        }
    );

    // Step 4: some rules only repair names/ranges. Finish by assigning any
    // still-missing operand kinds for codegen and random generation.
    // 第四步做收口。有些规则只修正名字、范围或 ISA base，不会顺手补类型；
    // 这里统一补齐 operand kind，保证后续代码生成和随机生成都能依赖稳定类型。
    audited_step!(
        &mut audit,
        instruction,
        assembly_syntax,
        syntax_operands,
        "assign_operand_kinds",
        {
            assign_operand_kinds(instruction);
        }
    );

    if let Some(audit) = audit.as_mut() {
        audit.changed = !audit.steps.is_empty();
        audit.final_instruction = instruction.clone();
    }

    audit
}
