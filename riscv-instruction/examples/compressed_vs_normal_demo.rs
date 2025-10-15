use riscv_instruction::separated_instructions::*;

fn main() -> Result<(), RandomGenerationError> {
    println!("=== 演示：压缩指令 vs 普通指令的寄存器范围 ===\n");

    let mut rng = rand::rng();

    // 配置：基址寄存器范围设为 x20-x25
    println!("配置 MemConfig.register_number_range = (20, 25)");
    let mem_config = MemConfig::new()
        .with_register_number_range(20, 25)
        .with_register_ranges(0x10000000, 0x20000000)
        .with_immediate_ranges(-100, 100);
    
    let config = RandomConfig::new().with_mem_config(mem_config);

    // 测试 1: 普通 I 扩展指令 (lw, sw 等)
    println!("\n--- 测试 1: 普通指令 (I 扩展) ---");
    println!("预期：基址寄存器应该在 x20-x25 范围内\n");
    
    for i in 0..5 {
        let seq = RV32Extensions::I.random_sequence_with_rng(&mut rng, &config)?;
        let inst_str = seq.to_string();
        
        // 查找内存访问指令
        if let Some(captures) = regex::Regex::new(r"(lw|sw|lb|sb|lh|sh|lbu|lhu)\s+x\d+,\s*-?\d+\(x(\d+)\)")
            .unwrap()
            .captures(&inst_str)
        {
            let base_reg: u8 = captures.get(2).unwrap().as_str().parse().unwrap();
            println!("  指令 {}: {}", i + 1, inst_str.lines().last().unwrap());
            println!("    → 基址寄存器: x{}", base_reg);
            
            if base_reg >= 20 && base_reg <= 25 {
                println!("    ✅ 在配置的范围内 (x20-x25)");
            } else {
                println!("    ❌ 不在配置的范围内！");
            }
        }
    }

    // 测试 2: 压缩指令 (C 扩展)
    println!("\n--- 测试 2: 压缩指令 (C 扩展) ---");
    println!("预期：基址寄存器应该固定在 x8-x15 范围内（硬件限制）\n");
    
    for i in 0..10 {
        let seq = RV32Extensions::C.random_sequence_with_rng(&mut rng, &config)?;
        let inst_str = seq.to_string();
        
        // 查找压缩内存访问指令
        if let Some(captures) = regex::Regex::new(r"c\.(lw|sw|ld|sd|fld|fsd|flw|fsw)\s+[xf]\d+,\s*\d+\(x(\d+)\)")
            .unwrap()
            .captures(&inst_str)
        {
            let base_reg: u8 = captures.get(2).unwrap().as_str().parse().unwrap();
            println!("  指令 {}: {}", i + 1, inst_str.lines().last().unwrap());
            println!("    → 基址寄存器: x{}", base_reg);
            
            if base_reg >= 8 && base_reg <= 15 {
                println!("    ✅ 在压缩指令的固定范围内 (x8-x15)");
            } else {
                println!("    ❌ 超出压缩指令允许的范围！");
            }
        }
    }

    println!("\n=== 总结 ===");
    println!("✅ 普通指令: 基址寄存器受 MemConfig.register_number_range 控制");
    println!("✅ 压缩指令: 基址寄存器固定在 x8-x15（硬件编码限制）");
    println!("✅ 两种指令可以共存，各自遵守自己的约束\n");
    
    Ok(())
}
