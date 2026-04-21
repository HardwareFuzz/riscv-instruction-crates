use riscv_instruction::separated_instructions::*;
use riscv_instruction_types::{
    InstructionSequence, MemoryAccessConfig, MemoryAccessInstruction, RandomConfig,
    RandomInstructionSequence, RegisterOperandConfig,
};
use serde_json::{from_str as json_from_str, to_string_pretty as json_to_string_pretty};

fn sample_random_config() -> RandomConfig {
    let memory_access_config = MemoryAccessConfig {
        memory_base_register_number_range: (8, 12),
        memory_offset_immediate_range: (0, 16),
        ..MemoryAccessConfig::default()
    };
    let register_operand_config = RegisterOperandConfig {
        integer_register_number_range: (13, 20),
        ..RegisterOperandConfig::default()
    };

    RandomConfig {
        memory_access_config,
        register_operand_config,
        ..RandomConfig::default()
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();
    let config = sample_random_config();

    // Generate a random instruction sequence.
    let random_inst_sequence = RiscvInstruction::random_sequence_with_rng(&mut rng, &config)?;
    println!(
        "Random Separated Instruction Sequence: {}",
        random_inst_sequence
    );

    let serialized = json_to_string_pretty(&random_inst_sequence)?;
    println!("Serialized Sequence JSON:\n{}", serialized);
    let restored: InstructionSequence<RiscvInstruction> = json_from_str(&serialized)?;
    assert_eq!(restored, random_inst_sequence);

    println!(
        "RV32I exposes {} instructions; RV64I exposes {} instructions",
        RV32Extensions::I.instruction_count(),
        RV64Extensions::I.instruction_count()
    );

    // Create registers.
    let xd = IntegerRegister::new(5)?;
    let xs1 = IntegerRegister::new(6)?;
    let xs2 = IntegerRegister::new(7)?;

    // Create an immediate value, assuming a 12-bit immediate type.
    let imm12 = riscv_instruction_types::Immediate::<12>::new(200)?;

    // Create an RV32I instruction, for example `ADDI`.
    let addi_rv32_inst =
        RiscvInstruction::RV32(RV32Instruction::I(RV32IInstructions::ADDI(RV32_I_ADDI {
            imm: imm12,
            xs1,
            xd,
        })));
    println!("Separated ADDI (RV32): {}", addi_rv32_inst); // Prints: addi x5, x6, 200

    // Create an RV64M instruction, for example `MULW`.
    let mulw_rv64_inst =
        RiscvInstruction::RV64(RV64Instruction::M(RV64MInstructions::MULW(RV64_M_MULW {
            xs2,
            xs1,
            xd,
        })));
    println!("Separated MULW (RV64): {}", mulw_rv64_inst); // Prints: mulw x5, x6, x7

    // Build an instruction with a memory offset and read that offset at runtime.
    let base = riscv_instruction_types::BaseAddressRegister::new(8)?;
    let lw_offset = riscv_instruction_types::Immediate::<12, true>::new(16)?;
    let lw_struct = RV32_I_LW {
        imm: lw_offset,
        xs1: base,
        xd,
    };
    if let Some(offset) = lw_struct.offset_operand_value() {
        println!("LW offset operand value (struct): {}", offset);
    }

    let lw_instruction =
        RiscvInstruction::RV32(RV32Instruction::I(RV32IInstructions::LW(lw_struct.clone())));
    if let Some(offset) = lw_instruction.offset_operand_value() {
        println!("LW offset operand value (enum): {}", offset);
    }

    Ok(())
}
