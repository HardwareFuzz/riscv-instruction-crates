//! RISC-V instruction types and register utilities

extern crate self as riscv_instruction_types;

mod asm;
mod config;
mod csr;
mod errors;
mod immediates;
mod multihart;
mod multihart_contract;
mod pseudo;
mod random;
mod registers;
mod runtime;
mod saved_reg;
mod sequence;
mod validated;
mod vector;

pub use asm::*;
pub use config::*;
pub use csr::{
    CsrBehavior, CsrExecutionRisk, CsrReadResultPortability, CsrSequenceOperand, ReadableCsr,
    StandardCsrCatalog, StandardCsrCatalogEntry, StandardCsrCatalogSource, WritableCsr,
    checked_in_standard_csr_catalog,
};
pub use errors::*;
pub use immediates::*;
pub use multihart::*;
pub use multihart_contract::*;
pub use pseudo::*;
pub use random::*;
pub use registers::*;
pub use runtime::*;
pub use saved_reg::*;
pub use sequence::*;
pub use validated::*;
pub use vector::*;

#[cfg(test)]
mod tests;
