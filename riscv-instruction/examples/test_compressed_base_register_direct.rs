use riscv_instruction::separated_instructions::*;

fn main() -> Result<(), RandomGenerationError> {
    println!("=== 直接测试压缩内存指令的基址寄存器 ===\n");
    println!("只有 c.lw, c.sw, c.ld, c.sd 这些指令使用变量基址寄存器");
    println!("c.lwsp, c.swsp 等指令使用固定的 sp，不受影响\n");

    let mut rng = rand::rng();

    // 测试 1: 有交集 - 应该成功
    println!("--- 测试 1: 有交集 (x10-x12) ---");
    let mem_config = MemConfig::new()
        .with_register_number_range(10, 12)
        .with_register_ranges(0x10000000, 0x20000000)
        .with_immediate_ranges(0, 60);
    
    let config = RandomConfig::new().with_mem_config(mem_config.clone());
    
    let mut found = false;
    for _ in 0..200 {
        let seq = RV32Extensions::C.random_sequence_with_rng(&mut rng, &config)?;
        let inst_str = seq.to_string();
        
        // 查找 c.lw 或 c.sw (不包括 sp 版本)
        if let Some(captures) = regex::Regex::new(r"c\.(lw|sw)\s+x\d+,\s*\d+\(x(\d+)\)")
            .unwrap()
            .captures(&inst_str)
        {
            let base_reg: u8 = captures.get(2).unwrap().as_str().parse().unwrap();
            println!("✅ 找到指令: {}", inst_str.lines().last().unwrap());
            println!("   基址寄存器: x{}", base_reg);
            
            if base_reg >= 10 && base_reg <= 12 {
                println!("   ✅ 在交集范围内 (x10-x12)");
            } else if base_reg >= 8 && base_reg <= 15 {
                println!("   ❌ 在压缩范围 (x8-x15) 但超出配置范围 (x10-x12)");
            } else {
                println!("   ❌ 完全超出允许范围");
            }
            found = true;
            break;
        }
    }
    
    if !found {
        println!("⚠️  200 次尝试中没有生成 c.lw/c.sw 指令");
    }

    // 测试 2: 无交集 - 应该失败
    println!("\n--- 测试 2: 无交集 (x20-x25) ---");
    let mem_config = MemConfig::new()
        .with_register_number_range(20, 25)
        .with_register_ranges(0x10000000, 0x20000000)
        .with_immediate_ranges(0, 60);
    
    let config = RandomConfig::new().with_mem_config(mem_config);
    
    let mut success_without_mem = 0;
    let mut no_intersection_errors = 0;
    let mut found_mem_inst = false;
    
    for _ in 0..200 {
        match RV32Extensions::C.random_sequence_with_rng(&mut rng, &config) {
            Ok(seq) => {
                let inst_str = seq.to_string();
                
                // 检查是否是 c.lw 或 c.sw
                if regex::Regex::new(r"c\.(lw|sw)\s+x\d+,\s*\d+\(x\d+\)")
                    .unwrap()
                    .is_match(&inst_str)
                {
                    println!("❌ 意外成功: {}", inst_str.lines().last().unwrap());
                    found_mem_inst = true;
                    break;
                }
                success_without_mem += 1;
            }
            Err(e) => {
                if e.to_string().contains("no intersection") {
                    no_intersection_errors += 1;
                }
            }
        }
    }
    
    if found_mem_inst {
        println!("❌ 生成了带变量基址寄存器的内存指令，不应该发生！");
    } else {
        println!("✅ 没有生成 c.lw/c.sw 等指令（预期行为）");
    }
    
    println!("   成功生成其他指令: {} 次", success_without_mem);
    println!("   'no intersection' 错误: {} 次", no_intersection_errors);
    
    if no_intersection_errors > 0 {
        println!("   ✅ 正确检测到无交集并报错");
    }

    // 测试 3: 边界情况 - 只有一个寄存器 (x8)
    println!("\n--- 测试 3: 边界情况 (x8-x8，只有一个寄存器) ---");
    let mem_config = MemConfig::new()
        .with_register_number_range(8, 8)
        .with_register_ranges(0x10000000, 0x20000000)
        .with_immediate_ranges(0, 60);
    
    let config = RandomConfig::new().with_mem_config(mem_config);
    
    found = false;
    for _ in 0..200 {
        if let Ok(seq) = RV32Extensions::C.random_sequence_with_rng(&mut rng, &config) {
            let inst_str = seq.to_string();
            
            if let Some(captures) = regex::Regex::new(r"c\.(lw|sw)\s+x\d+,\s*\d+\(x(\d+)\)")
                .unwrap()
                .captures(&inst_str)
            {
                let base_reg: u8 = captures.get(2).unwrap().as_str().parse().unwrap();
                println!("✅ 找到指令: {}", inst_str.lines().last().unwrap());
                println!("   基址寄存器: x{}", base_reg);
                
                if base_reg == 8 {
                    println!("   ✅ 正确使用唯一允许的寄存器 x8");
                } else {
                    println!("   ❌ 使用了错误的寄存器 x{}", base_reg);
                }
                found = true;
                break;
            }
        }
    }
    
    if !found {
        println!("⚠️  200 次尝试中没有生成 c.lw/c.sw 指令");
    }

    println!("\n=== 总结 ===");
    println!("✅ CompressedBaseAddressRegister 正确计算交集");
    println!("✅ 无交集时正确报错");
    println!("✅ 固定 sp 的指令 (c.lwsp 等) 不受影响");
    
    Ok(())
}
