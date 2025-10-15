use riscv_instruction::separated_instructions::*;

fn main() {
    println!("=== 测试无交集情况：强制生成压缩内存访问指令 ===\n");

    let mut rng = rand::rng();

    println!("配置范围: x20-x25");
    println!("压缩指令硬件限制: x8-x15");
    println!("预期: 压缩内存访问指令应该无法生成\n");
    
    let mem_config = MemConfig::new()
        .with_register_number_range(20, 25)
        .with_register_ranges(0x10000000, 0x20000000)
        .with_immediate_ranges(-100, 100);
    
    let config = RandomConfig::new().with_mem_config(mem_config);
    
    // 尝试多次生成，统计成功和失败的情况
    let mut success_count = 0;
    let mut error_count = 0;
    let mut no_intersection_errors = 0;
    let mut mem_inst_found = false;
    
    println!("尝试生成 100 条压缩指令...\n");
    
    for i in 0..100 {
        match RV32Extensions::C.random_sequence_with_rng(&mut rng, &config) {
            Ok(seq) => {
                success_count += 1;
                let inst_str = seq.to_string();
                
                // 检查是否是内存访问指令
                if let Some(captures) = regex::Regex::new(r"c\.(lw|sw|ld|sd|fld|fsd|flw|fsw|lwsp|swsp|ldsp|sdsp|fldsp|fsdsp|flwsp|fswsp)\s+")
                    .unwrap()
                    .captures(&inst_str)
                {
                    mem_inst_found = true;
                    println!("❌ 意外成功 #{}: {}", i + 1, inst_str.lines().last().unwrap());
                    println!("   这是一个内存访问指令，不应该生成成功！");
                }
            }
            Err(e) => {
                error_count += 1;
                let error_msg = e.to_string();
                
                if error_msg.contains("no intersection") {
                    no_intersection_errors += 1;
                    if no_intersection_errors == 1 {
                        println!("✅ 第一个 'no intersection' 错误:");
                        println!("   {}", error_msg);
                    }
                }
            }
        }
    }
    
    println!("\n=== 统计结果 ===");
    println!("成功生成: {} 条", success_count);
    println!("失败: {} 条", error_count);
    println!("  - 其中 'no intersection' 错误: {} 条", no_intersection_errors);
    
    if mem_inst_found {
        println!("\n❌ 发现了内存访问指令！这不应该发生。");
    } else {
        println!("\n✅ 没有生成任何内存访问指令（预期行为）");
    }
    
    if no_intersection_errors > 0 {
        println!("✅ 正确抛出 'no intersection' 错误");
    } else {
        println!("⚠️  没有遇到 'no intersection' 错误");
        println!("   可能是因为随机生成的指令都不是内存访问指令");
    }
    
    println!("\n说明: C 扩展包含很多非内存访问指令（如 c.add, c.sub, c.j 等）");
    println!("这些指令不受 MemConfig.register_number_range 的约束。");
    println!("只有内存访问指令（如 c.lw, c.sw）的基址寄存器才会检查交集。");
}
