use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::{RandomConfig, RandomInstructionSequence};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();
    let config = RandomConfig::new();

    // 生成一个随机的 RV32 指令序列 (来自其任何扩展)
    let random_rv32_inst_sequence = RV32Instruction::random_sequence_with_rng(&mut rng, &config)?;
    println!(
        "Random RV32 Instruction Sequence: {}",
        random_rv32_inst_sequence
    );

    // 生成一个随机的 RV64 指令序列 (来自其任何扩展)
    let random_rv64_inst_sequence = RV64Instruction::random_sequence_with_rng(&mut rng, &config)?;
    println!(
        "Random RV64 Instruction Sequence: {}",
        random_rv64_inst_sequence
    );

    // 从特定的 RV64 扩展中生成随机指令序列 (例如：RV64M)
    let random_rv64m_inst_sequence =
        RV64MInstructions::random_sequence_with_rng(&mut rng, &config)?;
    println!(
        "Random RV64M Instruction Sequence: {}",
        random_rv64m_inst_sequence
    );

    Ok(())
}
