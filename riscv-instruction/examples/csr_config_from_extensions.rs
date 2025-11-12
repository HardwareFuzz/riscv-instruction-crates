use enum_iterator::all;
use riscv_instruction::separated_instructions::*;
use riscv_instruction::{
    build_rv64_march, csr_config_from_rv32_extensions, csr_config_from_rv64_extensions,
};
use riscv_instruction_types::RandomConfig;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let enabled_rv64_exts: Vec<RV64Extensions> = vec![
        RV64Extensions::I,
        RV64Extensions::M,
        RV64Extensions::S,
        RV64Extensions::Zicsr,
        RV64Extensions::Zfh,
        RV64Extensions::V,
    ];

    let march = build_rv64_march(&enabled_rv64_exts);
    println!("march string: {}", march);

    let csr_config_rv64 = csr_config_from_rv64_extensions(&enabled_rv64_exts);
    println!("Derived RV64 CSR config: {:?}", csr_config_rv64);

    let rand_cfg_rv64 = RandomConfig::new().with_csr_config(csr_config_rv64);
    let mut rng = rand::rng();
    println!("\nSampling a few RV64 CSR sequences with derived config:");
    for _ in 0..3 {
        let seq = RV64Extensions::Zicsr.random_sequence_with_rng(&mut rng, &rand_cfg_rv64)?;
        println!("  {}", seq);
    }

    let enabled_rv32_exts: Vec<RV32Extensions> = vec![
        RV32Extensions::I,
        RV32Extensions::M,
        RV32Extensions::S,
        RV32Extensions::Smrnmi,
        RV32Extensions::Zicsr,
    ];
    let csr_config_rv32 = csr_config_from_rv32_extensions(&enabled_rv32_exts);
    println!("\nDerived RV32 CSR config: {:?}", csr_config_rv32);

    let rand_cfg_rv32 = RandomConfig::new().with_csr_config(csr_config_rv32);
    println!("Sampling RV32 CSR sequences with derived config:");
    for _ in 0..3 {
        let seq = RV32Extensions::Zicsr.random_sequence_with_rng(&mut rng, &rand_cfg_rv32)?;
        println!("  {}", seq);
    }

    println!("\nAll RV64 extensions -> debug flag status");
    let csr_flags = csr_config_from_rv64_extensions(&all::<RV64Extensions>().collect::<Vec<_>>());
    println!("Full RV64 config: {:?}", csr_flags);

    Ok(())
}
