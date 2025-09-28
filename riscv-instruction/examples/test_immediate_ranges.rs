use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::{MemConfig, RandomConfig, RandomInstructionSequence};

fn main() {
    println!("Testing MemConfig with_immediate_ranges functionality...");

    let mut rng = rand::rng();

    // 测试 1: 将立即数范围卡死在单一值 (例如 0)
    println!("\n=== 测试 1: 立即数范围限制为单一值 0 ===");
    let fixed_value_config = RandomConfig::new().with_mem_config(
        MemConfig::new().with_immediate_ranges(0, 0), // 最小值和最大值都是 0
    );

    println!("Config: immediate_ranges = (0, 0)");
    println!("Expected: 所有内存感知的立即数都应该是 0");

    // 测试多次生成，验证所有立即数都是 0
    for i in 0..20 {
        // 生成一个带有内存感知立即数的指令序列
        match RV64Instruction::random_sequence_with_rng(&mut rng, &fixed_value_config) {
            Ok(sequence) => println!("  Sample {}: {}", i + 1, sequence),
            Err(err) => println!("  Sample {}: 生成失败: {}", i + 1, err),
        }
    }
}
