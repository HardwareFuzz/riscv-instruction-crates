//! Generated instruction types, cached independently of generation policy.
//!
//! Application code should use the re-exports from `riscv-instruction`. Keeping
//! the catalog expansion in its own crate lets changes to fragment planning,
//! auditing and sequence generation reuse the compiled model in both workspaces.
#![deny(rustdoc::broken_intra_doc_links)]

pub mod march_util;

riscv_instruction_macros::generate_separated_riscv_instructions!(
    "../assets/riscv_instructions.json",
    "../assets/riscv_extensions.json"
);
generate_assemble_march!();
