use riscv_instruction::merged_instructions::*;
use riscv_instruction_types::{
    AsmEncode, InstructionSequence, MemoryAccessConfig, MemoryAccessInstruction, RandomConfig,
    RandomInstructionSequence, RegisterOperandConfig,
};
use serde_json::{from_str as json_from_str, to_string_pretty as json_to_string_pretty};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::rng();
    let config = RandomConfig {
        memory_access_config: MemoryAccessConfig {
            memory_base_register_number_range: (8, 12),
            memory_offset_immediate_range: (0, 16),
            ..MemoryAccessConfig::default()
        },
        register_operand_config: RegisterOperandConfig {
            integer_register_number_range: (13, 20),
            ..RegisterOperandConfig::default()
        },
        ..RandomConfig::default()
    };

    let random_sequence = RiscvInstruction::random_sequence_with_rng(&mut rng, &config)?;
    println!("Random merged instruction sequence:\n{}", random_sequence.encode_asm());

    let serialized = json_to_string_pretty(&random_sequence)?;
    println!("Serialized Sequence JSON:\n{}", serialized);
    let restored: InstructionSequence<RiscvInstruction> = json_from_str(&serialized)?;
    assert_eq!(restored, random_sequence);

    println!(
        "RV32M exposes {} instructions; RV64I exposes {} instructions",
        RV32Extensions::M.instruction_count(),
        RV64Extensions::I.instruction_count()
    );

    let xd = IntegerRegister::new(1)?;
    let xs1 = IntegerRegister::new(2)?;
    let xs2 = IntegerRegister::new(3)?;

    let add = RiscvInstruction::Shared(SharedInstruction::I(ISharedInstructions::ADD(
        I_Shared_ADD { xs2, xs1, xd },
    )));
    println!("Merged shared ADD: {}", add.encode_asm());

    let addw = RiscvInstruction::Specific(SpecificInstruction::RV64(RV64SpecificInstruction::I(
        RV64ISpecificInstructions::ADDW(RV64_I_ADDW { xs2, xs1, xd }),
    )));
    println!("Merged RV64-specific ADDW: {}", addw.encode_asm());

    let base = riscv_instruction_types::BaseAddressRegister::new(8)?;
    let lw_offset = riscv_instruction_types::Immediate::<12, true>::new(32)?;
    let lw = I_Shared_LW {
        imm: lw_offset,
        xs1: base,
        xd,
    };
    if let Some(offset) = lw.offset_operand_value() {
        println!("Shared LW struct offset: {}", offset);
    }

    let lw_instruction =
        RiscvInstruction::Shared(SharedInstruction::I(ISharedInstructions::LW(lw.clone())));
    if let Some(offset) = lw_instruction.offset_operand_value() {
        println!("Shared LW enum offset: {}", offset);
    }

    Ok(())
}
