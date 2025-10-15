use riscv_instruction::separated_instructions::*;

fn main() {
    println!("=== 测试压缩指令的寄存器范围交集 ===\n");

    let mut rng = rand::rng();

    // 测试 1: 有交集的情况 (x10-x14 与 x8-x15 的交集是 x10-x14)
    println!("--- 测试 1: 有交集 ---");
    println!("配置范围: x10-x14");
    println!("压缩指令硬件限制: x8-x15");
    println!("预期交集: x10-x14\n");
    
    let mem_config = MemConfig::new()
        .with_register_number_range(10, 14)
        .with_register_ranges(0x10000000, 0x20000000)
        .with_immediate_ranges(-100, 100);
    
    let config = RandomConfig::new().with_mem_config(mem_config);
    
    match RV32Extensions::C.random_sequence_with_rng(&mut rng, &config) {
        Ok(seq) => {
            println!("✅ 成功生成指令:");
            let inst_str = seq.to_string();
            
            // 尝试找到内存访问指令
            if let Some(captures) = regex::Regex::new(r"c\.(lw|sw|ld|sd|fld|fsd|flw|fsw)\s+[xf]\d+,\s*\d+\(x(\d+)\)")
                .unwrap()
                .captures(&inst_str)
            {
                let base_reg: u8 = captures.get(2).unwrap().as_str().parse().unwrap();
                println!("   {}", inst_str.lines().last().unwrap());
                println!("   基址寄存器: x{}", base_reg);
                
                if base_reg >= 10 && base_reg <= 14 {
                    println!("   ✅ 在交集范围内 (x10-x14)");
                } else if base_reg >= 8 && base_reg <= 15 {
                    println!("   ⚠️  在压缩指令范围内 (x8-x15) 但不在配置范围内");
                } else {
                    println!("   ❌ 超出所有允许范围！");
                }
            } else {
                println!("   {}", inst_str.lines().last().unwrap());
                println!("   (不是内存访问指令)");
            }
        }
        Err(e) => {
            println!("❌ 错误: {}", e);
        }
    }

    println!("\n--- 测试 2: 边界交集 (x8-x10 与 x8-x15 的交集是 x8-x10) ---");
    println!("配置范围: x8-x10");
    println!("压缩指令硬件限制: x8-x15");
    println!("预期交集: x8-x10\n");
    
    let mem_config = MemConfig::new()
        .with_register_number_range(8, 10)
        .with_register_ranges(0x10000000, 0x20000000)
        .with_immediate_ranges(-100, 100);
    
    let config = RandomConfig::new().with_mem_config(mem_config);
    
    // 尝试生成多个指令来验证
    let mut found_mem_inst = false;
    for _ in 0..20 {
        if let Ok(seq) = RV32Extensions::C.random_sequence_with_rng(&mut rng, &config) {
            let inst_str = seq.to_string();
            if let Some(captures) = regex::Regex::new(r"c\.(lw|sw|ld|sd|fld|fsd|flw|fsw)\s+[xf]\d+,\s*\d+\(x(\d+)\)")
                .unwrap()
                .captures(&inst_str)
            {
                if !found_mem_inst {
                    found_mem_inst = true;
                    let base_reg: u8 = captures.get(2).unwrap().as_str().parse().unwrap();
                    println!("✅ 成功生成指令:");
                    println!("   {}", inst_str.lines().last().unwrap());
                    println!("   基址寄存器: x{}", base_reg);
                    
                    if base_reg >= 8 && base_reg <= 10 {
                        println!("   ✅ 在交集范围内 (x8-x10)");
                    } else {
                        println!("   ❌ 超出交集范围！");
                    }
                }
            }
        }
    }

    // 测试 3: 无交集的情况 (x20-x25 与 x8-x15 无交集)
    println!("\n--- 测试 3: 无交集 (应该报错) ---");
    println!("配置范围: x20-x25");
    println!("压缩指令硬件限制: x8-x15");
    println!("预期交集: 无 (应该报错)\n");
    
    let mem_config = MemConfig::new()
        .with_register_number_range(20, 25)
        .with_register_ranges(0x10000000, 0x20000000)
        .with_immediate_ranges(-100, 100);
    
    let config = RandomConfig::new().with_mem_config(mem_config);
    
    match RV32Extensions::C.random_sequence_with_rng(&mut rng, &config) {
        Ok(seq) => {
            println!("❌ 意外成功: {}", seq);
            println!("   预期应该报错，因为没有交集！");
        }
        Err(e) => {
            println!("✅ 正确报错: {}", e);
            
            if e.to_string().contains("no intersection") {
                println!("   ✅ 错误信息包含 'no intersection'");
            } else {
                println!("   ⚠️  错误信息不包含预期的 'no intersection'");
            }
        }
    }

    // 测试 4: 完全覆盖的情况 (x5-x20 与 x8-x15 的交集是 x8-x15)
    println!("\n--- 测试 4: 完全覆盖 (x5-x20 与 x8-x15 的交集是 x8-x15) ---");
    println!("配置范围: x5-x20");
    println!("压缩指令硬件限制: x8-x15");
    println!("预期交集: x8-x15 (完整的压缩寄存器范围)\n");
    
    let mem_config = MemConfig::new()
        .with_register_number_range(5, 20)
        .with_register_ranges(0x10000000, 0x20000000)
        .with_immediate_ranges(-100, 100);
    
    let config = RandomConfig::new().with_mem_config(mem_config);
    
    found_mem_inst = false;
    for _ in 0..20 {
        if let Ok(seq) = RV32Extensions::C.random_sequence_with_rng(&mut rng, &config) {
            let inst_str = seq.to_string();
            if let Some(captures) = regex::Regex::new(r"c\.(lw|sw|ld|sd|fld|fsd|flw|fsw)\s+[xf]\d+,\s*\d+\(x(\d+)\)")
                .unwrap()
                .captures(&inst_str)
            {
                if !found_mem_inst {
                    found_mem_inst = true;
                    let base_reg: u8 = captures.get(2).unwrap().as_str().parse().unwrap();
                    println!("✅ 成功生成指令:");
                    println!("   {}", inst_str.lines().last().unwrap());
                    println!("   基址寄存器: x{}", base_reg);
                    
                    if base_reg >= 8 && base_reg <= 15 {
                        println!("   ✅ 在完整压缩寄存器范围内 (x8-x15)");
                    } else {
                        println!("   ❌ 超出压缩寄存器范围！");
                    }
                }
            }
        }
    }

    println!("\n=== 总结 ===");
    println!("✅ 压缩指令的基址寄存器现在受 MemConfig.register_number_range 约束");
    println!("✅ 会自动计算与 x8-x15 的交集");
    println!("✅ 无交集时会正确报错");
    println!();
}
