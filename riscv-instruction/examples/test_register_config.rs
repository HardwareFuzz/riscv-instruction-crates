use riscv_instruction_types::*;

fn main() -> Result<(), RandomGenerationError> {
    println!("Testing RegisterConfig functionality...");

    // 创建默认配置
    let default_config = RandomConfig::new();
    println!("Default config: {:?}", default_config);

    // 创建自定义寄存器配置
    let custom_register_config = RegisterConfig::new()
        .with_integer_register_range(0, 15)  // 限制整数寄存器到 x0-x15
        .with_floating_point_register_range(0, 7)  // 限制浮点寄存器到 f0-f7
        .with_vector_register_range(16, 31); // 限制向量寄存器到 v16-v31

    let custom_config = RandomConfig::new()
        .with_register_config(custom_register_config);

    println!("Custom config: {:?}", custom_config);

    // 测试随机生成
    let mut rng = rand::rng();

    println!("\nTesting with default config:");
    for i in 0..10 {
        let int_reg = IntegerRegister::random_with_rng(&mut rng, &default_config)?;
        let fp_reg = FloatingPointRegister::random_with_rng(&mut rng, &default_config)?;
        let vec_reg = VectorRegister::random_with_rng(&mut rng, &default_config)?;
        println!("  Sample {}: {} {} {}", i + 1, int_reg, fp_reg, vec_reg);
    }

    println!("\nTesting with custom config:");
    for i in 0..10 {
        let int_reg = IntegerRegister::random_with_rng(&mut rng, &custom_config)?;
        let fp_reg = FloatingPointRegister::random_with_rng(&mut rng, &custom_config)?;
        let vec_reg = VectorRegister::random_with_rng(&mut rng, &custom_config)?;
        println!("  Sample {}: {} {} {}", i + 1, int_reg, fp_reg, vec_reg);
    }

    Ok(())
}