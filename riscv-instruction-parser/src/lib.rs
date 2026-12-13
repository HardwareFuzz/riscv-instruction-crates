//! Normalize RISC-V Unified Database YAML into reproducible workspace assets.
//!
//! The parser is both a library and the implementation behind the
//! `riscv-instruction-parser` binary. Its pipeline is intentionally ordered:
//!
//! 1. [`parser`] reads instruction definitions and upstream extension metadata.
//! 2. [`instruction_fixer`] applies explicit, audited normalization rules.
//! 3. [`floating_point`] annotates scalar floating-point operand formats.
//! 4. [`memory_access`] derives exact footprints and concurrency semantics.
//! 5. [`csr_catalog`] and [`extension_catalog`] preserve the same upstream Git
//!    identity as the instruction catalog.
//!
//! The resulting JSON files are consumed at compile time by
//! `riscv-instruction-macros` and embedded by `riscv-instruction-scanner`.
//! Running the parser requires a real Git checkout of Unified DB so the output
//! cannot lose its source revision.
//!
//! # Command-line use
//!
//! From the workspace root:
//!
//! ```text
//! cargo run -p riscv-instruction-parser -- \
//!   assets/riscv-unified-db target/generated-catalog
//! ```
//!
//! The first argument is the Unified DB checkout; the optional second argument
//! is the output directory. Omitting them uses `assets/riscv-unified-db` and
//! `assets` respectively.
//!
//! # Library use
//!
//! ```no_run
//! use riscv_instruction_parser::{
//!     memory_access::with_memory_access_info,
//!     parser::parse_insts_from_riscv_unified_db,
//! };
//!
//! let instructions = parse_insts_from_riscv_unified_db("assets/riscv-unified-db")?;
//! let (instructions, memory_count) = with_memory_access_info(instructions);
//! assert!(memory_count <= instructions.len());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
#![deny(rustdoc::broken_intra_doc_links)]

pub mod csr_catalog;
pub mod extension_catalog;
mod extension_requirements;
pub mod floating_point;
pub mod instruction_fixer;
mod instruction_semantics;
pub mod memory_access;
pub mod operand_extractor;
pub(crate) mod operand_inference;
mod operation_dataflow;
pub mod parser;

