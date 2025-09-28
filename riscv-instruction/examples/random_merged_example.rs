use riscv_instruction::merged_instructions::*;
use riscv_instruction_types::{RandomConfig, RandomInstructionSequence};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();
    let config = RandomConfig::new();

    // 生成一个随机指令序列 (可能是共享的或特定于架构的)
    let random_merged_inst_sequence =
        RiscvInstruction::random_sequence_with_rng(&mut rng, &config)?;
    println!(
        "Random Merged Instruction Sequence: {}",
        random_merged_inst_sequence
    );

    // 生成一个随机的共享指令序列
    let random_shared_inst_sequence =
        SharedInstruction::random_sequence_with_rng(&mut rng, &config)?;
    println!(
        "Random Shared Instruction Sequence: {}",
        random_shared_inst_sequence
    );

    // 生成一个随机的 RV32 特有指令序列
    let random_rv32_specific_inst_sequence =
        RV32SpecificInstruction::random_sequence_with_rng(&mut rng, &config)?;
    println!(
        "Random RV32 Specific Instruction Sequence: {}",
        random_rv32_specific_inst_sequence
    );

    Ok(())
}
