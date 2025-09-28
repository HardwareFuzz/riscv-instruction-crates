use riscv_instruction_types::*;

fn main() {
    println!("Testing special register types with RegisterConfig...");

    // 创建限制性的寄存器配置
    let restrictive_config = RandomConfig::new().with_register_config(
        RegisterConfig::new()
            .with_integer_register_range(5, 10) // 限制整数寄存器到 x5-x10
            .with_floating_point_register_range(10, 13), // 限制浮点寄存器到 f10-f13
    );

    let mut rng = rand::rng();

    println!(
        "Testing SavedIntegerRegister (type range: s0-s11, config range: x5-x10, expected: s5-s10):"
    );
    for i in 0..10 {
        match SavedIntegerRegister::random_with_rng(&mut rng, &restrictive_config) {
            Ok(reg) => println!("  Sample {}: {} (value: {})", i + 1, reg, reg.get()),
            Err(err) => println!("  Sample {}: error generating register: {}", i + 1, err),
        }
    }

    println!(
        "\nTesting CompressedSavedIntegerRegister (type range: s0-s7, config range: x5-x10, expected: s5-s7):"
    );
    for i in 0..10 {
        match CompressedSavedIntegerRegister::random_with_rng(&mut rng, &restrictive_config) {
            Ok(reg) => println!("  Sample {}: {} (value: {})", i + 1, reg, reg.get()),
            Err(err) => println!("  Sample {}: error generating register: {}", i + 1, err),
        }
    }

    println!(
        "\nTesting CompressedIntegerRegister (type range: x8-x15, config range: x5-x10, expected: x8-x10):"
    );
    for i in 0..10 {
        match CompressedIntegerRegister::random_with_rng(&mut rng, &restrictive_config) {
            Ok(reg) => println!("  Sample {}: {} (value: {})", i + 1, reg, reg.get()),
            Err(err) => println!("  Sample {}: error generating register: {}", i + 1, err),
        }
    }

    println!(
        "\nTesting CompressedFloatingPointRegister (type range: f8-f15, config range: f10-f13, expected: f10-f13):"
    );
    for i in 0..10 {
        match CompressedFloatingPointRegister::random_with_rng(&mut rng, &restrictive_config) {
            Ok(reg) => println!("  Sample {}: {} (value: {})", i + 1, reg, reg.get()),
            Err(err) => println!("  Sample {}: error generating register: {}", i + 1, err),
        }
    }

    // 测试无交集的情况
    let impossible_config = RandomConfig::new().with_register_config(
        RegisterConfig::new().with_integer_register_range(0, 5), // 与 CompressedIntegerRegister (8-15) 无交集
    );

    println!(
        "\nTesting impossible range for CompressedIntegerRegister (type range: x8-x15, config range: x0-x5):"
    );
    for i in 0..3 {
        let mut rng = rand::rng();
        match CompressedIntegerRegister::random_with_rng(&mut rng, &impossible_config) {
            Ok(reg) => println!("  Sample {}: {} (value: {})", i + 1, reg, reg.get()),
            Err(err) => println!(
                "  Sample {}: generation failed as expected with error: {}",
                i + 1,
                err
            ),
        }
    }
}
