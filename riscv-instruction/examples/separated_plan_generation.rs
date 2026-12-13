use riscv_instruction::{
    GenerationOrder, GenerationPlan, RV64Extensions, generate_instructions, generate_sequences,
};
use riscv_instruction_types::{AsmEncode, MemoryAccessConfig, RandomConfig, RegisterOperandConfig};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let random_config = RandomConfig {
        register_operand_config: RegisterOperandConfig {
            integer_register_number_ranges: (8, 20).into(),
            ..RegisterOperandConfig::default()
        },
        memory_access_config: MemoryAccessConfig {
            memory_base_address_range: (0x8000_0000, 0x8000_0FFF),
            memory_offset_immediate_range: (-64, 64),
            memory_base_register_number_ranges: (8, 12).into(),
            address_patterns: vec![
                riscv_instruction_types::MemoryAddressPattern::AlignedInterior,
                riscv_instruction_types::MemoryAddressPattern::AlignedLowest,
                riscv_instruction_types::MemoryAddressPattern::AlignedHighest,
                riscv_instruction_types::MemoryAddressPattern::CacheLineEdge,
                riscv_instruction_types::MemoryAddressPattern::PageEdge,
            ],
            cache_block_size_bytes: None,
        },
        edge_case_probability: 0.35,
        ..RandomConfig::default()
    };

    let plan = GenerationPlan::new([(RV64Extensions::I, 6), (RV64Extensions::M, 4)])
        // M formally contains/requires Zmmul. Capability-only dependencies are
        // declared explicitly and do not receive a generation count.
        .with_enabled_extensions([RV64Extensions::Zmmul])
        .with_order(GenerationOrder::Sequential);

    let sequences = generate_sequences(&plan, &random_config)?;
    let instructions = generate_instructions(&plan, &random_config)?;

    println!("Generated {} separated sequences", sequences.len());
    println!(
        "Collected {} separated main instructions",
        instructions.len()
    );

    for (idx, seq) in sequences.iter().take(8).enumerate() {
        println!("[{}] {}", idx, seq.encode_asm());
    }

    Ok(())
}
