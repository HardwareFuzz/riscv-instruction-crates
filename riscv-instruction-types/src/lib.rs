//! Runtime types and contracts shared by generated RISC-V instructions.
//!
//! This crate is the runtime foundation of the workspace. It contains no
//! instruction catalog of its own; instead, `riscv-instruction-macros` uses
//! these types when it projects the normalized schema into the public
//! `riscv-instruction` API.
//!
//! # Main type families
//!
//! - [`Register`] and its profiles represent integer, floating-point, vector,
//!   compressed and role-scoped registers without duplicating storage logic.
//! - [`Immediate`] and [`UImmediate`] provide const-generic validated integer
//!   fields. Specialized immediate types preserve encoding-specific sampling
//!   and control-flow semantics.
//! - [`WritableCsr`] and [`ReadableCsr`] are backed by the checked-in Unified DB
//!   CSR catalog and respect [`CsrSelectionConfig`].
//! - [`RandomConfig`] is the root of all generation policy. Its nested contracts
//!   describe register domains, memory windows, CSR selection, floating-point
//!   and vector state, control flow, dependencies and concurrency.
//! - [`InstructionSequence`] represents pre-instructions, one target
//!   instruction and post-instructions as a serializable typed unit.
//! - [`RuntimeOperandAccess`] exposes generated operands without parsing
//!   assembly strings and supports validated runtime rewrites.
//!
//! # Assembly and structured serialization
//!
//! [`AsmEncode`], [`AsmDecode`] and [`AsmDecodeWithContext`] define the canonical
//! text boundary. Serde serialization is a separate structured representation:
//! assembly is designed for toolchains, while JSON/YAML preserves typed object
//! identity.
//!
//! ```
//! use riscv_instruction_types::{
//!     AsmDecode, AsmEncode, Immediate, IntegerRegister, ValidatedValue,
//! };
//!
//! let register = IntegerRegister::new(7)?;
//! assert_eq!(register.encode_asm(), "x7");
//! assert_eq!(IntegerRegister::decode_asm("x7")?, register);
//!
//! let immediate = Immediate::<12>::new(-16)?;
//! assert_eq!(immediate.encode_asm(), "-16");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Random generation
//!
//! [`Random`] returns [`RandomGenerationError`] rather than falling back to an
//! unconstrained value. A request that has no legal value in the caller's
//! domain therefore remains observable and reproducible.
//!
//! Start with the [`config`] module for the complete configuration guide. It
//! explains which [`RandomConfig`] fields affect encoded operands, which add
//! setup/capture/restore instructions, which represent platform capabilities,
//! how empty domains behave, and how to validate serialized configurations.
//! Batch target counts and capability-only extensions are documented by
//! `riscv_instruction::GenerationPlan` in the user-facing crate.
//!
//! # Execution contracts
//!
//! The crate models more than scalar values. Vector register-group layouts,
//! memory footprints, LR/SC protocols, atomic transitions, dependency plans,
//! multi-hart lifecycle records and scenario-invariant reports are all typed
//! data. Execution providers consume those contracts; they must not infer or
//! weaken them from formatted assembly.
#![deny(rustdoc::broken_intra_doc_links)]

extern crate self as riscv_instruction_types;

pub mod asm;
pub mod config;
pub mod csr;
pub mod errors;
pub mod fragments;
pub mod immediates;
pub mod multihart;
pub mod multihart_contract;
pub mod pseudo;
pub mod random;
pub mod registers;
pub mod runtime;
pub mod saved_reg;
pub mod sequence;
pub mod validated;
pub mod vector;

pub use asm::*;
pub use config::*;
pub use csr::{
    CsrBehavior, CsrExecutionRisk, CsrReadResultPortability, CsrSequenceOperand, ReadableCsr,
    StandardCsrCatalog, StandardCsrCatalogEntry, StandardCsrCatalogSource, WritableCsr,
    checked_in_standard_csr_catalog,
};
pub use errors::*;
pub use fragments::*;
pub use immediates::*;
pub use multihart::*;
pub use multihart_contract::*;
pub use pseudo::*;
pub use random::*;
pub use registers::*;
pub use riscv_instruction_schema::{
    InstructionResultContractEvidence, InstructionResultDependency,
    InstructionResultNormativeProvenance, InstructionResultRequirement, InstructionResultSpec,
    InstructionResultUniqueness, InstructionResultUniquenessClass,
};
pub use runtime::*;
pub use saved_reg::*;
pub use sequence::*;
pub use validated::*;
pub use vector::*;

