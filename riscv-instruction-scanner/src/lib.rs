//! Catalog export, mnemonic lookup and source-tree scanning for RISC-V usage.
//!
//! The scanner embeds the same normalized instruction catalog used by the main
//! instruction crate. It can therefore map assembly and hardware decode-table
//! evidence back to canonical mnemonics, primary extensions, ISA bases and
//! required extension sets without maintaining a second taxonomy.
//!
//! # Workflows
//!
//! - [`catalog`] exports the embedded extension and instruction catalogs as CSV.
//! - [`lookup`] resolves dotted or underscore-form mnemonics.
//! - [`scan`] walks software sources and, optionally, HDL sources while
//!   classifying evidence paths as core, test, vendor, example or documentation.
//! - [`verdict`] combines scan evidence with explicit status overrides into a
//!   stable per-extension result.
//!
//! # Command-line use
//!
//! The package provides the `riscv-scan` binary:
//!
//! ```text
//! cargo run -p riscv-instruction-scanner -- catalog --out target/catalog
//! cargo run -p riscv-instruction-scanner -- lookup --names addi,vsetvli
//! cargo run -p riscv-instruction-scanner -- scan \
//!   --target ../project --out target/scan --include-hdl
//! cargo run -p riscv-instruction-scanner -- verdict --scan target/scan
//! ```
//!
//! Scans preserve evidence and report path-class contamination; they do not
//! equate a mnemonic occurrence with architectural support. Callers should
//! review vendor/test-heavy results or exclude those paths explicitly.
#![deny(rustdoc::broken_intra_doc_links)]

pub mod catalog;
pub mod data;
pub mod lookup;
pub mod scan;
pub mod verdict;

#[cfg(test)]
mod tests;
