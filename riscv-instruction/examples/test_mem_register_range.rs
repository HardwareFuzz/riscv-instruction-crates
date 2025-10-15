use riscv_instruction::separated_instructions::*;

fn main() -> Result<(), RandomGenerationError> {
    println!("Testing MemConfig.register_number_range functionality...\n");

    let mut rng = rand::rng();

    // 测试1: 使用默认配置生成内存指令
    println!("=== Test 1: Default MemConfig (x5-x7) ===");
    let default_config = RandomConfig::new();
    for i in 0..5 {
        let seq = RV32Extensions::I.random_sequence_with_rng(&mut rng, &default_config)?;
        println!("  Sequence {}:\n{}", i + 1, seq);
    }

    // 测试2: 限制内存指令使用的寄存器范围为 x10-x20
    println!("\n=== Test 2: Custom MemConfig with register_number_range(10, 20) ===");
    let mem_config = MemConfig::new()
        .with_register_number_range(10, 20)
        .with_register_ranges(0x10000000, 0x20000000)
        .with_immediate_ranges(-100, 100);
    
    let custom_config = RandomConfig::new().with_mem_config(mem_config);
    
    for i in 0..5 {
        let seq = RV32Extensions::I.random_sequence_with_rng(&mut rng, &custom_config)?;
        println!("  Sequence {}:\n{}", i + 1, seq);
    }

    // 测试3: 更严格的寄存器范围 x5-x7
    println!("\n=== Test 3: Strict MemConfig with register_number_range(5, 7) ===");
    let strict_mem_config = MemConfig::new()
        .with_register_number_range(5, 7)
        .with_register_ranges(0x80000000, 0x90000000)
        .with_immediate_ranges(-50, 50);
    
    let strict_config = RandomConfig::new().with_mem_config(strict_mem_config);
    
    for i in 0..5 {
        let seq = RV32Extensions::I.random_sequence_with_rng(&mut rng, &strict_config)?;
        println!("  Sequence {}:\n{}", i + 1, seq);
    }

    println!("\n✅ All tests completed successfully!");
    
    Ok(())
}
