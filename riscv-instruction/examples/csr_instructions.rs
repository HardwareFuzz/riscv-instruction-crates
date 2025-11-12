use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::{
    IntegerRegister, RandomConfig, RandomInstructionSequence, UImmediate, WritableCsr,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const SAMPLE_COUNT: usize = 5;
    let mut rng = rand::rng();

    // 仅打开机器 / 监督级 CSR，减少输出噪声；可按需开启其它域。
    let config = RandomConfig::new()
        .with_machine_csrs(true)
        .with_supervisor_csrs(true)
        .with_hypervisor_csrs(false)
        .with_virtual_supervisor_csrs(false)
        .with_rnmi_csrs(false)
        .with_vector_csrs(false)
        .with_floating_csrs(false)
        .with_debug_csrs(false);

    println!("=== Random RV64 Zicsr sequences ===");
    for idx in 0..SAMPLE_COUNT {
        let seq = RV64Extensions::Zicsr.random_sequence_with_rng(&mut rng, &config)?;
        println!("[{}] {}", idx, seq);
    }
    println!();

    println!("=== Random RV32 Zicsr sequences ===");
    for idx in 0..SAMPLE_COUNT {
        let seq = RV32Extensions::Zicsr.random_sequence_with_rng(&mut rng, &config)?;
        println!("[{}] {}", idx, seq);
    }
    println!();

    // 手动构造一条 RV64 csrrw 指令，CSR 取自枚举定义的合法集合。
    let csrrw_inst = RiscvInstruction::RV64(RV64Instruction::Zicsr(RV64ZicsrInstructions::CSRRW(
        RV64_Zicsr_CSRRW {
            csr: WritableCsr::random_with_rng(&mut rng, &config)?,
            xs1: IntegerRegister::random_with_rng(&mut rng, &config)?,
            xd: IntegerRegister::random_with_rng(&mut rng, &config)?,
        },
    )));
    println!("Manual RV64 csrrw -> {}", csrrw_inst);

    // 构造一条 RV32 csrrwi，立即数使用 5bit UImmediate 类型确保编码合法。
    let csrrwi_inst = RiscvInstruction::RV32(RV32Instruction::Zicsr(
        RV32ZicsrInstructions::CSRRWI(RV32_Zicsr_CSRRWI {
            csr: WritableCsr::random_with_rng(&mut rng, &config)?,
            uimm: UImmediate::<5>::new(0x1f)?,
            xd: IntegerRegister::new(10)?,
        }),
    ));
    println!("Manual RV32 csrrwi -> {}", csrrwi_inst);

    Ok(())
}
