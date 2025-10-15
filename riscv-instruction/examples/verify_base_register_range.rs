use riscv_instruction::separated_instructions::*;
use std::collections::HashSet;

fn main() -> Result<(), RandomGenerationError> {
    println!("Verifying BaseAddressRegister range functionality...\n");

    let mut rng = rand::rng();

    // Test: Strict MemConfig with register_number_range(10, 15)
    // We expect base address registers in memory instructions to be x10-x15
    println!("=== Testing with register_number_range(10, 15) ===");
    let mem_config = MemConfig::new()
        .with_register_number_range(10, 15)
        .with_register_ranges(0x10000000, 0x20000000)
        .with_immediate_ranges(0, 0);

    let config = RandomConfig::new().with_mem_config(mem_config);

    let mut base_registers = HashSet::new();
    let mut target_registers = HashSet::new();
    let mut memory_instruction_count = 0;

    // Generate many instructions to collect statistics
    for _ in 0..1000 {
        let seq = RV32Extensions::I.random_sequence_with_rng(&mut rng, &config)?;
        let inst_str = seq.to_string();

        // Check if instruction has memory access pattern (register in parentheses)
        if let Some(captures) = regex::Regex::new(r"([a-z]+)\s+x(\d+),\s*-?\d+\(x(\d+)\)")
            .unwrap()
            .captures(&inst_str)
        {
            memory_instruction_count += 1;

            let target_reg: u8 = captures.get(2).unwrap().as_str().parse().unwrap();
            let base_reg: u8 = captures.get(3).unwrap().as_str().parse().unwrap();

            target_registers.insert(target_reg);
            base_registers.insert(base_reg);

            // Verify base register is in expected range
            if base_reg < 10 || base_reg > 15 {
                println!(
                    "❌ ERROR: Base register x{} is outside range [10, 15]",
                    base_reg
                );
                println!("   Instruction: {}", inst_str);
                return Err(RandomGenerationError::new(
                    "verification",
                    format!("Base register x{} outside configured range", base_reg),
                ));
            }
        }
    }

    println!(
        "Generated {} memory access instructions",
        memory_instruction_count
    );
    println!("\nBase address registers used: {:?}", {
        let mut sorted: Vec<_> = base_registers.iter().collect();
        sorted.sort();
        sorted
    });
    println!("Target registers used (first 10): {:?}", {
        let mut sorted: Vec<_> = target_registers.iter().cloned().collect::<Vec<_>>();
        sorted.sort();
        sorted.iter().take(10).cloned().collect::<Vec<_>>()
    });

    // Verify base registers are all in range [10, 15]
    for &reg in &base_registers {
        if reg < 10 || reg > 15 {
            println!(
                "\n❌ FAILED: Base register x{} is outside range [10, 15]",
                reg
            );
            return Err(RandomGenerationError::new(
                "verification",
                "Base register range constraint violated",
            ));
        }
    }

    // Verify target registers can be outside the range
    let has_target_outside_range = target_registers.iter().any(|&r| r < 10 || r > 15);
    if !has_target_outside_range {
        println!("\n⚠️  WARNING: All target registers happened to be in [10, 15]");
        println!("   This is statistically unlikely but possible.");
    } else {
        println!("\n✅ VERIFIED: Target registers can be outside [10, 15]");
    }

    println!("✅ All base address registers are in the configured range [10, 15]");
    println!("\n=== Test PASSED ===\n");

    Ok(())
}
