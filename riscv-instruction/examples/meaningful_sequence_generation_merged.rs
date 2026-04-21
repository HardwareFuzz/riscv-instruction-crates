use riscv_instruction::merged_instructions::RV64Extensions;
use riscv_instruction::sequence_generator::{
    GenerationOrder,
    merged::{SequenceGeneratorConfig, flatten_assembly_lines, generate_instruction_sequences},
};
use riscv_instruction_types::{MemoryAccessConfig, RandomConfig, RegisterOperandConfig};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let random_config = RandomConfig {
        register_operand_config: RegisterOperandConfig {
            integer_register_number_range: (8, 20),
            ..RegisterOperandConfig::default()
        },
        memory_access_config: MemoryAccessConfig {
            memory_base_address_range: (0x8000_0000, 0x8000_0FFF),
            memory_offset_immediate_range: (-64, 64),
            memory_base_register_number_range: (8, 12),
        },
        edge_case_probability: 0.35,
        ..RandomConfig::default()
    };

    let config = SequenceGeneratorConfig::rv64_uniform([RV64Extensions::I, RV64Extensions::M], 12)
        .with_random_config(random_config)
        .with_order(GenerationOrder::RandomShuffle)
        .with_meaningful_only(true)
        .with_strict_extension_quota(true)
        .with_max_attempts_per_instruction(64);

    let sequences = generate_instruction_sequences(&config)?;
    let asm_lines = flatten_assembly_lines(&sequences);

    println!(
        "Generated {} meaningful merged instruction sequences",
        sequences.len()
    );
    println!("Flattened assembly line count: {}", asm_lines.len());

    for (idx, seq) in sequences.iter().take(8).enumerate() {
        println!("[{}] {}", idx, seq);
    }

    Ok(())
}
