//! 跨执行比较中被排除的结果寄存器分类。
//!
//! 有些合法指令的结果天然可以在符合规范的实现之间产生不同的裸值，而
//! 这不是执行错误。这些结果必须从差分比较中排除：
//!
//! - 可重定向的非便携结果（`auipc`、store-conditional 状态、
//!   `vsetvl[i]` 的实际 VL 和 `ssrdp` 读到的环境 SSP）在生成期被路由到
//!   `record_only_integer_register_number_ranges` 中的专用寄存器，因此靠
//!   寄存器号即可排除。
//! - `c.addi4spn` 和 `c.addi16sp` 也依赖重定位后的 `sp`，但它们的结果
//!   不能在这里被笼统丢弃：差分层会在拥有 x2 前值和精确结果 witness 时，
//!   将其规范化为相对于 `sp` 的立即数；缺失或错误 witness 仍然必须报告。
//!
//! 该策略附着在类型化目录指令上，而不是在运行时从渲染后的汇编文本重新
//! 发现，从而与配置的寄存器区间和压缩编码约束保持一致。

use crate::RiscvInstruction;
use riscv_instruction_types::{
    InstructionSequenceHints, RegisterBank, RuntimeOperandAccess, RuntimeOperandUsage,
};

/// 该指令中应当从跨执行相等性比较中排除的目标寄存器名（规范化的物理
/// 名，如 `"x8"`）。
///
/// 与
/// [`riscv_instruction_schema::Instruction::record_only_result_operand_name`]
/// 的“可路由”记录专用寄存器机制互补：可重定向的结果由类型化 sequence
/// hint 统一发现。返回空向量表示该指令没有任何需要按分类排除的目标写；
/// `c.addi4spn` 的结果必须交给比较层做带 witness 的规范化，而不是在这里
/// 全局隐藏。
pub fn record_only_result_destination_register_names(
    instruction: &RiscvInstruction,
) -> Vec<String> {
    if let Some(destination_name) = instruction.sequence_record_only_result_operand_name() {
        let destinations = instruction
            .register_operands()
            .into_iter()
            .filter(|operand| {
                operand.name == destination_name
                    && operand.usage == RuntimeOperandUsage::Destination
                    && operand.register.bank == RegisterBank::Integer
            })
            .map(|operand| format!("x{}", operand.register.physical_number))
            .collect::<Vec<_>>();
        debug_assert_eq!(
            destinations.len(),
            1,
            "record-only result hint must resolve to one integer destination"
        );
        if !destinations.is_empty() {
            return destinations;
        }
    }

    Vec::new()
}

