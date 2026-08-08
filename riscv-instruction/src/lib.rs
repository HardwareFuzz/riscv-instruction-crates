pub mod catalog_audit;
pub mod dependency;
pub mod march_util;
pub mod multihart;
pub mod sequence_generator;
pub mod typed_factory;

riscv_instruction_macros::generate_separated_riscv_instructions!(
    "../assets/riscv_instructions.json",
    "../assets/riscv_extensions.json"
);
generate_assemble_march!();
generate_sequence_generator!();

#[cfg(test)]
mod tests;
