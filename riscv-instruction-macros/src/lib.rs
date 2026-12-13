//! Procedural macros that project the normalized instruction schema into Rust.
//!
//! Most users receive these macros transitively through `riscv-instruction` and
//! `riscv-instruction-types`. They are documented here because generated API
//! behavior is part of the public contract.
//!
//! # Generation boundary
//!
//! [`generate_separated_riscv_instructions`] reads a checked-in instruction
//! JSON file and extension-catalog JSON file at compile time. It generates:
//!
//! - concrete instruction structures for each ISA/extension/mnemonic record;
//! - RV32 and RV64 extension enums plus the top-level separated instruction enum;
//! - canonical assembly encoding and decoding;
//! - Serde implementations;
//! - constraint-aware random generation and sequence hints;
//! - runtime operand reflection, numeric mutation and memory-offset access;
//! - extension requirement metadata used by `-march` validation.
//!
//! Paths passed to the macro are resolved relative to the consuming package's
//! `CARGO_MANIFEST_DIR`. The macro fails compilation when either asset cannot be
//! read or deserialized; it never downloads catalog data during a build.
//!
//! # Derive macros
//!
//! [`DeriveAsmEncode`] turns `#[asm(...)]` or `#[asm_code(...)]` metadata into
//! canonical assembly rendering. [`DeriveInstructionDisplay`] is its
//! compatibility alias. [`DeriveRandom`] consumes generated sequence metadata,
//! and [`DeriveValidatedValue`] implements validation for constrained newtypes.
//!
//! These derives are designed for the workspace's generated types. Their
//! attributes form a code-generation interface and are not a parser for
//! arbitrary RISC-V syntax.
#![deny(rustdoc::broken_intra_doc_links)]

extern crate proc_macro;

mod code_gen;
mod instruction_display;
mod random;
mod validated_value;

use std::{env, fs, path::PathBuf};

use code_gen::CodeGenerator;
use instruction_display::impl_instruction_display;
use random::impl_random_derive;
use riscv_instruction_schema::{ExtensionCatalog, Instruction};
use validated_value::impl_validated_value;

use syn::{LitStr, Token, parse::Parse, parse::ParseStream, parse_macro_input};

struct GeneratedModelPaths {
    instructions: LitStr,
    _comma: Token![,],
    extensions: LitStr,
}

impl Parse for GeneratedModelPaths {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        Ok(Self {
            instructions: input.parse()?,
            _comma: input.parse()?,
            extensions: input.parse()?,
        })
    }
}

/// Derive `AsmEncode` + delegating `Display` for enum variants and structs.
/// Requires either `#[asm("...")]` or `#[asm_code(...)]`.
#[proc_macro_derive(DeriveAsmEncode, attributes(asm, asm_code))]
pub fn asm_encode_derive(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let ast = parse_macro_input!(input as syn::DeriveInput);
    let output = impl_instruction_display(&ast);
    proc_macro::TokenStream::from(output)
}

/// Alias for [`DeriveAsmEncode`] kept for compatibility.
#[proc_macro_derive(DeriveInstructionDisplay, attributes(asm, asm_code))]
pub fn instruction_display_derive(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let ast = parse_macro_input!(input as syn::DeriveInput);
    let output = impl_instruction_display(&ast);
    proc_macro::TokenStream::from(output)
}

/// Derive `Random` for enums and structs.
#[proc_macro_derive(DeriveRandom, attributes(sequence))]
pub fn random_derive(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input_ast = parse_macro_input!(input as syn::DeriveInput);
    let output_tokens = impl_random_derive(&input_ast);
    proc_macro::TokenStream::from(output_tokens)
}

/// Derive `ValidatedValue` for newtype structs.
/// Requires a `#[validated(...)]` attribute.
#[proc_macro_derive(DeriveValidatedValue, attributes(validated))]
pub fn derive_validated_value(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let ast = parse_macro_input!(input as syn::DeriveInput);
    let output_stream = impl_validated_value(&ast);
    proc_macro::TokenStream::from(output_stream)
}

/// Generate fully separated RISC-V instruction enums from a JSON file.
/// Instructions stay split by extension and ISA base with no sharing merge.
#[proc_macro]
pub fn generate_separated_riscv_instructions(
    input: proc_macro::TokenStream,
) -> proc_macro::TokenStream {
    let paths = parse_macro_input!(input as GeneratedModelPaths);

    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set");
    let mut instruction_path = PathBuf::from(&manifest_dir);
    instruction_path.push(paths.instructions.value());
    let mut extension_path = PathBuf::from(manifest_dir);
    extension_path.push(paths.extensions.value());

    let file_content = fs::read_to_string(&instruction_path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {}", instruction_path.display(), e));
    let instructions: Vec<Instruction> =
        serde_json::from_str(&file_content).expect("Failed to parse JSON");
    let extension_content = fs::read_to_string(&extension_path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {}", extension_path.display(), e));
    let extensions: ExtensionCatalog =
        serde_json::from_str(&extension_content).expect("Failed to parse extension JSON");

    let code_generator = CodeGenerator::new(instructions, extensions);

    let generated_code = code_generator.generate_separated_instruction_enum();

    // std::fs reads in a proc macro are invisible to Cargo's dependency graph.
    // Emit tracked inputs as well, so every caller rebuilds when its catalogs
    // change. Anonymous constants do not add runtime storage or public names.
    let instruction_input = LitStr::new(
        instruction_path
            .to_str()
            .expect("instruction path must be UTF-8"),
        paths.instructions.span(),
    );
    let extension_input = LitStr::new(
        extension_path
            .to_str()
            .expect("extension path must be UTF-8"),
        paths.extensions.span(),
    );
    quote::quote! {
        const _: &[u8] = include_bytes!(#instruction_input);
        const _: &[u8] = include_bytes!(#extension_input);
        #generated_code
    }
    .into()
}
