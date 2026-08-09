//! Strongly typed RISC-V instructions generated from the RISC-V Unified Database.
//!
//! `riscv-instruction` is the workspace's user-facing crate. At compile time it
//! reads the checked-in instruction and extension catalogs and generates a
//! separated RV32/RV64 API. Every instruction is represented by a concrete Rust
//! structure and is also reachable through extension-level and ISA-level enums.
//!
//! # Start here
//!
//! The generated API is intentionally separated by ISA base. The top-level
//! [`RiscvInstruction`] enum contains [`RV32Instruction`] and
//! [`RV64Instruction`]; those enums contain extension enums such as
//! [`RV32IInstructions`]. There is no merged/shared instruction view.
//!
//! ```
//! use riscv_instruction::{
//!     RV32IInstructions, RV32Instruction, RV32_I_ADDI, RiscvInstruction,
//! };
//! use riscv_instruction_types::{AsmEncode, Immediate, IntegerRegister, ValidatedValue};
//!
//! let addi = RV32_I_ADDI {
//!     imm: Immediate::<12>::new(42)?,
//!     xs1: IntegerRegister::new(6)?,
//!     xd: IntegerRegister::new(5)?,
//! };
//! let instruction = RiscvInstruction::RV32(RV32Instruction::I(
//!     RV32IInstructions::ADDI(addi),
//! ));
//!
//! assert_eq!(instruction.encode_asm(), "addi x5, x6, 42");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Generated sequences
//!
//! Implementations of `riscv_instruction_types::RandomInstructionSequence`
//! generate an [`riscv_instruction_types::InstructionSequence`] containing the
//! target instruction plus typed setup and observation helpers. Configuration
//! is explicit: register domains, memory windows, CSR domains, floating-point
//! state, vector state, control-flow policy and multi-hart contracts all live in
//! `riscv-instruction-types`.
//!
//! For batches, build a [`GenerationPlan`] and call [`generate_sequences`] or
//! [`generate_instructions`]. Dependencies are validated against the exact
//! extension set supplied by the caller; the generator does not silently add a
//! dependency or delete an unsupported target.
//!
//! # Configuration
//!
//! [`riscv_instruction_types::RandomConfig`] controls operands and local
//! execution capsules; [`GenerationPlan`] controls which extension buckets are
//! targets and how many results each bucket must produce. These roles are
//! separate: enabling an extension does not grant a privilege level, allocate
//! scratch memory, choose VLEN, or make a CSR writable. The complete field-by-
//! field guide, defaults, failure behavior, and configuration examples are in
//! [`riscv_instruction_types::config`].
//!
//! For related hart streams, also supply
//! [`riscv_instruction_types::MultihartSequenceConfig`] through the
//! [`multihart`] entry points. It controls coupling ratios, address topology,
//! finite schedule perturbation, and optional protocol families without
//! changing the per-instruction [`riscv_instruction_types::RandomConfig`].
//!
//! # Runtime workflows
//!
//! - [`march_util`] validates extension selections and builds exact GNU/Spike
//!   `-march` strings.
//! - [`typed_factory`] constructs catalog-selected instructions from typed
//!   operand values.
//! - [`dependency`] applies explicit RAW/WAR/WAW/result-feedback relationships.
//! - [`multihart`] builds provider-neutral related hart streams and property
//!   matrices.
//! - [`catalog_audit`] preserves every catalog row in reproducible audit plans.
//!
//! The companion crates are documented in the same workspace: use
//! `cargo doc --workspace --no-deps --open` to build and browse all of them.
#![deny(rustdoc::broken_intra_doc_links)]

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
