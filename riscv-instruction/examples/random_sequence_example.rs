use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::{
    MemConfig, RandomConfig, RandomGenerationError, RandomInstructionSequence,
};

fn main() -> Result<(), RandomGenerationError> {
    let mut rng = rand::rng();

    // 创建自定义的 RandomConfig，设置内存地址范围
    let config = RandomConfig::new().with_mem_config(
        MemConfig::new()
            .with_register_ranges(0x10000000, 0x20000000) // 内存地址范围：256MB-512MB
            .with_immediate_ranges(-500, 500), // 立即数范围：-500 到 500
    );

    // 使用新的 RandomInstructionSequence trait 生成指令序列
    println!("=== 使用 RandomInstructionSequence trait 生成指令序列 ===");

    // 生成一个随机的 RV32 指令序列 (包含可能的前置伪指令)
    let random_rv32_sequence = RV32Instruction::random_sequence_with_rng(&mut rng, &config)?;
    println!("Random RV32 Instruction Sequence:");
    println!("{}", random_rv32_sequence);
    println!();

    // 生成一个随机的 RV64 指令序列
    let random_rv64_sequence = RV64Instruction::random_sequence_with_rng(&mut rng, &config)?;
    println!("Random RV64 Instruction Sequence:");
    println!("{}", random_rv64_sequence);
    println!();

    // 从特定的 RV64 扩展中生成随机指令序列 (例如：RV64M)
    let random_rv64m_sequence = RV64MInstructions::random_sequence_with_rng(&mut rng, &config)?;
    println!("Random RV64M Instruction Sequence:");
    println!("{}", random_rv64m_sequence);
    println!();

    // 比较：显示传统的单指令生成方式（注意：这种方式可能产生无效的内存地址）
    println!("=== 传统的单指令生成方式对比（仅用于演示差异，实际使用不推荐）===");
    match RV32Instruction::random_with_rng(&mut rng, &config) {
        Ok(random_rv32_inst) => {
            println!("Traditional Random RV32 Instruction: {}", random_rv32_inst);
            println!(
                "注意：上述单指令可能包含无效的内存访问，实际应用中请使用 random_sequence_with_rng"
            );
        }
        Err(err) => {
            println!(
                "Traditional Random RV32 Instruction generation failed: {}",
                err
            );
        }
    }

    println!("\n=== 多次生成展示伪指令效果 ===");
    for i in 1..=5 {
        match RV32Instruction::random_sequence_with_rng(&mut rng, &config) {
            Ok(sequence) => println!("Sequence {}: {}", i, sequence),
            Err(err) => println!("Sequence {}: failed to generate sequence: {}", i, err),
        }
    }

    Ok(())
}
