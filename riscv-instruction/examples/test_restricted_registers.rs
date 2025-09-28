use riscv_instruction_macros::{DeriveRandom, DeriveValidatedValue};
use riscv_instruction_types::*;

/// 测试动态生成的受限寄存器类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, DeriveValidatedValue, DeriveRandom)]
#[validated(
    min = "10",
    max = "20",
    name = "Test Integer register",
    display = "x{}"
)]
pub struct TestRestrictedIntegerRegister(u8);

impl MemoryAware for TestRestrictedIntegerRegister {
    fn is_memory_aware() -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, DeriveValidatedValue, DeriveRandom)]
#[validated(
    min = "5",
    max = "15",
    name = "Test Floating Point register",
    display = "f{}"
)]
pub struct TestRestrictedFloatingPointRegister(u8);

impl MemoryAware for TestRestrictedFloatingPointRegister {
    fn is_memory_aware() -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, DeriveValidatedValue, DeriveRandom)]
#[validated(min = "8", max = "25", name = "Test Vector register", display = "v{}")]
pub struct TestRestrictedVectorRegister(u8);

impl MemoryAware for TestRestrictedVectorRegister {
    fn is_memory_aware() -> bool {
        false
    }
}

fn main() {
    println!("Testing restricted register types with RegisterConfig...");

    // 创建限制性的寄存器配置
    let restrictive_config = RandomConfig::new().with_register_config(
        RegisterConfig::new()
            .with_integer_register_range(12, 18) // 与类型范围 10-20 的交集是 12-18
            .with_floating_point_register_range(7, 12) // 与类型范围 5-15 的交集是 7-12
            .with_vector_register_range(20, 30), // 与类型范围 8-25 的交集是 20-25
    );

    let mut rng = rand::rng();

    println!(
        "Testing restricted integer registers (type range: 10-20, config range: 12-18, expected: 12-18):"
    );
    for i in 0..10 {
        match TestRestrictedIntegerRegister::random_with_rng(&mut rng, &restrictive_config) {
            Ok(reg) => println!("  Sample {}: {} (value: {})", i + 1, reg, reg.get()),
            Err(err) => println!("  Sample {}: error generating register: {}", i + 1, err),
        }
    }

    println!(
        "\nTesting restricted floating point registers (type range: 5-15, config range: 7-12, expected: 7-12):"
    );
    for i in 0..10 {
        match TestRestrictedFloatingPointRegister::random_with_rng(&mut rng, &restrictive_config) {
            Ok(reg) => println!("  Sample {}: {} (value: {})", i + 1, reg, reg.get()),
            Err(err) => println!("  Sample {}: error generating register: {}", i + 1, err),
        }
    }

    println!(
        "\nTesting restricted vector registers (type range: 8-25, config range: 20-30, expected: 20-25):"
    );
    for i in 0..10 {
        match TestRestrictedVectorRegister::random_with_rng(&mut rng, &restrictive_config) {
            Ok(reg) => println!("  Sample {}: {} (value: {})", i + 1, reg, reg.get()),
            Err(err) => println!("  Sample {}: error generating register: {}", i + 1, err),
        }
    }

    // 测试无交集的情况（应该不会崩溃，而是使用有效范围）
    let impossible_config = RandomConfig::new().with_register_config(
        RegisterConfig::new().with_integer_register_range(0, 5), // 与类型范围 10-20 无交集
    );

    println!("\nTesting impossible range (type range: 10-20, config range: 0-5):");
    for i in 0..5 {
        let mut rng = rand::rng();
        match TestRestrictedIntegerRegister::random_with_rng(&mut rng, &impossible_config) {
            Ok(reg) => println!("  Sample {}: {} (value: {})", i + 1, reg, reg.get()),
            Err(err) => println!(
                "  Sample {}: generation failed as expected with error: {}",
                i + 1,
                err
            ),
        }
    }
}
